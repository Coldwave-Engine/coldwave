//! What each probe sees (`[render.baked] visibility`, `frost_gfx`'s `visibility.rs`): its
//! map of distances, traced once of the still meshes when the bake is made.

use frost_gfx::{Grid, Moments, SEEN, SEEN_FAR, SEEN_SIDE};

use super::trace::Tracer;

/// Each grid's probes' maps, `places` every probe's grid and place in the world, on
/// `threads` threads.
pub(super) fn trace(tracer: &Tracer<'_>, grids: &mut [Grid], places: &[(usize, [f32; 3])], threads: usize) {
    for (g, grid) in grids.iter_mut().enumerate() {
        let far = grid.spacing * SEEN_FAR;
        let mine: Vec<[f32; 3]> = places.iter().filter(|(of, _)| *of == g).map(|(_, at)| *at).collect();
        grid.moments = each_on(&mine, threads, |at| tracer.moments(*at, far));
    }
}

/// A closed probe, inside a wall, sees nothing: its map all 0, so a point past it counts it
/// next to nothing, whatever light it was filled with. `open` is every grid's probes', in turn.
pub(super) fn blind(grids: &mut [Grid], open: &[bool]) {
    let mut rest = open;
    for grid in grids {
        let (mine, after) = rest.split_at(grid.counts.iter().product::<u32>() as usize);
        rest = after;
        for (map, open) in grid.moments.iter_mut().zip(mine) {
            if !open {
                *map = [[0.0; 2]; SEEN];
            }
        }
    }
}

impl Tracer<'_> {
    /// What a probe at `at` sees (`frost_gfx`'s `visibility.rs`): for each texel of its
    /// map, the mean distance to what its rays meet round that way and the mean of its
    /// square, each ray weighed by its cosine to the texel's way to the fiftieth power,
    /// distances held to `far`.
    pub(super) fn moments(&self, at: [f32; 3], far: f32) -> Moments {
        let ways: Vec<[f64; 3]> = (0..SEEN)
            .map(|i| frost_gfx::texel_way(SEEN_SIDE, i % SEEN_SIDE, i / SEEN_SIDE).map(f64::from))
            .collect();
        let mut sums = [[0.0f64; 3]; SEEN];
        for d in &self.directions {
            let dir = d.map(|v| v as f32);
            let t = f64::from(self.cast(at, dir, far, false).map_or(far, |hit| hit.t.min(far)));
            for (sum, way) in sums.iter_mut().zip(&ways) {
                let cosine = way[0] * d[0] + way[1] * d[1] + way[2] * d[2];
                if cosine > 0.0 {
                    let w = cosine.powi(50);
                    *sum = [sum[0] + w * t, sum[1] + w * t * t, sum[2] + w];
                }
            }
        }
        let far = f64::from(far);
        sums.map(|[t, square, w]| {
            if w > 0.0 {
                [(t / w) as f32, (square / w) as f32]
            } else {
                [far as f32, (far * far) as f32]
            }
        })
    }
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
