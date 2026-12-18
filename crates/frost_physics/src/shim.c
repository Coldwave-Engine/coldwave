// The whole of Box2D that `frost_physics` uses, as functions that take and return numbers
// and pointers to arrays of numbers. Box2D's own structures (definitions, ids, events,
// callbacks) stop here, so the Rust side declares none of them and cannot get a layout
// wrong; `ffi.rs` is the only caller.
//
// Lengths are metres and angles radians throughout: the Rust side converts.
//
// A shape carries a 32-bit tag in its user data, which the Rust side chooses (an entity's
// slot, and one bit for a one-way platform) and gets back from events and queries.

#include "box2d/box2d.h"

#include <stdint.h>
#include <stdlib.h>
#include <string.h>

static void *tag_pointer(uint32_t tag) { return (void *)(uintptr_t)tag; }

static uint32_t shape_tag(b2ShapeId shape) { return (uint32_t)(uintptr_t)b2Shape_GetUserData(shape); }

// ---- The world ----

// Box2D's memory, zeroed. Its image of a world copies whole structures, and some have
// bytes no field covers (a `b2Visitor` is an int and a 16-bit number: two bytes of
// padding), which it never writes: from memory as the allocator found it, an image of
// one world held other bytes in each process, though every checksum was the same.
// Measured on Linux (glibc), where `net::tests::moment` failed for it; macOS's
// allocator had handed back zeroed memory. `calloc`, with the block's own pointer kept
// before the aligned address that Box2D is given, is the same C on every machine.
static void *zeroed_alloc(size_t size, int alignment) {
    unsigned char *block = calloc(1, size + (size_t)alignment + sizeof(void *));
    if (block == NULL) {
        return NULL;
    }
    uintptr_t at = ((uintptr_t)(block + sizeof(void *)) + (uintptr_t)alignment - 1) & ~((uintptr_t)alignment - 1);
    ((void **)at)[-1] = block;
    return (void *)at;
}

static void zeroed_free(void *memory, size_t size) {
    (void)size;
    free(((void **)memory)[-1]);
}

// Returns 0 when Box2D has no room for another world. With more than one worker and the
// two functions of the Rust side's task system, Box2D runs parts of each step on its
// threads; otherwise on the calling one alone, as it always did. Its results are the same
// bits either way.
uint32_t vp_world_create(float gravity_x, float gravity_y, int workers, b2EnqueueTaskCallbackFcn *enqueue,
                         b2FinishTaskCallbackFcn *finish) {
    // Before Box2D's first allocation, which is its first world's; set again with the same
    // two functions for each, where creating a world is no more thread-safe than before.
    b2SetAllocator(zeroed_alloc, zeroed_free);
    b2WorldDef def = b2DefaultWorldDef();
    def.gravity = (b2Vec2){gravity_x, gravity_y};
    if (workers > 1 && enqueue != NULL && finish != NULL) {
        def.workerCount = workers;
        def.enqueueTask = enqueue;
        def.finishTask = finish;
        def.userTaskContext = NULL;
    } else {
        def.workerCount = 0;
    }
    // How stiff a contact is. Box2D holds it to an eighth of the sub-step rate, which at
    // 4 sub-steps is its own default of 30; asking for more lets more sub-steps buy a
    // stiffer contact (60 at 8, 120 at 16) and leaves 4 and fewer exactly as they were.
    def.contactHertz = 240.0f;
    b2WorldId world = b2CreateWorld(&def);
    // Box2D has room for B2_MAX_WORLDS worlds at once (`build.rs`); with none left it
    // returns a null id.
    return B2_IS_NULL(world) ? 0 : b2StoreWorldId(world);
}

void vp_world_destroy(uint32_t world) { b2DestroyWorld(b2LoadWorldId(world)); }

void vp_world_step(uint32_t world, float dt, int substeps) { b2World_Step(b2LoadWorldId(world), dt, substeps); }

// How many threads the world's next steps split their work for (1 to its own most).
void vp_world_set_workers(uint32_t world, int workers) { b2World_SetWorkerCount(b2LoadWorldId(world), workers); }

// ---- The world, kept and put back ----

// Box2D's image of the whole simulation as it stands between two steps: what touches,
// what is warmed up, what sleeps. Returns how many bytes it takes and writes them when
// `capacity` holds them; with `image` null it only counts.
int vp_world_save(uint32_t world, uint8_t *image, int capacity) {
    return b2World_GetSnapshot(b2LoadWorldId(world), image, capacity);
}

// How many bodies are awake: those Box2D moves in its next step.
int vp_world_awake(uint32_t world) { return b2World_GetAwakeBodyCount(b2LoadWorldId(world)); }

// The work of the next step, by the world as it is: its awake bodies and their contacts.
int vp_world_work(uint32_t world) {
    b2WorldId id = b2LoadWorldId(world);
    return b2World_GetAwakeBodyCount(id) + b2World_GetCounters(id).awakeContactCount;
}

// Makes the world what an image of a world says: this one's, or another's made from the
// same game. The world keeps its own slot, so a handle of whatever was in the image is
// good again once it names this world (Space::own). Box2D empties every shape's user
// data on the way: vp_body_tag gives each body's shapes their tag back. Returns 0 when
// Box2D refuses the image, which it checks whole before it touches the world.
int vp_world_restore(uint32_t world, const uint8_t *image, int size) {
    return b2World_RestoreFromSnapshot(b2LoadWorldId(world), image, size) ? 1 : 0;
}

// Whether a handle names a living body of a living world. Box2D checks the world's slot,
// the index and the generation, and touches nothing.
int vp_body_valid(uint64_t body) { return b2Body_IsValid(b2LoadBodyId(body)) ? 1 : 0; }

// Gives every shape of a body its tag: `tag`, and `one_way` with it on a shape whose
// category has one of the bits in `platform`.
void vp_body_tag(uint64_t body, uint32_t tag, uint32_t one_way, uint64_t platform) {
    b2BodyId id = b2LoadBodyId(body);
    int count = b2Body_GetShapeCount(id);
    if (count <= 0) {
        return;
    }
    b2ShapeId *shapes = malloc((size_t)count * sizeof(b2ShapeId));
    if (shapes == NULL) {
        return;
    }
    count = b2Body_GetShapes(id, shapes, count);
    for (int i = 0; i < count; i++) {
        uint32_t own = (b2Shape_GetFilter(shapes[i]).categoryBits & platform) != 0 ? tag | one_way : tag;
        b2Shape_SetUserData(shapes[i], tag_pointer(own));
    }
    free(shapes);
}

// ---- Bodies ----

// `kind`: 0 static, 1 kinematic, 2 dynamic.
uint64_t vp_body_create(uint32_t world, int kind, float x, float y, float angle, float gravity, float damping,
                        int fixed, int bullet) {
    b2BodyDef def = b2DefaultBodyDef();
    def.type = kind == 0 ? b2_staticBody : kind == 1 ? b2_kinematicBody : b2_dynamicBody;
    def.position = (b2Pos){x, y};
    def.rotation = b2MakeRot(angle);
    def.gravityScale = gravity;
    def.linearDamping = damping;
    def.motionLocks.angularZ = fixed != 0;
    def.isBullet = bullet != 0;
    return b2StoreBodyId(b2CreateBody(b2LoadWorldId(world), &def));
}

// What rested on it is woken first: a sleeping body does not notice its floor going.
void vp_body_destroy(uint64_t body) {
    b2BodyId id = b2LoadBodyId(body);
    b2Body_WakeTouching(id);
    b2DestroyBody(id);
}

// Writes x, y, angle, vx, vy and spin.
void vp_body_get(uint64_t body, float *out) {
    b2BodyId id = b2LoadBodyId(body);
    b2Pos position = b2Body_GetPosition(id);
    b2Vec2 velocity = b2Body_GetLinearVelocity(id);
    out[0] = (float)position.x;
    out[1] = (float)position.y;
    out[2] = b2Rot_GetAngle(b2Body_GetRotation(id));
    out[3] = velocity.x;
    out[4] = velocity.y;
    out[5] = b2Body_GetAngularVelocity(id);
}

void vp_body_set_pose(uint64_t body, float x, float y, float angle) {
    b2BodyId id = b2LoadBodyId(body);
    b2Body_WakeTouching(id);
    b2Body_SetTransform(id, (b2Pos){x, y}, b2MakeRot(angle));
    b2Body_SetAwake(id, true);
}

void vp_body_set_velocity(uint64_t body, float vx, float vy, float spin) {
    b2BodyId id = b2LoadBodyId(body);
    b2Body_SetLinearVelocity(id, (b2Vec2){vx, vy});
    b2Body_SetAngularVelocity(id, spin);
    b2Body_SetAwake(id, true);
}

float vp_body_mass(uint64_t body) { return b2Body_GetMass(b2LoadBodyId(body)); }

// A body's mass, how hard it is to turn about its centre of mass, and where that is.
void vp_body_weight(uint64_t body, float *out) {
    b2BodyId id = b2LoadBodyId(body);
    b2MassData data = b2Body_GetMassData(id);
    b2Pos centre = b2Body_GetWorldPoint(id, data.center);
    out[0] = data.mass;
    out[1] = data.rotationalInertia;
    out[2] = (float)centre.x;
    out[3] = (float)centre.y;
}

// How fast gravity speeds a body up: the world's gravity times the body's own share of it.
void vp_body_pull(uint64_t body, float *out) {
    b2BodyId id = b2LoadBodyId(body);
    b2Vec2 gravity = b2World_GetGravity(b2Body_GetWorld(id));
    float scale = b2Body_GetGravityScale(id);
    out[0] = gravity.x * scale;
    out[1] = gravity.y * scale;
}

// A push at a point of the world, which wakes the body.
void vp_body_impulse(uint64_t body, float ix, float iy, float px, float py) {
    b2Body_ApplyLinearImpulse(b2LoadBodyId(body), (b2Vec2){ix, iy}, (b2Pos){px, py}, true);
}

// A force at a point of the world for the step to come, which wakes the body.
void vp_body_force(uint64_t body, float fx, float fy, float px, float py) {
    b2Body_ApplyForce(b2LoadBodyId(body), (b2Vec2){fx, fy}, (b2Pos){px, py}, true);
}

// ---- Joints ----

// Where a joint holds its two bodies, from the numbers every kind shares: n[0], n[1] is
// the point on `b` (the body that has the joint), in b's own frame. On `a` it is n[2],
// n[3] in a's frame for a distance joint, and for the others the place the point on b
// is at now. n[4] is the angle of the joint's axis in a's frame, in radians.
static void hold(b2JointDef *base, b2BodyId a, b2BodyId b, int kind, const float *n, int collide) {
    b2Pos at = b2Body_GetWorldPoint(b, (b2Vec2){n[0], n[1]});
    b2Rot axis = b2MakeRot(n[4]);
    base->bodyIdA = a;
    base->bodyIdB = b;
    base->localFrameA.p = kind == 0 ? (b2Vec2){n[2], n[3]} : b2Body_GetLocalPoint(a, at);
    base->localFrameA.q = axis;
    base->localFrameB.p = (b2Vec2){n[0], n[1]};
    // The same direction in the world as a's, so every angle and length counts from now.
    base->localFrameB.q = b2InvMulRot(b2Body_GetRotation(b), b2MulRot(b2Body_GetRotation(a), axis));
    base->collideConnected = collide != 0;
    // As for contacts: Box2D holds a joint's stiffness to a quarter of the sub-step
    // rate, 60 at 4 sub-steps, which is its default. More sub-steps buy a stiffer joint.
    base->constraintHertz = 480.0f;
}

// Joins body `b` to body `a`. kind: 0 distance, 1 revolute, 2 prismatic, 3 weld,
// 4 wheel. n: 0 to 4 as `hold` reads them, then 5 length (0: as far apart as they are
// now), 6 and 7 the least and most (used when `limit`), 8 the motor's speed, 9 its
// strength (0: no motor), 10 the spring's cycles a second (0: rigid), 11 its damping.
uint64_t vp_joint_create(uint32_t world, uint64_t body_a, uint64_t body_b, int kind, const float *n,
                         int limit, int collide) {
    b2WorldId id = b2LoadWorldId(world);
    b2BodyId a = b2LoadBodyId(body_a), b = b2LoadBodyId(body_b);
    bool spring = n[10] > 0.0f, motor = n[9] > 0.0f;
    b2JointId joint;
    if (kind == 0) {
        b2DistanceJointDef def = b2DefaultDistanceJointDef();
        hold(&def.base, a, b, kind, n, collide);
        b2Pos on_a = b2Body_GetWorldPoint(a, (b2Vec2){n[2], n[3]});
        b2Pos on_b = b2Body_GetWorldPoint(b, (b2Vec2){n[0], n[1]});
        float dx = (float)(on_b.x - on_a.x), dy = (float)(on_b.y - on_a.y);
        def.length = n[5] > 0.0f ? n[5] : b2Length((b2Vec2){dx, dy});
        def.enableSpring = spring, def.hertz = n[10], def.dampingRatio = n[11];
        def.enableLimit = limit != 0, def.minLength = n[6], def.maxLength = n[7];
        def.enableMotor = motor, def.motorSpeed = n[8], def.maxMotorForce = n[9];
        joint = b2CreateDistanceJoint(id, &def);
    } else if (kind == 1) {
        b2RevoluteJointDef def = b2DefaultRevoluteJointDef();
        hold(&def.base, a, b, kind, n, collide);
        def.enableSpring = spring, def.hertz = n[10], def.dampingRatio = n[11];
        def.enableLimit = limit != 0, def.lowerAngle = n[6], def.upperAngle = n[7];
        def.enableMotor = motor, def.motorSpeed = n[8], def.maxMotorTorque = n[9];
        joint = b2CreateRevoluteJoint(id, &def);
    } else if (kind == 2) {
        b2PrismaticJointDef def = b2DefaultPrismaticJointDef();
        hold(&def.base, a, b, kind, n, collide);
        def.enableSpring = spring, def.hertz = n[10], def.dampingRatio = n[11];
        def.enableLimit = limit != 0, def.lowerTranslation = n[6], def.upperTranslation = n[7];
        def.enableMotor = motor, def.motorSpeed = n[8], def.maxMotorForce = n[9];
        joint = b2CreatePrismaticJoint(id, &def);
    } else if (kind == 3) {
        b2WeldJointDef def = b2DefaultWeldJointDef();
        hold(&def.base, a, b, kind, n, collide);
        def.linearHertz = n[10], def.angularHertz = n[10];
        def.linearDampingRatio = n[11], def.angularDampingRatio = n[11];
        joint = b2CreateWeldJoint(id, &def);
    } else {
        b2WheelJointDef def = b2DefaultWheelJointDef();
        hold(&def.base, a, b, kind, n, collide);
        def.enableSpring = spring, def.hertz = n[10], def.dampingRatio = n[11];
        def.enableLimit = limit != 0, def.lowerTranslation = n[6], def.upperTranslation = n[7];
        // An axle with no spring and no limit would slide freely along its line, and
        // the body it carries sink onto its wheels. With no spring it is a rigid axle:
        // held where it was made.
        if (!spring && !limit) {
            def.enableLimit = true, def.lowerTranslation = 0.0f, def.upperTranslation = 0.0f;
        }
        def.enableMotor = motor, def.motorSpeed = n[8], def.maxMotorTorque = n[9];
        joint = b2CreateWheelJoint(id, &def);
    }
    return b2StoreJointId(joint);
}

// Box2D removes a joint with either of its bodies, so the handle may already be gone.
// Returns whether it was still there.
int vp_joint_destroy(uint64_t joint) {
    b2JointId id = b2LoadJointId(joint);
    if (!b2Joint_IsValid(id)) {
        return 0;
    }
    b2Joint_WakeBodies(id);
    b2DestroyJoint(id);
    return 1;
}

// Changes a joint's motor: its speed and its strength (0: no motor). A weld has none.
void vp_joint_motor(uint64_t joint, int kind, float speed, float power) {
    b2JointId id = b2LoadJointId(joint);
    if (!b2Joint_IsValid(id)) {
        return;
    }
    if (kind == 0) {
        b2DistanceJoint_EnableMotor(id, power > 0.0f);
        b2DistanceJoint_SetTargetMotorSpeed(id, speed);
        b2DistanceJoint_SetMaxMotorForce(id, power);
    } else if (kind == 1) {
        b2RevoluteJoint_EnableMotor(id, power > 0.0f);
        b2RevoluteJoint_SetTargetMotorSpeed(id, speed);
        b2RevoluteJoint_SetMaxMotorTorque(id, power);
    } else if (kind == 2) {
        b2PrismaticJoint_EnableMotor(id, power > 0.0f);
        b2PrismaticJoint_SetTargetMotorSpeed(id, speed);
        b2PrismaticJoint_SetMaxMotorForce(id, power);
    } else if (kind == 4) {
        b2WheelJoint_EnableMotor(id, power > 0.0f);
        b2WheelJoint_SetTargetMotorSpeed(id, speed);
        b2WheelJoint_SetMaxMotorTorque(id, power);
    }
    b2Joint_WakeBodies(id);
}

// Writes the two points the joint holds, in the world: on a, then on b. Returns 0 and
// writes nothing when the joint is gone.
int vp_joint_points(uint64_t joint, float *out) {
    b2JointId id = b2LoadJointId(joint);
    if (!b2Joint_IsValid(id)) {
        return 0;
    }
    b2Pos a = b2Body_GetWorldPoint(b2Joint_GetBodyA(id), b2Joint_GetLocalFrameA(id).p);
    b2Pos b = b2Body_GetWorldPoint(b2Joint_GetBodyB(id), b2Joint_GetLocalFrameB(id).p);
    out[0] = (float)a.x, out[1] = (float)a.y, out[2] = (float)b.x, out[3] = (float)b.y;
    return 1;
}

// ---- Shapes ----

static b2ShapeDef shape_def(uint32_t tag, int sensor, uint64_t category, uint64_t mask, float friction,
                            float bounce, float density, float tangent) {
    b2ShapeDef def = b2DefaultShapeDef();
    def.userData = tag_pointer(tag);
    def.isSensor = sensor != 0;
    def.enableSensorEvents = true;
    def.enableContactEvents = true;
    def.filter.categoryBits = category;
    def.filter.maskBits = mask;
    def.material.friction = friction;
    def.material.restitution = bounce;
    // A belt: what touches the shape is driven along it at this speed, clockwise round it.
    def.material.tangentSpeed = tangent;
    def.density = density;
    return def;
}

// `kind`: 0 a box of half sizes numbers[0] by numbers[1]; 1 a circle of radius numbers[0];
// 2 a capsule from (numbers[0], numbers[1]) to (numbers[2], numbers[3]) of radius
// numbers[4]; 3 a convex polygon of `count / 2` points; 4 a segment between two points.
// Returns 0 when the points make no polygon (fewer than three that are not in a line).
int vp_shape_create(uint64_t body, int kind, const float *numbers, int count, uint32_t tag, int sensor,
                    uint64_t category, uint64_t mask, float friction, float bounce, float density,
                    float tangent) {
    b2BodyId id = b2LoadBodyId(body);
    b2ShapeDef def = shape_def(tag, sensor, category, mask, friction, bounce, density, tangent);
    if (kind == 0) {
        b2Polygon box = b2MakeBox(numbers[0], numbers[1]);
        b2CreatePolygonShape(id, &def, &box);
    } else if (kind == 1) {
        b2Circle circle = {{0.0f, 0.0f}, numbers[0]};
        b2CreateCircleShape(id, &def, &circle);
    } else if (kind == 2) {
        b2Capsule capsule = {{numbers[0], numbers[1]}, {numbers[2], numbers[3]}, numbers[4]};
        b2CreateCapsuleShape(id, &def, &capsule);
    } else if (kind == 3) {
        b2Vec2 points[B2_MAX_POLYGON_VERTICES];
        int points_count = count / 2 < B2_MAX_POLYGON_VERTICES ? count / 2 : B2_MAX_POLYGON_VERTICES;
        for (int i = 0; i < points_count; i++) {
            points[i] = (b2Vec2){numbers[2 * i], numbers[2 * i + 1]};
        }
        b2Hull hull = b2ComputeHull(points, points_count);
        if (hull.count < 3) {
            return 0;
        }
        b2Polygon polygon = b2MakePolygon(&hull, 0.0f);
        b2CreatePolygonShape(id, &def, &polygon);
    } else {
        b2Segment segment = {{numbers[0], numbers[1]}, {numbers[2], numbers[3]}};
        b2CreateSegmentShape(id, &def, &segment);
    }
    return 1;
}

// A closed outline of `count / 2` points (four or more), solid on its left-hand side.
void vp_chain_create(uint64_t body, const float *points, int count, uint32_t tag, uint64_t category,
                     uint64_t mask, float friction, float bounce) {
    b2ChainDef def = b2DefaultChainDef();
    b2SurfaceMaterial material = b2DefaultSurfaceMaterial();
    material.friction = friction;
    material.restitution = bounce;
    def.userData = tag_pointer(tag);
    // The two arrays have the same layout: pairs of floats.
    def.points = (const b2Vec2 *)points;
    def.pointCount = count / 2;
    def.materials = &material;
    def.materialCount = 1;
    def.filter.categoryBits = category;
    def.filter.maskBits = mask;
    def.isLoop = true;
    def.enableSensorEvents = true;
    b2CreateChain(b2LoadBodyId(body), &def);
}

// ---- Events of the last step ----

// `which`: 0 a shape entered a sensor, 1 one left, 2 two shapes began to touch, 3 they
// stopped. Writes up to `capacity` pairs of tags (the sensor first, for 0 and 1) and
// returns how many pairs it wrote. A pair with a shape that no longer exists is left out:
// the Rust side knows what it destroyed.
int vp_events(uint32_t world, int which, uint32_t *pairs, int capacity) {
    b2WorldId id = b2LoadWorldId(world);
    int written = 0;
    if (which < 2) {
        b2SensorEvents events = b2World_GetSensorEvents(id);
        int count = which == 0 ? events.beginCount : events.endCount;
        for (int i = 0; i < count && written < capacity; i++) {
            b2ShapeId a = which == 0 ? events.beginEvents[i].sensorShapeId : events.endEvents[i].sensorShapeId;
            b2ShapeId b = which == 0 ? events.beginEvents[i].visitorShapeId : events.endEvents[i].visitorShapeId;
            if (b2Shape_IsValid(a) && b2Shape_IsValid(b)) {
                pairs[2 * written] = shape_tag(a);
                pairs[2 * written + 1] = shape_tag(b);
                written += 1;
            }
        }
    } else {
        b2ContactEvents events = b2World_GetContactEvents(id);
        int count = which == 2 ? events.beginCount : events.endCount;
        for (int i = 0; i < count && written < capacity; i++) {
            b2ShapeId a = which == 2 ? events.beginEvents[i].shapeIdA : events.endEvents[i].shapeIdA;
            b2ShapeId b = which == 2 ? events.beginEvents[i].shapeIdB : events.endEvents[i].shapeIdB;
            if (b2Shape_IsValid(a) && b2Shape_IsValid(b)) {
                pairs[2 * written] = shape_tag(a);
                pairs[2 * written + 1] = shape_tag(b);
                written += 1;
            }
        }
    }
    return written;
}

// How many pairs `vp_events` has for `which`, counting those it would leave out.
int vp_event_count(uint32_t world, int which) {
    b2WorldId id = b2LoadWorldId(world);
    if (which < 2) {
        b2SensorEvents events = b2World_GetSensorEvents(id);
        return which == 0 ? events.beginCount : events.endCount;
    }
    b2ContactEvents events = b2World_GetContactEvents(id);
    return which == 2 ? events.beginCount : events.endCount;
}

// The points where a body touches others now: up to `capacity` of them, each as x, y,
// the normal's x and y, and the tags of the two shapes (as floats would lose bits, the
// tags go to `tags`, two a point). Returns how many points it wrote.
int vp_body_contacts(uint64_t body, float *points, uint32_t *tags, int capacity) {
    b2BodyId id = b2LoadBodyId(body);
    b2ContactData contacts[16];
    int count = b2Body_GetContactData(id, contacts, 16);
    int written = 0;
    for (int i = 0; i < count; i++) {
        b2Pos centre = b2Body_GetWorldCenter(b2Shape_GetBody(contacts[i].shapeIdA));
        for (int j = 0; j < contacts[i].manifold.pointCount && written < capacity; j++) {
            // A manifold also holds points that are near and not yet touching.
            if (contacts[i].manifold.points[j].separation > 2.0f * B2_LINEAR_SLOP) {
                continue;
            }
            points[4 * written] = (float)centre.x + contacts[i].manifold.points[j].anchorA.x;
            points[4 * written + 1] = (float)centre.y + contacts[i].manifold.points[j].anchorA.y;
            points[4 * written + 2] = contacts[i].manifold.normal.x;
            points[4 * written + 3] = contacts[i].manifold.normal.y;
            tags[2 * written] = shape_tag(contacts[i].shapeIdA);
            tags[2 * written + 1] = shape_tag(contacts[i].shapeIdB);
            written += 1;
        }
    }
    return written;
}

// ---- Queries ----

typedef struct {
    uint32_t tag;
    float x, y, nx, ny, fraction;
    int hit;
    // The shapes of this slot are passed over. No slot is as high as NO_SLOT.
    uint32_t skip;
} Ray;

#define NO_SLOT 0xffffffffu
// A tag is its entity's slot, and one bit on top for a one-way shape.
#define SLOT_OF(tag) ((tag) & 0x7fffffffu)

static float ray_hit(b2ShapeId shape, b2Pos point, b2Vec2 normal, float fraction, void *context) {
    Ray *ray = context;
    if (SLOT_OF(shape_tag(shape)) == ray->skip) {
        // As if it were not there: the ray goes on as far as it was going.
        return -1.0f;
    }
    ray->tag = shape_tag(shape);
    ray->x = (float)point.x;
    ray->y = (float)point.y;
    ray->nx = normal.x;
    ray->ny = normal.y;
    ray->fraction = fraction;
    ray->hit = 1;
    // Nothing farther than this is wanted from here on.
    return fraction;
}

// The first shape a ray from (x, y) along (dx, dy) meets, the shapes of the slot `skip`
// passed over. Writes the point, the normal there and how far along the ray it is (0 to
// 1) to `out`, and the shape's tag.
int vp_ray(uint32_t world, float x, float y, float dx, float dy, uint64_t category, uint64_t mask,
           uint32_t skip, float *out, uint32_t *tag) {
    Ray ray = {0};
    ray.skip = skip;
    b2QueryFilter filter = {category, mask};
    b2World_CastRay(b2LoadWorldId(world), (b2Pos){x, y}, (b2Vec2){dx, dy}, filter, ray_hit, &ray);
    if (ray.hit) {
        out[0] = ray.x;
        out[1] = ray.y;
        out[2] = ray.nx;
        out[3] = ray.ny;
        out[4] = ray.fraction;
        *tag = ray.tag;
    }
    return ray.hit;
}

// The first shape a box centred on (x, y), with half sizes (hw, hh), meets when moved
// along (dx, dy). Writes what `vp_ray` writes: the point where they touch, the normal
// there, and how much of the move was made (0 when it touches something where it starts).
int vp_cast(uint32_t world, float x, float y, float hw, float hh, float dx, float dy, uint64_t category,
            uint64_t mask, uint32_t skip, float *out, uint32_t *tag) {
    Ray ray = {0};
    ray.skip = skip;
    b2QueryFilter filter = {category, mask};
    b2Vec2 corners[4] = {{-hw, -hh}, {hw, -hh}, {hw, hh}, {-hw, hh}};
    b2ShapeProxy proxy = b2MakeProxy(corners, 4, 0.0f);
    b2World_CastShape(b2LoadWorldId(world), (b2Pos){x, y}, &proxy, (b2Vec2){dx, dy}, filter, ray_hit, &ray);
    if (ray.hit) {
        out[0] = ray.x;
        out[1] = ray.y;
        out[2] = ray.nx;
        out[3] = ray.ny;
        out[4] = ray.fraction;
        *tag = ray.tag;
    }
    return ray.hit;
}

typedef struct {
    uint32_t *tags;
    int capacity;
    int count;
} Found;

static bool overlap_found(b2ShapeId shape, void *context) {
    Found *found = context;
    if (found->count < found->capacity) {
        found->tags[found->count] = shape_tag(shape);
    }
    found->count += 1;
    return true;
}

// The shapes that touch the box centred on (x, y) with the given half sizes. Writes up
// to `capacity` tags and returns how many shapes there are, which may be more.
int vp_overlap_box(uint32_t world, float x, float y, float half_w, float half_h, uint64_t category,
                   uint64_t mask, uint32_t *tags, int capacity) {
    Found found = {tags, capacity, 0};
    b2Vec2 corners[4] = {{-half_w, -half_h}, {half_w, -half_h}, {half_w, half_h}, {-half_w, half_h}};
    b2ShapeProxy proxy = b2MakeProxy(corners, 4, 0.0f);
    b2QueryFilter filter = {category, mask};
    b2World_OverlapShape(b2LoadWorldId(world), (b2Pos){x, y}, &proxy, filter, overlap_found, &found);
    return found.count;
}

// ---- The mover: a capsule that is moved by hand and asks what is in its way ----

typedef struct {
    float *planes;
    uint32_t *tags;
    int capacity;
    int count;
    float x, y;
} Planes;

static bool plane_found(b2ShapeId shape, const b2PlaneResult *result, void *context) {
    Planes *planes = context;
    if (result->hit && planes->count < planes->capacity) {
        float *plane = planes->planes + 5 * planes->count;
        plane[0] = result->plane.normal.x;
        plane[1] = result->plane.normal.y;
        plane[2] = result->plane.offset;
        // Box2D gives the point in the frame of the shape's body; the caller wants it
        // relative to the mover.
        b2Pos point = b2Body_GetWorldPoint(b2Shape_GetBody(shape), result->point);
        plane[3] = (float)point.x - planes->x;
        plane[4] = (float)point.y - planes->y;
        planes->tags[planes->count] = shape_tag(shape);
        planes->count += 1;
    }
    return true;
}

// What an upright capsule at (x, y), whose two centres are `half` above and below it,
// touches. Each plane is five numbers: the normal's x and y, how deep the capsule is in
// (the plane's offset), and the touched point relative to (x, y). Returns how many.
int vp_mover_collide(uint32_t world, float x, float y, float half, float radius, uint64_t category,
                     uint64_t mask, float *planes, uint32_t *tags, int capacity) {
    Planes found = {planes, tags, capacity, 0, x, y};
    b2Capsule capsule = {{0.0f, -half}, {0.0f, half}, radius};
    b2QueryFilter filter = {category, mask};
    b2World_CollideMover(b2LoadWorldId(world), (b2Pos){x, y}, &capsule, filter, plane_found, &found);
    return found.count;
}

// How much of the move (dx, dy) the same capsule can make before it meets something,
// 0 to 1. A shape it is already inside does not stop it.
float vp_mover_cast(uint32_t world, float x, float y, float half, float radius, float dx, float dy,
                    uint64_t category, uint64_t mask) {
    b2Capsule capsule = {{0.0f, -half}, {0.0f, half}, radius};
    b2QueryFilter filter = {category, mask};
    return b2World_CastMover(b2LoadWorldId(world), (b2Pos){x, y}, &capsule, (b2Vec2){dx, dy}, filter);
}

// ---- Trigonometry that gives the same bits everywhere: Box2D's own ----

void vp_cos_sin(float radians, float *out) {
    b2CosSin both = b2ComputeCosSin(radians);
    out[0] = both.cosine;
    out[1] = both.sine;
}
