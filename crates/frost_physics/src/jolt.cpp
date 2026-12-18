// The whole of Jolt that `frost_physics` uses, as functions that take and return numbers,
// arrays of numbers and one handle the Rust side never looks into. Jolt's own types
// (settings, ids, shapes, listeners) stop here, so the Rust side declares none of them and
// cannot get a layout wrong; `space.rs` is the only caller.
//
// Lengths are metres, angles radians and turns quaternions (x, y, z, w) throughout: the
// Rust side converts. A body is named by a number the Rust side chooses (its index in
// Jolt's table, which is how a snapshot can be put back into another space: the same
// numbers name the same bodies there) and carries a 64-bit tag the Rust side chooses too.

#include <Jolt/Jolt.h>

#include <Jolt/Core/Factory.h>
#include <Jolt/Core/JobSystemSingleThreaded.h>
#include <Jolt/Core/TempAllocator.h>
#include <Jolt/Physics/Body/BodyCreationSettings.h>
#include <Jolt/Physics/Body/BodyLock.h>
#include <Jolt/Physics/Character/CharacterVirtual.h>
#include <Jolt/Physics/Collision/Shape/BoxShape.h>
#include <Jolt/Physics/Collision/Shape/CapsuleShape.h>
#include <Jolt/Physics/Collision/Shape/ConvexHullShape.h>
#include <Jolt/Physics/Collision/Shape/CylinderShape.h>
#include <Jolt/Physics/Collision/Shape/HeightFieldShape.h>
#include <Jolt/Physics/Collision/Shape/MeshShape.h>
#include <Jolt/Physics/Collision/Shape/SphereShape.h>
#include <Jolt/Physics/Collision/CastResult.h>
#include <Jolt/Physics/Collision/CollisionCollectorImpl.h>
#include <Jolt/Physics/Collision/ContactListener.h>
#include <Jolt/Physics/Collision/GroupFilter.h>
#include <Jolt/Physics/Constraints/DistanceConstraint.h>
#include <Jolt/Physics/Constraints/FixedConstraint.h>
#include <Jolt/Physics/Constraints/HingeConstraint.h>
#include <Jolt/Physics/Constraints/PointConstraint.h>
#include <Jolt/Physics/Constraints/SliderConstraint.h>
#include <Jolt/Physics/Collision/RayCast.h>
#include <Jolt/Physics/Collision/ShapeCast.h>
#include <Jolt/Physics/Collision/CollideShape.h>
#include <Jolt/Physics/PhysicsSystem.h>
#include <Jolt/Physics/StateRecorderImpl.h>
#include <Jolt/Physics/Vehicle/VehicleConstraint.h>
#include <Jolt/Physics/Vehicle/WheeledVehicleController.h>
#include <Jolt/RegisterTypes.h>

#include "jolt_contacts.h"
#include "jolt_jobs.h"

#include <algorithm>
#include <cfloat>
#include <set>
#include <cstdint>
#include <cstring>
#include <mutex>
#include <string>
#include <vector>

JPH_SUPPRESS_WARNINGS

using namespace JPH;

namespace {

// Jolt prints through this; the engine says nothing it did not decide to say.
void quiet(const char *, ...) {}

// Jolt's allocator, factory and types are set up once for the program, by whichever
// space is made first (a function's static is set up once even with threads).
void set_up() {
    static const bool ready = [] {
        RegisterDefaultAllocator();
        Trace = quiet;
        Factory::sInstance = new Factory();
        RegisterTypes();
        return true;
    }();
    (void)ready;
}

// An object layer is the collider's 16 layer bits, then its 16 mask bits: two meet
// when each is on a layer the other's mask has. One broad-phase layer holds everything.
bool meets(ObjectLayer a, ObjectLayer b) { return (a & (b >> 16) & 0xffff) != 0 && (b & (a >> 16) & 0xffff) != 0; }

class Pairs final : public ObjectLayerPairFilter {
  public:
    bool ShouldCollide(ObjectLayer a, ObjectLayer b) const override { return meets(a, b); }
};

class Broad final : public BroadPhaseLayerInterface {
  public:
    uint GetNumBroadPhaseLayers() const override { return 1; }
    BroadPhaseLayer GetBroadPhaseLayer(ObjectLayer) const override { return BroadPhaseLayer(0); }
#if defined(JPH_EXTERNAL_PROFILE) || defined(JPH_PROFILE_ENABLED)
    const char *GetBroadPhaseLayerName(BroadPhaseLayer) const override { return "all"; }
#endif
};

class Everything final : public ObjectVsBroadPhaseLayerFilter {
  public:
    bool ShouldCollide(ObjectLayer, BroadPhaseLayer) const override { return true; }
};

// The most of each thing one space holds besides bodies (whose most the Rust side gives).
// Jolt sets its tables aside when the space is made, so these are what a game can have
// at once, and memory it takes whether or not.
constexpr uint MOST_PAIRS = 262144;
constexpr uint MOST_CONTACTS = 131072;
// Scratch memory for one step, taken once; a step that needs more takes it from malloc.
constexpr uint SCRATCH = 8 * 1024 * 1024;

// Which pairs of bodies a joint between them keeps from colliding: every body is in a
// group of its own, numbered as the body is, and this decides for each pair of groups.
class Apart final : public GroupFilter {
  public:
    std::multiset<uint64_t> pairs;

    static uint64_t key(uint32_t a, uint32_t b) { return (uint64_t)std::min(a, b) << 32 | std::max(a, b); }
    bool CanCollide(const CollisionGroup &a, const CollisionGroup &b) const override {
        return pairs.count(key(a.GetGroupID(), b.GetGroupID())) == 0;
    }
};

struct Space {
    Pairs pairs;
    Broad broad;
    Everything everything;
    TempAllocatorImplWithMallocFallback scratch{SCRATCH};
    // Who runs a step's jobs: this thread alone, or the program's pool of workers as well
    // (none when the space asked for no threads). Either way the step comes to the same
    // bits (Jolt is deterministic whatever runs its jobs, on any number of threads).
    JobSystemSingleThreaded alone{cMaxPhysicsJobs};
    std::unique_ptr<Pooled> pooled;
    PhysicsSystem system;
    Seen seen;
    // The last state saved, until it is copied out.
    std::string saved;
    // Movers (Jolt's virtual characters), by the number of the body each has inside it.
    std::vector<Ref<CharacterVirtual>> movers;
    Ref<Apart> apart = new Apart();
    // Joints by the number the Rust side gave each; null where none is.
    std::vector<Ref<TwoBodyConstraint>> joints;
    // For each joint, the pair of bodies it keeps apart (0: none).
    std::vector<uint64_t> kept_apart;
    // Vehicles by the number the Rust side gave each; null where none is.
    std::vector<Ref<VehicleConstraint>> vehicles;
};

// A body by its number, or the world for the largest number there is.
Body *body_of(Space *space, uint32_t number) {
    if (number == UINT32_MAX)
        return &Body::sFixedToWorld;
    return space->system.GetBodyLockInterfaceNoLock().TryGetBody(BodyID(number));
}

// Wakes a body that can move; one that never moves has nothing to wake.
void wake(Space *space, Body *body) {
    if (body != &Body::sFixedToWorld && !body->IsStatic())
        space->system.GetBodyInterfaceNoLock().ActivateBody(body->GetID());
}

// The turn a hinge, a slider or a weld holds its bodies to, which a snapshot keeps: in
// jolt_turns.h, which only this file includes.
#include "jolt_turns.h"

// Adds a joint made from `settings` as number `number` between `to` and `from`: 1 when
// both are bodies and Jolt made it.
int add_joint(Space *space, uint32_t number, uint32_t to, uint32_t from, TwoBodyConstraintSettings &settings, int collide) {
    Body *one = body_of(space, to), *other = body_of(space, from);
    if (one == nullptr || other == nullptr)
        return 0;
    // Joints are solved in the order of their numbers, whatever order they were added in.
    settings.mConstraintPriority = number;
    TwoBodyConstraint *joint = settings.Create(*one, *other);
    if (joint == nullptr)
        return 0;
    if (space->joints.size() <= number) {
        space->joints.resize(number + 1);
        space->kept_apart.resize(number + 1, 0);
    }
    space->joints[number] = joint;
    space->system.AddConstraint(joint);
    uint64_t pair = Apart::key(to, from);
    space->kept_apart[number] = collide || to == UINT32_MAX ? 0 : pair;
    if (space->kept_apart[number] != 0)
        space->apart->pairs.insert(pair);
    wake(space, one);
    wake(space, other);
    return 1;
}

// What a mover walks into: everything but movers (two movers pass through each other, as
// in 2D) and sensors.
class NotMovers final : public BodyFilter {
  public:
    explicit NotMovers(const Space *space) : space(space) {}
    bool ShouldCollide(const BodyID &id) const override {
        uint32_t at = id.GetIndex();
        return at >= space->movers.size() || space->movers[at] == nullptr;
    }
    bool ShouldCollideLocked(const Body &body) const override { return !body.IsSensor(); }

  private:
    const Space *space;
};

BodyInterface &bodies(Space *space) { return space->system.GetBodyInterfaceNoLock(); }

// What a question looks at: solid bodies on a layer of `mask`.
struct Asked final : public ObjectLayerFilter {
    uint32_t mask;
    bool ShouldCollide(ObjectLayer layer) const override { return (layer & mask & 0xffff) != 0; }
};
// A body a question may meet: not a sensor, and not the body numbered `skip` (the thing
// the question passes over, so that Jolt never works out a touch the answer leaves out).
struct Solid final : public BodyFilter {
    uint32_t skip = UINT32_MAX;
    bool ShouldCollideLocked(const Body &body) const override {
        return !body.IsSensor() && body.GetID().GetIndex() != skip;
    }
};

// The box of half extents `half`, rounded as a body's box is.
Ref<BoxShape> box_of(const float *half) {
    Vec3 extent(half[0], half[1], half[2]);
    return new BoxShape(extent, std::min(cDefaultConvexRadius, 0.5f * extent.ReduceMin()));
}

// The shape a question asks about, unturned and standing along y: 0 a box (`size` its
// three half extents, rounded as a body's box is), 1 a ball (size[0] its radius), 2 a
// capsule (size[0] its radius, size[1] half the length of its straight middle). Null for
// another number.
RefConst<Shape> asked_shape(int shape, const float *size) {
    switch (shape) {
    case 0:
        return box_of(size).GetPtr();
    case 1:
        return new SphereShape(size[0]);
    case 2:
        return new CapsuleShape(size[1], size[0]);
    default:
        return nullptr;
    }
}

// What a wheel stands on: Jolt's ray down its suspension, but of two bodies met equally
// far the one with the lower number, since a snapshot does not keep Jolt's order of
// finding them. A sensor is not ground, nor is a face steeper than 80 degrees.
class Ground final : public VehicleCollisionTesterRay {
  public:
    using VehicleCollisionTesterRay::VehicleCollisionTesterRay;

    bool Collide(PhysicsSystem &system, const VehicleConstraint &vehicle, uint wheel, RVec3Arg origin, Vec3Arg direction,
                 const BodyID &own, Body *&body, SubShapeID &part, RVec3 &at, Vec3 &normal, float &length) const override {
        struct Nearest final : public CastRayCollector {
            PhysicsSystem *system;
            RRayCast ray;
            const Body *body = nullptr;
            RayCastResult met;
            Vec3 normal;

            void AddHit(const RayCastResult &hit) override {
                bool nearer = hit.mFraction < met.mFraction || (hit.mFraction == met.mFraction && hit.mBodyID.GetIndex() < met.mBodyID.GetIndex());
                BodyLockRead lock(system->GetBodyLockInterfaceNoLock(), hit.mBodyID);
                if ((body != nullptr && !nearer) || !lock.Succeeded() || lock.GetBody().IsSensor())
                    return;
                Vec3 facing = lock.GetBody().GetWorldSpaceSurfaceNormal(hit.mSubShapeID2, ray.GetPointOnRay(hit.mFraction));
                if (facing.GetY() > Cos(DegreesToRadians(80.0f))) {
                    body = &lock.GetBody();
                    met = hit;
                    normal = facing;
                }
            }
        };
        const WheelSettings *settings = vehicle.GetWheel(wheel)->GetSettings();
        float reach = settings->mSuspensionMaxLength + settings->mRadius;
        Nearest nearest;
        nearest.system = &system;
        nearest.ray = RRayCast{origin, reach * direction};
        system.GetNarrowPhaseQueryNoLock().CastRay(nearest.ray, RayCastSettings(), nearest, system.GetDefaultBroadPhaseLayerFilter(GetObjectLayer()),
                                                   system.GetDefaultLayerFilter(GetObjectLayer()), IgnoreSingleBodyFilter(own));
        if (nearest.body == nullptr)
            return false;
        body = const_cast<Body *>(nearest.body);
        part = nearest.met.mSubShapeID2;
        at = nearest.ray.GetPointOnRay(nearest.met.mFraction);
        normal = nearest.normal;
        length = std::max(0.0f, reach * nearest.met.mFraction - settings->mRadius);
        return true;
    }
};

// Vehicle `number`, or null.
VehicleConstraint *vehicle_of(Space *space, uint32_t number) {
    return number < space->vehicles.size() ? space->vehicles[number].GetPtr() : nullptr;
}

} // namespace

extern "C" {

// ---- The space ----

// A space for at most `most_bodies` bodies, numbered from 0. With `threads` above 0, a
// step of many bodies hands its jobs to the program's pool through `hand` (see `Hand`),
// for up to that many of its workers; 0 runs them on the calling thread (and is all a
// web build without threads can do).
void *vj_space_create(float gravity_x, float gravity_y, float gravity_z, uint32_t most_bodies, uint32_t threads,
                      Hand hand, void *handed) {
    set_up();
    Space *space = new Space();
#if defined(JPH_CPU_WASM) && !defined(__EMSCRIPTEN_PTHREADS__)
    threads = 0;
#endif
    if (threads > 0 && hand != nullptr)
        space->pooled.reset(new Pooled(hand, handed, threads));
    space->system.Init(most_bodies, 0, MOST_PAIRS, MOST_CONTACTS, space->broad, space->everything, space->pairs);
    space->system.SetGravity(Vec3(gravity_x, gravity_y, gravity_z));
    space->system.SetContactListener(&space->seen);
    return space;
}

void vj_space_destroy(void *space) { delete static_cast<Space *>(space); }

// One step of `dt` seconds, checked for collisions `collisions` times inside it. What
// touched in it is kept for vj_space_touched.
// The work of the next step, by the last: its awake bodies and the pairs that touched.
uint32_t vj_space_work(void *space) {
    Space *s = static_cast<Space *>(space);
    return s->system.GetNumActiveBodies(EBodyType::RigidBody) + uint32_t(s->seen.copy(nullptr, 0) / 2);
}

uint32_t vj_space_step(void *space, float dt, int collisions, int threads) {
    Space *s = static_cast<Space *>(space);
    s->seen.clear();
    JobSystem *jobs = &s->alone;
    if (s->pooled && threads > 1) {
        s->pooled->spread(uint(threads - 1));
        jobs = s->pooled.get();
    }
    return static_cast<uint32_t>(s->system.Update(dt, collisions, &s->scratch, jobs));
}

// How many numbers the last step's touching pairs are (two a pair), and, when `capacity`
// is that many or more, those numbers written into `out`.
int vj_space_touched(void *space, uint32_t *out, int capacity) {
    return static_cast<Space *>(space)->seen.copy(out, capacity);
}

// Saves everything a step changes (places, motion, sleep, contacts, joints' state) and
// returns how many bytes it is; vj_space_saved copies them out.
int vj_space_save(void *space) {
    Space *s = static_cast<Space *>(space);
    StateRecorderImpl recorder;
    s->system.SaveState(recorder);
    // Then each mover's own state, by number: Jolt keeps it beside the space, not in it.
    for (const Ref<CharacterVirtual> &mover : s->movers)
        if (mover != nullptr)
            mover->SaveState(recorder);
    s->saved = recorder.GetData();
    return (int)s->saved.size();
}

// Copies the bytes vj_space_save last returned the size of into `out`, then lets them go.
void vj_space_saved(void *space, uint8_t *out) {
    Space *s = static_cast<Space *>(space);
    memcpy(out, s->saved.data(), s->saved.size());
    std::string().swap(s->saved);
}

// Puts back a state of `size` bytes that vj_space_save made in a space with the same
// bodies, by number and shape, and the same joints in the same order. 1 when it took.
int vj_space_restore(void *space, const uint8_t *state, int size) {
    Space *s = static_cast<Space *>(space);
    StateRecorderImpl recorder;
    recorder.WriteBytes(state, (size_t)size);
    recorder.Rewind();
    if (!s->system.RestoreState(recorder))
        return 0;
    for (const Ref<CharacterVirtual> &mover : s->movers)
        if (mover != nullptr)
            mover->RestoreState(recorder);
    return recorder.IsFailed() ? 0 : 1;
}

// How many bodies Jolt moves in its next step: those that do not sleep.
int vj_space_awake(void *space) {
    return (int)static_cast<Space *>(space)->system.GetNumActiveBodies(EBodyType::RigidBody);
}

// ---- Questions ----

// What a ray, a moved shape and a shape in place meet: in jolt_questions.h, which only
// this file includes, to keep each file short.
#include "jolt_questions.h"

// ---- Bodies ----

// Makes body number `number` (below the space's most, not in use) and adds it.
// kind: 0 static, 1 kinematic, 2 dynamic. shape: 0 box (size: three half extents),
// 1 sphere (size[0]: radius), 2 capsule (size[0]: radius, size[1]: half the length of
// its middle, upright), 3 cylinder (size[0]: radius, size[1]: half its height, upright),
// 4 a static ground: size[0] by size[0] `heights`, spaced size[1], size[2] (Form::Ground),
// 5 a mesh of triangles that does not move but kinematically (Form::Mesh): `count` corners
// x, y, z in `points` and `corners` three a triangle, size[0] of them, 6 the convex hull of
// `count` corners in `points` (Form::Hull).
// pose: x, y, z, then the turn as x, y, z, w. motion: velocity x, y, z, then turning
// speed about x, y, z. stuff: friction, bounce, density, gravity, damping. flags: 1 it
// never turns, 2 checked along its path (a bullet), 4 a sensor, 8 a sensor that meets
// static bodies too. Returns 0 when Jolt could not make it (a shape it refuses).
int vj_body_create(void *space, uint32_t number, uint64_t tag, int kind, int shape, const float *size,
                   const float *pose, const float *motion, const float *stuff, int flags, uint32_t layer,
                   uint32_t mask, const float *heights, const float *points, uint32_t count,
                   const uint32_t *corners) {
    // made: a shape the collider's density is given to; ground: one made whole (a ground, a
    // mesh, a hull, whose settings carry the density).
    Ref<ConvexShape> made; RefConst<Shape> ground;
    switch (shape) {
    case 0: {
        Vec3 half(size[0], size[1], size[2]);
        // Jolt rounds a box's corners by this much, and the box must be thicker than it.
        float rounded = std::min(cDefaultConvexRadius, 0.5f * half.ReduceMin());
        made = new BoxShape(half, rounded);
        break;
    }
    case 1:
        made = new SphereShape(size[0]);
        break;
    case 2:
        made = new CapsuleShape(size[1], size[0]);
        break;
    case 3: {
        float rounded = std::min(cDefaultConvexRadius, 0.5f * std::min(size[0], size[1]));
        made = new CylinderShape(size[1], size[0], rounded);
        break;
    }
    case 4: {
        Vec3 corner(-0.5f * (size[0] - 1) * size[1], 0, -0.5f * (size[0] - 1) * size[2]);
        auto field = HeightFieldShapeSettings(heights, corner, Vec3(size[1], 1, size[2]), uint32_t(size[0])).Create();
        if (field.HasError()) return 0;
        ground = field.Get();
    } break;
    case 5: {
        VertexList list;
        list.reserve(count);
        for (uint32_t i = 0; i < count; ++i)
            list.push_back(Float3(points[i * 3], points[i * 3 + 1], points[i * 3 + 2]));
        IndexedTriangleList triangles;
        uint32_t three = uint32_t(size[0]);
        if (three == 0) return 0;
        triangles.reserve(three);
        for (uint32_t i = 0; i < three; ++i)
            triangles.push_back(IndexedTriangle(corners[i * 3], corners[i * 3 + 1], corners[i * 3 + 2], 0));
        auto mesh = MeshShapeSettings(std::move(list), std::move(triangles)).Create();
        if (mesh.HasError()) return 0;
        ground = mesh.Get();
    } break;
    case 6: {
        Array<Vec3> list;
        list.reserve(count);
        for (uint32_t i = 0; i < count; ++i)
            list.push_back(Vec3(points[i * 3], points[i * 3 + 1], points[i * 3 + 2]));
        ConvexHullShapeSettings settings(list, cDefaultConvexRadius);
        settings.mDensity = stuff[2];
        auto hull = settings.Create();
        // Corners in one plane make a hull Jolt takes, with no volume: nothing a body can be.
        if (hull.HasError() || !(hull.Get()->GetVolume() > 0.0f)) return 0;
        ground = hull.Get();
    } break;
    default:
        return 0;
    }
    if (made) made->SetDensity(stuff[2]);
    EMotionType motion_type = kind == 0 ? EMotionType::Static : kind == 1 ? EMotionType::Kinematic : EMotionType::Dynamic;
    ObjectLayer object_layer = ObjectLayer(layer | mask << 16);
    BodyCreationSettings settings(made ? RefConst<Shape>(made) : ground, RVec3(pose[0], pose[1], pose[2]), Quat(pose[3], pose[4], pose[5], pose[6]).Normalized(),
                                  motion_type, object_layer);
    settings.mUserData = tag;
    settings.mLinearVelocity = Vec3(motion[0], motion[1], motion[2]);
    settings.mAngularVelocity = Vec3(motion[3], motion[4], motion[5]);
    settings.mFriction = stuff[0];
    settings.mRestitution = stuff[1];
    settings.mGravityFactor = stuff[3];
    settings.mLinearDamping = stuff[4];
    if (flags & 1)
        settings.mAllowedDOFs = EAllowedDOFs::TranslationX | EAllowedDOFs::TranslationY | EAllowedDOFs::TranslationZ;
    if (flags & 2)
        settings.mMotionQuality = EMotionQuality::LinearCast;
    settings.mIsSensor = (flags & 4) != 0;
    settings.mCollisionGroup = CollisionGroup(static_cast<Space *>(space)->apart, number, 0);
    settings.mCollideKinematicVsNonDynamic = (flags & 8) != 0;
    Body *body = bodies(static_cast<Space *>(space)).CreateBodyWithID(BodyID(number), settings);
    if (body == nullptr)
        return 0;
    bodies(static_cast<Space *>(space)).AddBody(body->GetID(), kind == 0 ? EActivation::DontActivate : EActivation::Activate);
    return 1;
}

// 1 when the body moves in the next step, 0 when it sleeps or never moves.
int vj_body_awake(void *space, uint32_t number) {
    return bodies(static_cast<Space *>(space)).IsActive(BodyID(number)) ? 1 : 0;
}

void vj_body_destroy(void *space, uint32_t number) {
    BodyInterface &all = bodies(static_cast<Space *>(space));
    all.RemoveBody(BodyID(number));
    all.DestroyBody(BodyID(number));
}

// Writes 13 numbers into out: place x, y, z, turn x, y, z, w, velocity x, y, z, turning
// speed about x, y, z.
void vj_body_get(void *space, uint32_t number, float *out) {
    BodyInterface &all = bodies(static_cast<Space *>(space));
    RVec3 at;
    Quat turn;
    all.GetPositionAndRotation(BodyID(number), at, turn);
    Vec3 speed = all.GetLinearVelocity(BodyID(number)), spin = all.GetAngularVelocity(BodyID(number));
    const float numbers[13] = {float(at.GetX()), float(at.GetY()), float(at.GetZ()), turn.GetX(), turn.GetY(), turn.GetZ(),
                               turn.GetW(), speed.GetX(), speed.GetY(), speed.GetZ(), spin.GetX(), spin.GetY(), spin.GetZ()};
    for (int i = 0; i < 13; ++i)
        out[i] = numbers[i];
}

// For a dynamic body: writes 13 numbers into out (its mass, its centre of mass x, y, z,
// then its inverse inertia about that centre in the world's axes, row by row) and returns
// 1; 0 for any other body.
int vj_body_mass(void *space, uint32_t number, float *out) {
    BodyLockRead lock(static_cast<Space *>(space)->system.GetBodyLockInterfaceNoLock(), BodyID(number));
    if (!lock.Succeeded() || !lock.GetBody().IsDynamic())
        return 0;
    const Body &body = lock.GetBody();
    float inverse = body.GetMotionProperties()->GetInverseMass();
    if (inverse <= 0.0f)
        return 0;
    RVec3 centre = body.GetCenterOfMassPosition();
    Mat44 turning = body.GetInverseInertia();
    out[0] = 1.0f / inverse;
    out[1] = float(centre.GetX());
    out[2] = float(centre.GetY());
    out[3] = float(centre.GetZ());
    for (int row = 0; row < 3; ++row)
        for (int column = 0; column < 3; ++column)
            out[4 + row * 3 + column] = turning(row, column);
    return 1;
}

// Puts a body somewhere else at once (pose: as for vj_body_create), and wakes it.
void vj_body_set_pose(void *space, uint32_t number, const float *pose) {
    bodies(static_cast<Space *>(space))
        .SetPositionAndRotation(BodyID(number), RVec3(pose[0], pose[1], pose[2]), Quat(pose[3], pose[4], pose[5], pose[6]).Normalized(),
                                EActivation::Activate);
}

// Sets how a body moves (motion: as for vj_body_create), and wakes it.
void vj_body_set_motion(void *space, uint32_t number, const float *motion) {
    bodies(static_cast<Space *>(space))
        .SetLinearAndAngularVelocity(BodyID(number), Vec3(motion[0], motion[1], motion[2]), Vec3(motion[3], motion[4], motion[5]));
}

// ---- Joints ----

void vj_joint_drive(void *space, uint32_t number, const float *motor);

// Makes joint `number` (not in use) between body `to` (UINT32_MAX: the world) and body
// `from`, of `kind`: 0 distance, 1 revolute (a hinge), 2 prismatic (a slider), 3 weld,
// 4 ball. n, in metres and radians: 0-2 where it holds `from`, in `from`'s own frame;
// 3-5 where a distance joint holds `to`, in `to`'s frame; 6-8 the hinge's axle or the
// slider's line, one long, in `to`'s frame; 9 a distance joint's length (0: as far apart
// as the two points are); 10 the least and 11 the most it turns, slides or stretches
// (with `limit`); 12 its motor's speed and 13 its most torque or force (0: no motor); 14
// its spring's swings a second (0: none) and 15 the spring's damping; 16 where a hinge's or
// a slider's spring pulls it to (vj_joint_drive). `collide`: whether the two still
// collide. Made where the bodies are now. 1 when made.
int vj_joint_create(void *space, uint32_t number, uint32_t to, uint32_t from, int kind, const float *n, int limit,
                    int collide) {
    Space *s = static_cast<Space *>(space);
    Body *one = body_of(s, to), *other = body_of(s, from);
    if (one == nullptr || other == nullptr)
        return 0;
    RVec3 held = other->GetWorldTransform() * Vec3(n[0], n[1], n[2]);
    RVec3 far = one->GetWorldTransform() * Vec3(n[3], n[4], n[5]);
    Vec3 axis = (one->GetRotation() * Vec3(n[6], n[7], n[8])).NormalizedOr(Vec3::sAxisZ());
    Vec3 normal = axis.GetNormalizedPerpendicular();
    SpringSettings spring(ESpringMode::FrequencyAndDamping, n[14], n[15]);
    float most = n[13] > 0.0f ? n[13] : FLT_MAX;
    switch (kind) {
    case 0: {
        DistanceConstraintSettings d;
        d.mPoint1 = far;
        d.mPoint2 = held;
        float length = n[9] > 0.0f ? n[9] : -1.0f;
        d.mMinDistance = limit ? n[10] : length;
        d.mMaxDistance = limit ? n[11] : length;
        d.mLimitsSpringSettings = spring;
        return add_joint(s, number, to, from, d, collide);
    }
    case 1: {
        HingeConstraintSettings h;
        h.mPoint1 = h.mPoint2 = held;
        h.mHingeAxis1 = h.mHingeAxis2 = axis;
        h.mNormalAxis1 = h.mNormalAxis2 = normal;
        if (limit) {
            h.mLimitsMin = std::clamp(n[10], -JPH_PI, 0.0f);
            h.mLimitsMax = std::clamp(n[11], 0.0f, JPH_PI);
        }
        h.mMotorSettings = MotorSettings(n[14], n[15], most, most);
        if (add_joint(s, number, to, from, h, collide) == 0)
            return 0;
        break;
    }
    case 2: {
        SliderConstraintSettings l;
        l.mPoint1 = l.mPoint2 = held;
        l.mSliderAxis1 = l.mSliderAxis2 = axis;
        l.mNormalAxis1 = l.mNormalAxis2 = normal;
        if (limit) {
            l.mLimitsMin = std::min(n[10], 0.0f);
            l.mLimitsMax = std::max(n[11], 0.0f);
        }
        l.mMotorSettings = MotorSettings(n[14], n[15], most, most);
        if (add_joint(s, number, to, from, l, collide) == 0)
            return 0;
        break;
    }
    case 3: {
        FixedConstraintSettings f;
        f.mAutoDetectPoint = true;
        return add_joint(s, number, to, from, f, collide);
    }
    case 4: {
        PointConstraintSettings p;
        p.mPoint1 = p.mPoint2 = held;
        return add_joint(s, number, to, from, p, collide);
    }
    default:
        return 0;
    }
    vj_joint_drive(space, number, n + 12);
    return 1;
}

// A hinge's or a slider's motor, and what a joint reads: in jolt_joints.h, which only this
// file includes, to keep each file short.
#include "jolt_joints.h"

// How many bytes describe joint `number` in its two bodies' own frames, and with room
// enough, those bytes: what vj_joint_again makes the same joint from.
int vj_joint_frames(void *space, uint32_t number, uint8_t *out, int capacity) {
    Space *s = static_cast<Space *>(space);
    if (number >= s->joints.size() || s->joints[number] == nullptr)
        return 0;
    StateRecorderImpl recorder;
    s->joints[number]->GetConstraintSettings()->SaveBinaryState(recorder);
    // Then the turn it holds its bodies to, which the settings do not carry (see `Reach`).
    if (const Quat *turn = turn_of(s->joints[number])) {
        const float q[4] = {turn->GetX(), turn->GetY(), turn->GetZ(), turn->GetW()};
        recorder.WriteBytes(q, sizeof q);
    }
    std::string bytes = recorder.GetData();
    if ((size_t)capacity >= bytes.size())
        memcpy(out, bytes.data(), bytes.size());
    return (int)bytes.size();
}

// Makes joint `number` again, between `to` and `from`, from `size` bytes vj_joint_frames
// gave: where it holds each body and how it was made stay as they were. 1 when made.
int vj_joint_again(void *space, uint32_t number, uint32_t to, uint32_t from, const uint8_t *frames, int size,
                   int collide) {
    StateRecorderImpl recorder;
    recorder.WriteBytes(frames, (size_t)size);
    recorder.Rewind();
    ConstraintSettings::ConstraintResult made = ConstraintSettings::sRestoreFromBinaryState(recorder);
    if (made.HasError())
        return 0;
    Ref<ConstraintSettings> settings = made.Get();
    // The settings take as many bytes as they write; what follows them is the turn.
    StateRecorderImpl again;
    settings->SaveBinaryState(again);
    size_t read = again.GetData().size();
    float q[4];
    bool turned = (size_t)size == read + sizeof q;
    if (turned)
        memcpy(q, frames + read, sizeof q);
    else if ((size_t)size != read)
        return 0;
    Space *s = static_cast<Space *>(space);
    if (add_joint(s, number, to, from, static_cast<TwoBodyConstraintSettings &>(*settings), collide) == 0)
        return 0;
    Quat *turn = turn_of(s->joints[number]);
    if (turned && turn != nullptr)
        *turn = Quat(q[0], q[1], q[2], q[3]);
    return 1;
}

// Writes where joint `number` holds `to`, then where it holds `from` (six numbers, in the
// world), then the hinge's axle or the slider's line in the world (three; 0 for the other
// kinds). 0 when there is no such joint.
int vj_joint_points(void *space, uint32_t number, float *out) {
    Space *s = static_cast<Space *>(space);
    if (number >= s->joints.size() || s->joints[number] == nullptr)
        return 0;
    TwoBodyConstraint *joint = s->joints[number];
    RMat44 one = joint->GetBody1()->GetCenterOfMassTransform() * joint->GetConstraintToBody1Matrix();
    RMat44 other = joint->GetBody2()->GetCenterOfMassTransform() * joint->GetConstraintToBody2Matrix();
    RVec3 a = one.GetTranslation(), b = other.GetTranslation();
    Vec3 axis = Vec3::sZero();
    if (joint->GetSubType() == EConstraintSubType::Hinge || joint->GetSubType() == EConstraintSubType::Slider)
        axis = one.GetAxisX();
    const float numbers[9] = {float(a.GetX()), float(a.GetY()), float(a.GetZ()), float(b.GetX()), float(b.GetY()), float(b.GetZ()),
                              axis.GetX(), axis.GetY(), axis.GetZ()};
    for (int i = 0; i < 9; ++i)
        out[i] = numbers[i];
    return 1;
}

// Removes joint `number`, if there is one.
void vj_joint_destroy(void *space, uint32_t number) {
    Space *s = static_cast<Space *>(space);
    if (number >= s->joints.size() || s->joints[number] == nullptr)
        return;
    TwoBodyConstraint *joint = s->joints[number];
    wake(s, joint->GetBody1());
    wake(s, joint->GetBody2());
    s->system.RemoveConstraint(joint);
    if (s->kept_apart[number] != 0)
        s->apart->pairs.erase(s->apart->pairs.find(s->kept_apart[number]));
    s->kept_apart[number] = 0;
    s->joints[number] = nullptr;
}

// ---- Vehicles ----

// Makes vehicle `number` (not in use) of body `body`, a dynamic one: a car on four wheels
// that faces +z in its body's frame, so its left is +x. Its wheels are numbered front
// left, front right, back left, back right. n, in metres, radians and newton metres: 0 a
// wheel's radius and 1 its width; 2 the track (from the left wheels to the right); 3 the
// front axle's z and 4 the back's; 5 the y of a wheel's middle with its suspension pushed
// right up and 6 how far it hangs below that; 7 the suspension's swings a second and 8 its
// damping; 9 the most the front wheels steer; 10 the engine's most torque, 11 its most
// revolutions a minute; 12 the most a brake does on each wheel and 13 the handbrake on
// each back wheel. drive: 0 the front wheels, 1 the back, 2 all four. 1 when made.
int vj_vehicle_create(void *space, uint32_t number, uint32_t body, const float *n, int drive) {
    Space *s = static_cast<Space *>(space);
    Body *chassis = body == UINT32_MAX ? nullptr : body_of(s, body);
    if (chassis == nullptr || !chassis->IsDynamic())
        return 0;
    VehicleConstraintSettings car;
    // Solved among the joints in the order of the numbers, as they are.
    car.mConstraintPriority = number;
    for (int wheel = 0; wheel < 4; ++wheel) {
        bool front = wheel < 2, left = wheel % 2 == 0;
        Ref<WheelSettingsWV> w = new WheelSettingsWV();
        // The ray down the suspension starts a wheel's radius above its highest middle.
        w->mPosition = Vec3(left ? 0.5f * n[2] : -0.5f * n[2], n[5] + n[0], front ? n[3] : n[4]);
        w->mRadius = n[0];
        w->mWidth = n[1];
        w->mSuspensionMinLength = n[0];
        w->mSuspensionMaxLength = n[0] + n[6];
        w->mSuspensionSpring = SpringSettings(ESpringMode::FrequencyAndDamping, n[7], n[8]);
        w->mMaxSteerAngle = front ? n[9] : 0.0f;
        w->mMaxBrakeTorque = n[12];
        w->mMaxHandBrakeTorque = front ? 0.0f : n[13];
        car.mWheels.push_back(w.GetPtr());
    }
    Ref<WheeledVehicleControllerSettings> controller = new WheeledVehicleControllerSettings();
    controller->mEngine.mMaxTorque = n[10];
    // The engine's least revolutions and where its gears change keep Jolt's shares of the most.
    controller->mEngine.mMaxRPM = n[11];
    controller->mEngine.mMinRPM = n[11] / 6.0f;
    controller->mTransmission.mShiftUpRPM = n[11] / 1.5f;
    controller->mTransmission.mShiftDownRPM = n[11] / 3.0f;
    for (int axle = 0; axle < 2; ++axle) {
        if (drive == 2 || drive == axle) {
            VehicleDifferentialSettings differential;
            differential.mLeftWheel = axle * 2;
            differential.mRightWheel = axle * 2 + 1;
            differential.mEngineTorqueRatio = drive == 2 ? 0.5f : 1.0f;
            controller->mDifferentials.push_back(differential);
        }
        // A bar across each axle keeps the car from leaning far into a turn.
        VehicleAntiRollBar bar;
        bar.mLeftWheel = axle * 2;
        bar.mRightWheel = axle * 2 + 1;
        car.mAntiRollBars.push_back(bar);
    }
    car.mController = controller;
    Ref<VehicleConstraint> vehicle = new VehicleConstraint(*chassis, car);
    // Its wheels meet what its body meets.
    vehicle->SetVehicleCollisionTester(new Ground(chassis->GetObjectLayer()));
    if (s->vehicles.size() <= number)
        s->vehicles.resize(number + 1);
    s->vehicles[number] = vehicle;
    s->system.AddConstraint(vehicle);
    s->system.AddStepListener(vehicle);
    wake(s, chassis);
    return 1;
}

// What vehicle `number`'s driver does until told otherwise: d is forward (-1 to 1), right
// (-1 to 1), the brake and the handbrake (0 to 1 each), then the most the car steers
// (radians). A car still rolling the other way brakes until it has stopped, and then goes
// the way asked. The middle of its back axle goes round a circle of its wheelbase over the
// tangent of how far it steers, and each front wheel is turned to roll round that circle's
// middle, the one inside the turn more (Ackermann's steering). `woke`: the driver did
// something new, so a sleeping car wakes.
void vj_vehicle_drive(void *space, uint32_t number, const float *d, int woke) {
    Space *s = static_cast<Space *>(space);
    VehicleConstraint *vehicle = vehicle_of(s, number);
    if (vehicle == nullptr)
        return;
    Body *chassis = vehicle->GetVehicleBody();
    float forward = d[0], brake = d[2];
    float rolling = (chassis->GetRotation().Conjugated() * chassis->GetLinearVelocity()).GetZ();
    if ((forward > 0.0f && rolling < -0.1f) || (forward < 0.0f && rolling > 0.1f)) {
        forward = 0.0f;
        brake = 1.0f;
    }
    float turn = d[1] * d[4], side = turn > 0.0f ? 1.0f : turn < 0.0f ? -1.0f : 0.0f;
    for (uint at = 0; at < 2; ++at) {
        Wheel *wheel = vehicle->GetWheel(at);
        WheelSettingsWV *front = const_cast<WheelSettingsWV *>(static_cast<WheelWV *>(wheel)->GetSettings());
        float base = front->mPosition.GetZ() - vehicle->GetWheel(2)->GetSettings()->mPosition.GetZ();
        if (side != 0.0f)
            front->mMaxSteerAngle = ATan2(base, base / Tan(side * turn) + side * front->mPosition.GetX());
        // As Jolt's own step turns it from what the driver does, for whoever reads it first.
        wheel->SetSteerAngle(-side * front->mMaxSteerAngle);
    }
    static_cast<WheeledVehicleController *>(vehicle->GetController())->SetDriverInput(forward, side, brake, d[3]);
    if (woke)
        wake(s, chassis);
}

// Writes 35 numbers about vehicle `number` into out and returns 1; 0 when there is none.
// 0 its speed along its own forward (metres a second), 1 its engine's revolutions a minute,
// 2 its gear (-1 reverse, 0 none, 1 and up), then eight for each wheel: its middle x, y, z
// in the world, its turn x, y, z, w (of a wheel shaped in the car's own frame, its axle
// along x) and 1 when it is on something, 0 in the air.
int vj_vehicle_get(void *space, uint32_t number, float *out) {
    VehicleConstraint *vehicle = vehicle_of(static_cast<Space *>(space), number);
    if (vehicle == nullptr)
        return 0;
    const Body *chassis = vehicle->GetVehicleBody();
    const WheeledVehicleController *controller = static_cast<const WheeledVehicleController *>(vehicle->GetController());
    out[0] = (chassis->GetRotation().Conjugated() * chassis->GetLinearVelocity()).GetZ();
    out[1] = controller->GetEngine().GetCurrentRPM();
    out[2] = float(controller->GetTransmission().GetCurrentGear());
    for (uint wheel = 0; wheel < 4; ++wheel) {
        RMat44 placed = vehicle->GetWheelWorldTransform(wheel, -Vec3::sAxisX(), Vec3::sAxisY());
        RVec3 at = placed.GetTranslation();
        Quat turn = placed.GetQuaternion().Normalized();
        const float row[8] = {float(at.GetX()), float(at.GetY()), float(at.GetZ()), turn.GetX(), turn.GetY(), turn.GetZ(), turn.GetW(),
                              vehicle->GetWheel(wheel)->HasContact() ? 1.0f : 0.0f};
        memcpy(&out[3 + wheel * 8], row, sizeof row);
    }
    return 1;
}

// Removes vehicle `number`, if there is one.
void vj_vehicle_destroy(void *space, uint32_t number) {
    Space *s = static_cast<Space *>(space);
    VehicleConstraint *vehicle = vehicle_of(s, number);
    if (vehicle == nullptr)
        return;
    wake(s, vehicle->GetVehicleBody());
    s->system.RemoveStepListener(vehicle);
    s->system.RemoveConstraint(vehicle);
    s->vehicles[number] = nullptr;
}

// ---- Movers ----

// Makes mover `number`: an upright capsule a script walks, as Jolt's virtual character,
// whose body inside it (for sensors and the bodies it pushes) is body `number` with `tag`.
// size: the capsule's radius and half the length of its straight middle; at: x, y, z.
// stuff: the steepest ground it walks on (radians), its mass (kilograms) and the most
// force it pushes with (newtons). 1 when made.
int vj_mover_create(void *space, uint32_t number, uint64_t tag, const float *size, const float *at, const float *stuff,
                    uint32_t layer, uint32_t mask) {
    Space *s = static_cast<Space *>(space);
    Ref<CharacterVirtualSettings> settings = new CharacterVirtualSettings();
    settings->mShape = new CapsuleShape(size[1], size[0]);
    settings->mInnerBodyShape = settings->mShape;
    settings->mInnerBodyIDOverride = BodyID(number);
    settings->mInnerBodyLayer = ObjectLayer(layer | mask << 16);
    // Its own number, not the next of a count the whole program shares.
    settings->mID = CharacterID(number + 1);
    settings->mMaxSlopeAngle = stuff[0];
    settings->mMass = stuff[1];
    settings->mMaxStrength = stuff[2];
    // What holds it up is what touches its lower half.
    settings->mSupportingVolume = Plane(Vec3::sAxisY(), -size[1]);
    if (s->movers.size() <= number)
        s->movers.resize(number + 1);
    s->movers[number] = new CharacterVirtual(settings, RVec3(at[0], at[1], at[2]), Quat::sIdentity(), tag, &s->system);
    // Static sensors see it as they see what moves.
    BodyLockWrite inner(s->system.GetBodyLockInterfaceNoLock(), BodyID(number));
    if (!inner.Succeeded())
        return 0;
    inner.GetBody().SetCollideKinematicVsNonDynamic(true);
    return 1;
}

// Walks mover `number` by `velocity` (x, y, z, metres a second) for `dt` seconds, carried
// by what it stands on, up and down steps of `step` metres, as far as what is in the way
// lets it. `fell`: how fast its ground went down in the last step (metres a second), which
// it keeps to as it does to this step's. Writes 10 numbers into out: where it is (x, y, z), the part of its move that was
// its own (x, y, z, metres a second), whether it stands (1 or 0), whether a kinematic body
// is pressed into it (1 or 0), and the number of the body it stands on (UINT32_MAX for
// none), as a float's bits, then how fast its ground goes down in this step.
void vj_mover_walk(void *space, uint32_t number, const float *velocity, float dt, float step, float fell, float *out) {
    Space *s = static_cast<Space *>(space);
    CharacterVirtual *mover = s->movers[number];
    // Carried by its ground: the ground's speed where it stands (a lift's, a turntable's
    // round its middle), on top of its own. The movers walk before the bodies step, so the
    // ground then moves as far as it carried the mover: Jolt's way of carrying.
    mover->UpdateGroundVelocity();
    bool stood = mover->GetGroundState() == CharacterBase::EGroundState::OnGround;
    Vec3 carried = stood ? mover->GetGroundVelocity() : Vec3::sZero();
    mover->SetLinearVelocity(Vec3(velocity[0], velocity[1], velocity[2]) + carried);
    CharacterVirtual::ExtendedUpdateSettings walk;
    // It keeps to its ground down a kerb of `step`, and down as far as a ground going down
    // went in this step or the last (a plane only pushes: without this a lift going down,
    // or one that has just stopped, would sink away from it).
    float falls = std::max(0.0f, -carried.GetY());
    walk.mStickToFloorStepDown = Vec3(0, -(step + std::max(falls, fell) * dt * 2.0f), 0);
    walk.mWalkStairsStepUp = Vec3(0, step, 0);
    ObjectLayer own = bodies(s).GetObjectLayer(BodyID(number));
    DefaultBroadPhaseLayerFilter broad(s->everything, own);
    DefaultObjectLayerFilter layers(s->pairs, own);
    NotMovers others(s);
    RVec3 from = mover->GetPosition();
    mover->ExtendedUpdate(dt, s->system.GetGravity(), walk, broad, layers, others, {}, s->scratch);
    // Awake while it moves, so that sensors and sleeping bodies see it come.
    bodies(s).ActivateBody(BodyID(number));
    RVec3 at = mover->GetPosition();
    // Its own part of the move: how far it got in the time it had, less what carried it.
    Vec3 left = Vec3(at - from) / dt - carried;
    bool pressed = false;
    for (const CharacterContact &contact : mover->GetActiveContacts())
        if (contact.mHadCollision && contact.mMotionTypeB == EMotionType::Kinematic && contact.mDistance < -2.0f * mover->GetCharacterPadding())
            pressed = true;
    BodyID ground = mover->GetGroundBodyID();
    stood = mover->GetGroundState() == CharacterBase::EGroundState::OnGround;
    uint32_t on = stood && !ground.IsInvalid() ? ground.GetIndex() : UINT32_MAX;
    const float numbers[8] = {float(at.GetX()), float(at.GetY()), float(at.GetZ()), left.GetX(), left.GetY(), left.GetZ(),
                              stood ? 1.0f : 0.0f, pressed ? 1.0f : 0.0f};
    for (int i = 0; i < 8; ++i)
        out[i] = numbers[i];
    memcpy(&out[8], &on, sizeof on);
    out[9] = falls;
}

// Puts mover `number` at x, y, z at once.
void vj_mover_place(void *space, uint32_t number, const float *at) {
    static_cast<Space *>(space)->movers[number]->SetPosition(RVec3(at[0], at[1], at[2]));
}

// Gives mover `number` a capsule of `size` and the `stuff` (as for vj_mover_create) where
// it stands. 1 when it fits there; 0, and the old ones kept, when the new capsule would be
// inside something.
int vj_mover_reshape(void *space, uint32_t number, const float *size, const float *stuff) {
    Space *s = static_cast<Space *>(space);
    CharacterVirtual *mover = s->movers[number];
    mover->SetMaxSlopeAngle(stuff[0]);
    mover->SetMass(stuff[1]);
    mover->SetMaxStrength(stuff[2]);
    RefConst<Shape> shape = new CapsuleShape(size[1], size[0]);
    ObjectLayer own = bodies(s).GetObjectLayer(BodyID(number));
    DefaultBroadPhaseLayerFilter broad(s->everything, own);
    DefaultObjectLayerFilter layers(s->pairs, own);
    NotMovers others(s);
    if (!mover->SetShape(shape, 1.5f * s->system.GetPhysicsSettings().mPenetrationSlop, broad, layers, others, {}, s->scratch))
        return 0;
    mover->SetInnerBodyShape(shape);
    return 1;
}

// Removes mover `number` and its body.
void vj_mover_destroy(void *space, uint32_t number) { static_cast<Space *>(space)->movers[number] = nullptr; }

} // extern "C"
