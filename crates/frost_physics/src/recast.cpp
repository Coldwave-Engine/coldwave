// The one file that includes Recast's and Detour's headers. `recast.rs` calls these
// functions and nothing else of the libraries, and every function here takes numbers,
// arrays of numbers and one handle Rust never looks into, so no structure of either
// library is declared in Rust.
//
// The same bits on every machine. What could part two machines, and what is done:
//
// - A compiler fusing `a * b + c` into one instruction: build.rs builds this file and
//   the libraries with `-ffp-contract=off`, and never with fast maths.
// - The C library's `qsort`, which keeps no order between two things that compare
//   equal and is written differently in each C library: recast_names.h gives the
//   libraries the name `vr_sort` for it, which is the sort below, one that keeps their order.
// - The C library's sine, cosine, arc cosine and arc tangent, which differ in the last
//   bit between C libraries: recast_names.h gives the libraries the names below for them,
//   which stop the program. Nothing we call reaches one (Recast's only use is in
//   rcMarkWalkableTriangles and rcClearUnwalkableTriangles; which triangles can be
//   walked on is worked out in Rust and handed in). `sqrtf`, `floorf`, `ceilf`,
//   `fabsf` and `roundf` are left: each has one right answer, which every machine gives.
// - Memory read before it is written: every block the libraries ask for is filled
//   with one byte first (zero, unless `vr_fill` says otherwise), so even such a read
//   would be the same everywhere. The `mesh` example bakes with two fills and requires
//   one result, which shows that no result depends on it.
// - Threads, time, random numbers, the order of addresses: none is used.

#include <stdlib.h>
#include <string.h>

#include <new>

#include "DetourCommon.h"
#include "DetourNavMesh.h"
#include "DetourNavMeshBuilder.h"
#include "DetourNavMeshQuery.h"
#include "DetourStatus.h"
#include "Recast.h"
#include "RecastAlloc.h"
#include "DetourAlloc.h"

// Stops the program: Microsoft's compiler has no `__builtin_trap`.
#if defined(_MSC_VER) && !defined(__clang__)
#define VR_STOP() abort()
#else
#define VR_STOP() __builtin_trap()
#endif

extern "C" {

// In place of `qsort` for Recast and Detour: an insertion sort, which leaves two things
// that compare equal in the order they came. What they sort is short (the holes of an
// outline, the polygons of one tile).
void vr_sort(void* base, size_t count, size_t width, int (*compare)(const void*, const void*)) {
    unsigned char* items = (unsigned char*)base;
    unsigned char held[64];
    if (width == 0 || width > sizeof(held)) {
        VR_STOP();
    }
    for (size_t at = 1; at < count; at++) {
        memcpy(held, items + at * width, width);
        size_t to = at;
        while (to > 0 && compare(items + (to - 1) * width, held) > 0) {
            memcpy(items + to * width, items + (to - 1) * width, width);
            to--;
        }
        memcpy(items + to * width, held, width);
    }
}

// In place of the C library's, which differ between machines: nothing may call them.
float vr_no_cosf(float) { VR_STOP(); }
float vr_no_sinf(float) { VR_STOP(); }
float vr_no_acosf(float) { VR_STOP(); }
float vr_no_atan2f(float, float) { VR_STOP(); }

}  // extern "C"

namespace {

// What every block the libraries ask for is filled with. Written by `vr_fill` only,
// which the `mesh` example alone calls, before anything else and on one thread.
unsigned char fill_byte = 0;

void* filled(size_t size) {
    void* block = malloc(size);
    if (block) {
        memset(block, fill_byte, size);
    }
    return block;
}

void* recast_alloc(size_t size, rcAllocHint) { return filled(size); }
void* detour_alloc(size_t size, dtAllocHint) { return filled(size); }
void release(void* block) { free(block); }

// Before `main`: the libraries keep one pair of functions each for the whole program.
const bool hooked = (rcAllocSetCustom(recast_alloc, release), dtAllocSetCustom(detour_alloc, release), true);

// FNV-1a over bytes, for the sums of a bake's stages.
struct Sum {
    unsigned long long hash = 0xcbf29ce484222325ull;
    void bytes(const void* data, size_t size) {
        const unsigned char* at = (const unsigned char*)data;
        for (size_t i = 0; i < size; i++) {
            hash = (hash ^ at[i]) * 0x100000001b3ull;
        }
    }
    void number(unsigned int value) {
        unsigned char parts[4] = {(unsigned char)value, (unsigned char)(value >> 8),
                                  (unsigned char)(value >> 16), (unsigned char)(value >> 24)};
        bytes(parts, 4);
    }
};

// Most polygons a path goes through.
const int MOST_POLYGONS = 1024;

// Most points a path has before the ones that say nothing are left out.
const int MOST_POINTS = 2048;

struct Mesh {
    dtNavMesh* mesh = nullptr;
    dtNavMeshQuery* query = nullptr;
    dtPolyRef through[MOST_POLYGONS];
    float turns[MOST_POINTS * 3];
    float points[MOST_POINTS * 3];
    bool turn[MOST_POINTS];
};

// Frees what a bake made, however it ends.
struct Baking {
    rcHeightfield* solid = nullptr;
    rcCompactHeightfield* open = nullptr;
    rcContourSet* outlines = nullptr;
    rcPolyMesh* polygons = nullptr;
    rcPolyMeshDetail* detail = nullptr;
    ~Baking() {
        rcFreeHeightField(solid);
        rcFreeCompactHeightfield(open);
        rcFreeContourSet(outlines);
        rcFreePolyMesh(polygons);
        rcFreePolyMeshDetail(detail);
    }
};

}  // namespace

extern "C" {

// Sets the byte every block of memory the libraries ask for is filled with from now on.
// For the proof that no result depends on it; a game never calls it.
void vr_fill(int byte) {
    (void)hooked;
    fill_byte = (unsigned char)byte;
}

// Bakes one tile of a navigation mesh from triangles.
//
// `sizes` is 11 numbers: a cell's width and its height; the agent's height, radius and
// climb as the mesh's header keeps them; the most an outline may leave its cells; how
// far apart the heights of a polygon's inside are sampled and how far they may be off;
// and the lowest corner of the tile's own box (x, y, z), without its border.
// `counts` is 10 numbers: the tile's place (x, z); how many cells it is across and how
// many more on each side are baked with it (its border); the agent's height, climb and
// radius in cells; the longest edge of an outline in cells; the fewest cells of a
// region that is kept, and of one that is not merged into a neighbour.
// `corners` is `triangles * 9` numbers, three corners a triangle, and `areas` one byte a
// triangle: 63 for one that can be walked on, 0 for one that only stands in the way.
// `stages`, when not null, is given 6 sums: of the solid cells, the open ones with their
// regions, the outlines, the polygons, their detail, and the tile's bytes.
//
// Answers how many bytes the tile is, and writes them to `out` when `capacity` is at
// least that many (when it is less, nothing is written: call again with more). 0: the
// tile has nothing to walk on. -1: the bake failed (out of memory).
int vr_bake(const float* sizes, const int* counts, const float* corners, const unsigned char* areas,
            int triangles, unsigned long long* stages, unsigned char* out, int capacity) {
    (void)hooked;
    rcContext quiet(false);
    const float cell = sizes[0], high = sizes[1];
    const int side = counts[2], border = counts[3];
    const int tall = counts[4], climb = counts[5], radius = counts[6];
    const int across = side + 2 * border;
    // The box that is baked: the tile's own, and its border on four sides. Its top is
    // found from the triangles below.
    float low[3] = {sizes[8] - (float)border * cell, sizes[9], sizes[10] - (float)border * cell};
    float top[3] = {low[0] + (float)across * cell, sizes[9], low[2] + (float)across * cell};
    for (int at = 0; at < triangles * 3; at++) {
        top[1] = rcMax(top[1], corners[at * 3 + 1]);
    }
    top[1] += high;
    if (stages) {
        for (int at = 0; at < 6; at++) {
            stages[at] = 0;
        }
    }
    Baking made;
    made.solid = rcAllocHeightfield();
    if (!made.solid || !rcCreateHeightfield(&quiet, *made.solid, across, across, low, top, cell, high)) {
        return -1;
    }
    if (!rcRasterizeTriangles(&quiet, corners, areas, triangles, *made.solid, climb)) {
        return -1;
    }
    rcFilterLowHangingWalkableObstacles(&quiet, climb, *made.solid);
    rcFilterLedgeSpans(&quiet, tall, climb, *made.solid);
    rcFilterWalkableLowHeightSpans(&quiet, tall, *made.solid);
    if (stages) {
        Sum sum;
        for (int at = 0; at < across * across; at++) {
            for (const rcSpan* span = made.solid->spans[at]; span; span = span->next) {
                sum.number((unsigned int)at);
                sum.number(span->smin);
                sum.number(span->smax);
                sum.number(span->area);
            }
        }
        stages[0] = sum.hash;
    }
    made.open = rcAllocCompactHeightfield();
    if (!made.open || !rcBuildCompactHeightfield(&quiet, tall, climb, *made.solid, *made.open)) {
        return -1;
    }
    if (!rcErodeWalkableArea(&quiet, radius, *made.open) || !rcBuildDistanceField(&quiet, *made.open) ||
        !rcBuildRegions(&quiet, *made.open, border, counts[8], counts[9])) {
        return -1;
    }
    if (stages) {
        Sum sum;
        const rcCompactHeightfield& open = *made.open;
        for (int at = 0; at < across * across; at++) {
            sum.number(open.cells[at].index);
            sum.number(open.cells[at].count);
        }
        for (int at = 0; at < open.spanCount; at++) {
            sum.number(open.spans[at].y);
            sum.number(open.spans[at].reg);
            sum.number(open.spans[at].con);
            sum.number(open.spans[at].h);
            sum.number(open.areas[at]);
            sum.number(open.dist[at]);
        }
        stages[1] = sum.hash;
    }
    made.outlines = rcAllocContourSet();
    if (!made.outlines || !rcBuildContours(&quiet, *made.open, sizes[5], counts[7], *made.outlines)) {
        return -1;
    }
    if (stages) {
        Sum sum;
        for (int at = 0; at < made.outlines->nconts; at++) {
            const rcContour& outline = made.outlines->conts[at];
            sum.number(outline.reg);
            sum.number(outline.area);
            sum.bytes(outline.verts, sizeof(int) * 4 * (size_t)outline.nverts);
            sum.bytes(outline.rverts, sizeof(int) * 4 * (size_t)outline.nrverts);
        }
        stages[2] = sum.hash;
    }
    made.polygons = rcAllocPolyMesh();
    if (!made.polygons || !rcBuildPolyMesh(&quiet, *made.outlines, DT_VERTS_PER_POLYGON, *made.polygons)) {
        return -1;
    }
    rcPolyMesh& polygons = *made.polygons;
    if (stages) {
        Sum sum;
        sum.bytes(polygons.verts, sizeof(unsigned short) * 3 * (size_t)polygons.nverts);
        sum.bytes(polygons.polys, sizeof(unsigned short) * 2 * (size_t)polygons.nvp * (size_t)polygons.npolys);
        sum.bytes(polygons.regs, sizeof(unsigned short) * (size_t)polygons.npolys);
        sum.bytes(polygons.areas, (size_t)polygons.npolys);
        sum.bytes(polygons.bmin, sizeof(float) * 3);
        sum.bytes(polygons.bmax, sizeof(float) * 3);
        stages[3] = sum.hash;
    }
    if (polygons.npolys == 0) {
        return 0;
    }
    made.detail = rcAllocPolyMeshDetail();
    if (!made.detail ||
        !rcBuildPolyMeshDetail(&quiet, polygons, *made.open, sizes[6], sizes[7], *made.detail)) {
        return -1;
    }
    rcPolyMeshDetail& detail = *made.detail;
    if (stages) {
        Sum sum;
        sum.bytes(detail.meshes, sizeof(unsigned int) * 4 * (size_t)detail.nmeshes);
        sum.bytes(detail.verts, sizeof(float) * 3 * (size_t)detail.nverts);
        sum.bytes(detail.tris, 4 * (size_t)detail.ntris);
        stages[4] = sum.hash;
    }
    // Every polygon can be walked on: what cannot was left out of the regions.
    for (int at = 0; at < polygons.npolys; at++) {
        polygons.flags[at] = 1;
    }
    dtNavMeshCreateParams params;
    memset(&params, 0, sizeof(params));
    params.verts = polygons.verts;
    params.vertCount = polygons.nverts;
    params.polys = polygons.polys;
    params.polyAreas = polygons.areas;
    params.polyFlags = polygons.flags;
    params.polyCount = polygons.npolys;
    params.nvp = polygons.nvp;
    params.detailMeshes = detail.meshes;
    params.detailVerts = detail.verts;
    params.detailVertsCount = detail.nverts;
    params.detailTris = detail.tris;
    params.detailTriCount = detail.ntris;
    params.walkableHeight = sizes[2];
    params.walkableRadius = sizes[3];
    params.walkableClimb = sizes[4];
    params.tileX = counts[0];
    params.tileY = counts[1];
    rcVcopy(params.bmin, polygons.bmin);
    rcVcopy(params.bmax, polygons.bmax);
    params.cs = cell;
    params.ch = high;
    params.buildBvTree = true;
    unsigned char* data = nullptr;
    int size = 0;
    if (!dtCreateNavMeshData(&params, &data, &size)) {
        return -1;
    }
    if (stages) {
        Sum sum;
        sum.bytes(data, (size_t)size);
        stages[5] = sum.hash;
    }
    if (size <= capacity) {
        memcpy(out, data, (size_t)size);
    }
    dtFree(data);
    return size;
}

// An empty mesh for at most `tiles` tiles of at most `polygons` polygons each, a tile
// `across` world units across, whose searches remember at most `nodes` polygons (1 to
// 65535). Null when it cannot be made: `tiles` times `polygons`, each taken up to a
// power of two, is more than 4,194,304, or memory ran out.
void* vr_mesh_create(float across, int tiles, int polygons, int nodes) {
    (void)hooked;
    Mesh* made = new (std::nothrow) Mesh();
    if (!made) {
        return nullptr;
    }
    dtNavMeshParams params;
    memset(&params, 0, sizeof(params));
    params.tileWidth = across;
    params.tileHeight = across;
    params.maxTiles = tiles;
    params.maxPolys = polygons;
    made->mesh = dtAllocNavMesh();
    made->query = dtAllocNavMeshQuery();
    if (!made->mesh || !made->query || dtStatusFailed(made->mesh->init(&params)) ||
        dtStatusFailed(made->query->init(made->mesh, nodes))) {
        dtFreeNavMeshQuery(made->query);
        dtFreeNavMesh(made->mesh);
        delete made;
        return nullptr;
    }
    return made;
}

void vr_mesh_destroy(void* mesh) {
    Mesh* made = (Mesh*)mesh;
    dtFreeNavMeshQuery(made->query);
    dtFreeNavMesh(made->mesh);
    delete made;
}

// Adds a tile: `size` bytes that `vr_bake` wrote, and nothing else (Detour trusts
// them). They are copied. 1 when it was added.
int vr_mesh_add(void* mesh, const unsigned char* data, int size) {
    Mesh* made = (Mesh*)mesh;
    unsigned char* kept = (unsigned char*)dtAlloc((size_t)size, DT_ALLOC_PERM);
    if (!kept) {
        return 0;
    }
    memcpy(kept, data, (size_t)size);
    if (dtStatusFailed(made->mesh->addTile(kept, size, DT_TILE_FREE_DATA, 0, nullptr))) {
        dtFree(kept);
        return 0;
    }
    return 1;
}

// The sum of every tile's bytes as the mesh holds them now, joined to their neighbours,
// in the order of the mesh's own table.
unsigned long long vr_mesh_sum(void* mesh) {
    const dtNavMesh* made = ((Mesh*)mesh)->mesh;
    Sum sum;
    for (int at = 0; at < made->getMaxTiles(); at++) {
        const dtMeshTile* tile = made->getTile(at);
        if (tile && tile->header) {
            sum.number((unsigned int)at);
            sum.bytes(tile->data, (size_t)tile->dataSize);
        }
    }
    return sum.hash;
}

// Finds a path from `ends[0..3]` to `ends[3..6]`, looking at `budget` polygons at most.
//
// Each end is taken to the nearest place on the mesh within `reach[0..3]` of it (half a
// box: x, y, z). An end with none: the start has no path (0 is answered); the goal is
// looked for again within `reach[3..6]` of `ends[6..9]`, and the path is then one that
// stops short.
// `points` is given at most `capacity` points of three numbers, the first where the
// path starts: where it turns, and where it crosses onto a polygon at another height.
// `told` is given two numbers: how many polygons were looked at, and 1 when the path
// stops short of the goal (it was not reached within the budget, cannot be reached, was
// not on the mesh, or the path has more points than fit).
// Answers how many points were written.
int vr_mesh_path(void* mesh, const float* ends, const float* reach, int budget, float* points,
                 int capacity, int* told) {
    Mesh* made = (Mesh*)mesh;
    dtNavMeshQuery* query = made->query;
    dtQueryFilter every;
    told[0] = 0;
    told[1] = 1;
    dtPolyRef from = 0, to = 0;
    float start[3], goal[3];
    if (dtStatusFailed(query->findNearestPoly(ends, reach, &every, &from, start)) || !from) {
        return 0;
    }
    bool short_of = false;
    if (dtStatusFailed(query->findNearestPoly(ends + 3, reach, &every, &to, goal)) || !to) {
        short_of = true;
        if (dtStatusFailed(query->findNearestPoly(ends + 6, reach + 3, &every, &to, goal)) || !to) {
            return 0;
        }
    }
    if (dtStatusFailed(query->initSlicedFindPath(from, to, start, goal, &every, 0))) {
        return 0;
    }
    int looked = 0;
    query->updateSlicedFindPath(budget, &looked);
    told[0] = looked;
    int polygons = 0;
    dtStatus found = query->finalizeSlicedFindPath(made->through, &polygons, MOST_POLYGONS);
    if (dtStatusFailed(found) || polygons == 0) {
        return 0;
    }
    if (dtStatusDetail(found, DT_BUFFER_TOO_SMALL) || made->through[polygons - 1] != to) {
        short_of = true;
        // As near the goal as the last polygon reached comes.
        float nearest[3];
        if (dtStatusFailed(query->closestPointOnPoly(made->through[polygons - 1], goal, nearest, nullptr))) {
            return 0;
        }
        dtVcopy(goal, nearest);
    }
    // Pulled straight twice: once for the corners alone, where the path turns, and once
    // with a point wherever it crosses from one polygon into the next, so that it follows
    // the ground up a slope. Of the crossings, one level with the points before and after
    // it says nothing (the three are on one line) and is left out.
    int turns = 0, every_point = 0;
    dtStatus pulled = query->findStraightPath(start, goal, made->through, polygons, made->turns, nullptr,
                                              nullptr, &turns, MOST_POINTS, 0);
    dtStatus crossed = query->findStraightPath(start, goal, made->through, polygons, made->points, nullptr,
                                               nullptr, &every_point, MOST_POINTS, DT_STRAIGHTPATH_ALL_CROSSINGS);
    if (dtStatusFailed(pulled) || dtStatusFailed(crossed)) {
        return 0;
    }
    if (dtStatusDetail(pulled, DT_BUFFER_TOO_SMALL) || dtStatusDetail(crossed, DT_BUFFER_TOO_SMALL)) {
        short_of = true;
    }
    // Which of the points are corners: they come in the corners' order, bit for bit.
    int corner = 0;
    for (int at = 0; at < every_point; at++) {
        made->turn[at] = corner < turns && memcmp(made->points + at * 3, made->turns + corner * 3, 12) == 0;
        corner += made->turn[at] ? 1 : 0;
    }
    const bool told_apart = corner == turns;
    int written = 0;
    float before = 0.0f;
    for (int at = 0; at < every_point; at++) {
        const float* point = made->points + at * 3;
        const bool level = at > 0 && at + 1 < every_point && point[1] == before && point[1] == point[4];
        if (told_apart && level && !made->turn[at]) {
            continue;
        }
        if (written == capacity) {
            short_of = true;
            break;
        }
        dtVcopy(points + written * 3, point);
        before = point[1];
        written++;
    }
    told[1] = short_of ? 1 : 0;
    return written;
}

}  // extern "C"
