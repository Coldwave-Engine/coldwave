//! The calls into `recast.cpp`, which is the only code that touches Recast and Detour.
//! Beside `ffi.rs` (Box2D's) and `jolt.rs` (Jolt's), this file is the crate's only
//! `unsafe`, built only with the `nav3d` feature: every function here is safe to call,
//! and takes and returns plain numbers, so nothing of either library is visible past it.
//!
//! Why each call is sound comes down to the same few facts, said once here and pointed
//! to from each block:
//!
//! - **The handle.** A [`Mesh`] holds the one pointer `vr_mesh_create` returned, never
//!   null, and gives it back once, to `vr_mesh_destroy`, in its `Drop`. The pointer is
//!   never copied out of it, so no call can name a mesh that is gone.
//! - **A tile's bytes.** Detour trusts the bytes of a tile: it follows the counts in them
//!   without checking. A [`Tile`] can only be made by [`bake`], from bytes `vr_bake`
//!   wrote whole, and its bytes cannot be changed, so [`Mesh::add`] hands Detour nothing
//!   else.
//! - **Arrays.** Every pointer comes from an array that lives for the length of the
//!   call, of the length the function's comment in `recast.cpp` gives, which each
//!   function here checks before it calls. The C++ side reads or writes no more than
//!   that and keeps no pointer (a tile's bytes are copied).
//! - **Threads.** A `Mesh` is not `Send` or `Sync` (it holds a raw pointer), and
//!   `vr_bake` keeps nothing between calls, so nothing here runs beside anything else
//!   on the same memory. `vr_fill` writes one byte every bake reads: it is for the
//!   `mesh` example alone, which calls it between bakes on its one thread.
#![allow(unsafe_code)]

use std::ffi::{c_int, c_void};

extern "C" {
    fn vr_fill(byte: c_int);
    fn vr_bake(
        sizes: *const f32,
        counts: *const c_int,
        corners: *const f32,
        areas: *const u8,
        triangles: c_int,
        stages: *mut u64,
        out: *mut u8,
        capacity: c_int,
    ) -> c_int;
    fn vr_mesh_create(across: f32, tiles: c_int, polygons: c_int, nodes: c_int) -> *mut c_void;
    fn vr_mesh_destroy(mesh: *mut c_void);
    fn vr_mesh_add(mesh: *mut c_void, data: *const u8, size: c_int) -> c_int;
    fn vr_mesh_sum(mesh: *mut c_void) -> u64;
    fn vr_mesh_path(
        mesh: *mut c_void,
        ends: *const f32,
        reach: *const f32,
        budget: c_int,
        points: *mut f32,
        capacity: c_int,
        told: *mut c_int,
    ) -> c_int;
}

/// Sets the byte every block of memory Recast and Detour ask for is filled with from now
/// on (0 until it is called). For the proof that no result depends on it.
pub(crate) fn fill(byte: u8) {
    // SAFETY: a plain number in; see Threads at the top of this file.
    unsafe { vr_fill(c_int::from(byte)) }
}

/// One baked tile of a mesh: the bytes Detour reads, as `vr_bake` wrote them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Tile(Vec<u8>);

impl Tile {
    /// The tile's bytes.
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// How many polygons it has: the seventh number of Detour's header.
    pub(crate) fn polygons(&self) -> u32 {
        self.0.get(24..28).map_or(0, |at| u32::from_ne_bytes([at[0], at[1], at[2], at[3]]))
    }
}

/// The sums of a bake's six stages: the solid cells, the open ones with their regions, the
/// outlines, the polygons, their detail, and the tile's bytes. 0 for a stage not reached.
pub(crate) type Stages = [u64; 6];

/// Bakes one tile from triangles: see `vr_bake` in `recast.cpp` for `sizes` and `counts`.
/// `corners` holds nine numbers a triangle and `areas` one byte a triangle. None when
/// the tile has nothing to walk on, or the bake failed.
pub(crate) fn bake(
    sizes: &[f32; 11],
    counts: &[i32; 10],
    corners: &[f32],
    areas: &[u8],
    stages: Option<&mut Stages>,
) -> Option<Tile> {
    let triangles = c_int::try_from(areas.len()).ok()?;
    if corners.len() != areas.len() * 9 {
        return None;
    }
    let stages = stages.map_or(std::ptr::null_mut(), |stages| stages.as_mut_ptr());
    let mut out = vec![0u8; 1 << 16];
    loop {
        let capacity = c_int::try_from(out.len()).ok()?;
        // SAFETY: `sizes` is 11 numbers and `counts` 10; `corners` is nine numbers for
        // each of the `triangles` bytes of `areas` (checked above); `stages` is null or
        // six numbers; `out` is `capacity` bytes. See Arrays at the top of this file.
        let size = unsafe {
            vr_bake(
                sizes.as_ptr(),
                counts.as_ptr(),
                corners.as_ptr(),
                areas.as_ptr(),
                triangles,
                stages,
                out.as_mut_ptr(),
                capacity,
            )
        };
        let size = usize::try_from(size).ok().filter(|size| *size > 0)?;
        if size <= out.len() {
            out.truncate(size);
            return Some(Tile(out));
        }
        // Nothing was written: bake again into as much room as it asked for.
        out.resize(size, 0);
    }
}

/// What a search found: see `vr_mesh_path`.
pub(crate) struct Found {
    /// How many polygons were looked at.
    pub(crate) looked: u32,
    /// Whether the path stops short of where it was asked to end.
    pub(crate) partial: bool,
}

/// Most corners a path is handed over with.
const MOST_CORNERS: usize = 256;

/// A navigation mesh: tiles joined to their neighbours, and the memory of its searches.
pub(crate) struct Mesh {
    raw: *mut c_void,
}

impl Mesh {
    /// An empty mesh for at most `tiles` tiles of at most `polygons` polygons each, a
    /// tile `across` world units across, whose searches remember `nodes` polygons at
    /// most. None when it cannot be made: `tiles` times `polygons`, each taken up to a
    /// power of two, is more than 4,194,304.
    pub(crate) fn new(across: f32, tiles: u32, polygons: u32, nodes: u32) -> Option<Self> {
        let whole = |count: u32| c_int::try_from(count.max(1)).ok();
        let (tiles, polygons, nodes) = (whole(tiles)?, whole(polygons)?, whole(nodes.min(65535))?);
        // SAFETY: plain numbers in; the pointer out is kept when it is not null and
        // given back once (see The handle at the top of this file).
        let raw = unsafe { vr_mesh_create(across, tiles, polygons, nodes) };
        (!raw.is_null()).then_some(Self { raw })
    }

    /// Adds a tile, joining it to the neighbours the mesh has. False when the mesh has
    /// no room for it or has a tile at its place.
    pub(crate) fn add(&mut self, tile: &Tile) -> bool {
        let Ok(size) = c_int::try_from(tile.0.len()) else { return false };
        // SAFETY: the handle is this mesh's; the bytes are a tile `vr_bake` wrote, `size`
        // of them, which the C++ side copies (see A tile's bytes at the top of this file).
        unsafe { vr_mesh_add(self.raw, tile.0.as_ptr(), size) == 1 }
    }

    /// The sum of every tile's bytes as the mesh holds them, joined to their neighbours.
    pub(crate) fn sum(&self) -> u64 {
        // SAFETY: the handle is this mesh's.
        unsafe { vr_mesh_sum(self.raw) }
    }

    /// Finds a path from `from` to `to`, looking at `budget` polygons at most, and puts
    /// its corners in `points` (emptied first; none when `from` is not on the mesh).
    /// Each end is taken to the mesh within `near` of it (half a box), and the goal,
    /// failing that, within `far` of `other`.
    pub(crate) fn path(
        &mut self,
        [from, to, other]: [[f32; 3]; 3],
        [near, far]: [[f32; 3]; 2],
        budget: u32,
        points: &mut Vec<[f32; 3]>,
    ) -> Found {
        let ends = [from[0], from[1], from[2], to[0], to[1], to[2], other[0], other[1], other[2]];
        let reach = [near[0], near[1], near[2], far[0], far[1], far[2]];
        let mut corners = [0.0f32; MOST_CORNERS * 3];
        let mut told: [c_int; 2] = [0, 1];
        let budget = c_int::try_from(budget).unwrap_or(c_int::MAX);
        // SAFETY: the handle is this mesh's; `ends` is nine numbers and `reach` six,
        // `corners` has room for MOST_CORNERS corners of three numbers, and `told` is two
        // numbers. See Arrays at the top of this file.
        let count = unsafe {
            vr_mesh_path(
                self.raw,
                ends.as_ptr(),
                reach.as_ptr(),
                budget,
                corners.as_mut_ptr(),
                MOST_CORNERS as c_int,
                told.as_mut_ptr(),
            )
        };
        points.clear();
        let count = usize::try_from(count).unwrap_or(0).min(MOST_CORNERS);
        points.extend(corners.as_chunks::<3>().0.iter().take(count));
        Found { looked: u32::try_from(told[0]).unwrap_or(0), partial: told[1] != 0 || count == 0 }
    }
}

impl Drop for Mesh {
    fn drop(&mut self) {
        // SAFETY: the pointer `vr_mesh_create` returned, given back once.
        unsafe { vr_mesh_destroy(self.raw) }
    }
}
