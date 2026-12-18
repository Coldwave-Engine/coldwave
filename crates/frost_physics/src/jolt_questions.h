// What scripts ask of a space between steps: what a ray goes into, what a shape moved
// along a line meets, and what a shape where it stands touches. A shape's question passes
// over the body numbered `skip` (UINT32_MAX: none), the thing it leaves out. Part of jolt.cpp (the only
// file that includes it, inside its `extern "C"`, after `Space` and `asked_shape`), kept apart to keep
// each file short. In whatever order Jolt finds things: the Rust side chooses.
#pragma once

// The ray from `from` along `along` (its whole length: a fraction of 1 is its end): every
// solid body it goes into whose layer bits share one with `mask`, each as its number into
// numbers and fraction, then the surface's direction there x, y, z, into met (4 numbers a
// body), at most `capacity` of them; returns how many there are. A sensor is not seen; a
// shape the ray starts inside is met at fraction 0, as in 2D.
int vj_space_ray(void *space, const float *from, const float *along, uint32_t mask, uint32_t *numbers, float *met,
                 int capacity) {
    Asked layers;
    layers.mask = mask;
    Solid solid;
    PhysicsSystem &system = static_cast<Space *>(space)->system;
    RRayCast ray{RVec3(from[0], from[1], from[2]), Vec3(along[0], along[1], along[2])};
    RayCastSettings settings;
    AllHitCollisionCollector<CastRayCollector> hits;
    system.GetNarrowPhaseQueryNoLock().CastRay(ray, settings, hits, {}, layers, solid);
    int count = (int)hits.mHits.size();
    for (int i = 0; i < count && i < capacity; ++i) {
        const RayCastResult &hit = hits.mHits[i];
        numbers[i] = hit.mBodyID.GetIndex();
        met[i * 4] = hit.mFraction;
        BodyLockRead lock(system.GetBodyLockInterfaceNoLock(), hit.mBodyID);
        Vec3 normal = lock.Succeeded() ? lock.GetBody().GetWorldSpaceSurfaceNormal(hit.mSubShapeID2, ray.GetPointOnRay(hit.mFraction))
                                       : -ray.mDirection.Normalized();
        met[i * 4 + 1] = normal.GetX();
        met[i * 4 + 2] = normal.GetY();
        met[i * 4 + 3] = normal.GetZ();
    }
    return count;
}

// The unturned shape `shape` of `size` (see asked_shape) centred on `centre`, moved by
// `along`: every solid body on a layer of `mask` it meets, each as its number into numbers
// and into met (7 a body) the fraction of the move made first (0 for one it starts in),
// where they touch x, y, z and the surface's direction there x, y, z, at most `capacity`;
// returns how many, or -1 for a shape there is not.
int vj_space_cast(void *space, int shape, const float *size, const float *centre, const float *along, uint32_t mask,
                  uint32_t skip, uint32_t *numbers, float *met, int capacity) {
    PhysicsSystem &system = static_cast<Space *>(space)->system;
    Asked layers;
    layers.mask = mask;
    Solid solid;
    solid.skip = skip;
    RefConst<Shape> moved = asked_shape(shape, size);
    if (moved == nullptr)
        return -1;
    RShapeCast cast(moved, Vec3::sOne(), RMat44::sTranslation(RVec3(centre[0], centre[1], centre[2])),
                    Vec3(along[0], along[1], along[2]));
    ShapeCastSettings settings;
    settings.mReturnDeepestPoint = true;
    AllHitCollisionCollector<CastShapeCollector> hits;
    system.GetNarrowPhaseQueryNoLock().CastShape(cast, settings, RVec3::sZero(), hits, {}, layers, solid);
    int count = (int)hits.mHits.size();
    for (int i = 0; i < count && i < capacity; ++i) {
        const ShapeCastResult &hit = hits.mHits[i];
        numbers[i] = hit.mBodyID2.GetIndex();
        Vec3 normal = hit.mPenetrationAxis.IsNearZero() ? -cast.mDirection.NormalizedOr(Vec3::sAxisY()) : -hit.mPenetrationAxis.Normalized();
        const float row[7] = {hit.mFraction, hit.mContactPointOn2.GetX(), hit.mContactPointOn2.GetY(), hit.mContactPointOn2.GetZ(),
                              normal.GetX(), normal.GetY(), normal.GetZ()};
        for (int k = 0; k < 7; ++k)
            met[i * 7 + k] = row[k];
    }
    return count;
}

// The numbers of the solid bodies on a layer of `mask` that touch the unturned shape
// `shape` of `size` (see asked_shape) centred on `centre`, at most `capacity`, each as
// often as Jolt finds it; returns how many, or -1 for a shape there is not.
int vj_space_overlap(void *space, int shape, const float *size, const float *centre, uint32_t mask, uint32_t skip,
                     uint32_t *numbers, int capacity) {
    PhysicsSystem &system = static_cast<Space *>(space)->system;
    Asked layers;
    layers.mask = mask;
    Solid solid;
    solid.skip = skip;
    RefConst<Shape> placed = asked_shape(shape, size);
    if (placed == nullptr)
        return -1;
    CollideShapeSettings settings;
    AllHitCollisionCollector<CollideShapeCollector> hits;
    system.GetNarrowPhaseQueryNoLock().CollideShape(placed, Vec3::sOne(), RMat44::sTranslation(RVec3(centre[0], centre[1], centre[2])),
                                                     settings, RVec3::sZero(), hits, {}, layers, solid);
    int count = (int)hits.mHits.size();
    for (int i = 0; i < count && i < capacity; ++i)
        numbers[i] = hits.mHits[i].mBodyID2.GetIndex();
    return count;
}
