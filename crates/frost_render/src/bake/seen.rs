//! What each probe sees (`[render.baked] visibility`, `frost_gfx`'s `visibility.rs`): its
//! map of faces, traced once of the still meshes when the bake is made.

use frost_gfx::{texel_way, Faces, Grid, SEEN_SIDE};

use super::bvh::dot;
use super::trace::Tracer;

/// Rays through a texel of a map, along each of its sides: nine a way.
const ACROSS: usize = 3;

/// The nearest a face is kept to its probe, in metres: a half float holds what it is over.
const NEAREST: f32 = 0.001;

/// Each grid's probes' maps, `places` every probe's grid and place in the world, on
/// `threads` threads.
pub(super) fn trace(tracer: &Tracer<'_>, grids: &mut [Grid], places: &[(usize, [f32; 3])], threads: usize) {
    for (g, grid) in grids.iter_mut().enumerate() {
        let mine: Vec<[f32; 3]> = places.iter().filter(|(of, _)| *of == g).map(|(_, at)| *at).collect();
        grid.faces = each_on(&mine, threads, |at| tracer.faces(*at));
    }
}

/// A closed probe, inside a wall, sees nothing: every way a face as near as one is kept,
/// which no ray goes on past, so it counts next to nothing for every point, whatever light
/// it was filled with. `open` is every grid's probes', in turn.
pub(super) fn blind(grids: &mut [Grid], open: &[bool]) {
    let shut: Faces = std::array::from_fn(|i| {
        let [x, y, z] = texel_way(SEEN_SIDE, i % SEEN_SIDE, i / SEEN_SIDE).map(|v| v / NEAREST);
        [x, y, z, 0.0]
    });
    let mut rest = open;
    for grid in grids {
        let (mine, after) = rest.split_at(grid.counts.iter().product::<u32>() as usize);
        rest = after;
        for (map, _) in grid.faces.iter_mut().zip(mine).filter(|(_, open)| !**open) {
            *map = shut;
        }
    }
}

impl Tracer<'_> {
    /// What a probe at `at` sees (`frost_gfx`'s `visibility.rs`): for each texel of its map,
    /// the face most of nine rays spread over it meet (the first of those as many meet), and
    /// the share of the nine that go on past it by more than a hundredth of the way there. A
    /// ray that something nearer stops, as the ceiling does past the top of a wall, does not
    /// go on past.
    fn faces(&self, at: [f32; 3]) -> Faces {
        std::array::from_fn(|i| {
            let (x, y) = (i % SEEN_SIDE * ACROSS, i / SEEN_SIDE * ACROSS);
            let rays: [_; ACROSS * ACROSS] = std::array::from_fn(|k| {
                let dir = texel_way(SEEN_SIDE * ACROSS, x + k % ACROSS, y + k / ACROSS);
                (dir, self.face(at, dir))
            });
            let mut most = (0, [0.0; 3]);
            for (_, face) in &rays {
                let alike = rays.iter().filter(|(_, other)| one(*face, *other)).count();
                if alike > most.0 {
                    most = (alike, *face);
                }
            }
            let [x, y, z] = most.1;
            let on = rays.iter().filter(|(dir, face)| dot(*face, *dir) < dot(most.1, *dir) * 0.99).count();
            [x, y, z, on as f32 / rays.len() as f32]
        })
    }

    /// The plane of the face a ray from `at` along `dir` meets first, as a map keeps it: its
    /// normal over how far off it is; 0 where the ray meets nothing.
    fn face(&self, at: [f32; 3], dir: [f32; 3]) -> [f32; 3] {
        self.cast(at, dir, f32::MAX, super::trace::MIDST).map_or([0.0; 3], |hit| {
            let off = dot(hit.normal, dir) * hit.t;
            hit.normal.map(|v| v / off.abs().max(NEAREST).copysign(off))
        })
    }
}

/// Whether two rays met one face: their planes the same to a thousandth.
fn one(a: [f32; 3], b: [f32; 3]) -> bool {
    let apart = [0, 1, 2].map(|k| a[k] - b[k]);
    dot(apart, apart) <= dot(a, a) * 1e-6
}

/// `f` of each of `items` on `threads` threads, in order.
fn each_on<T: Sync, U: Send>(items: &[T], threads: usize, f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    let per = items.len().div_ceil(threads.max(1)).max(1);
    std::thread::scope(|scope| {
        let parts: Vec<_> =
            items.chunks(per).map(|part| scope.spawn(|| part.iter().map(&f).collect::<Vec<U>>())).collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap_or_else(|why| std::panic::resume_unwind(why)))
            .collect()
    })
}
