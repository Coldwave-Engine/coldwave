//! Temporal anti-aliasing (`[render] taa`, a graph's `taa` effect): what keeps a light a
//! pixel wide, a railing or a window's edge from flickering as the camera moves.
//!
//! Each frame the meshes are drawn a part of a pixel aside of where they were the frame
//! before ([`jitter`]: eight places, Halton's 2 and 3, the same eight in every run), so
//! over eight frames every pixel has seen eight points of itself. `taa`
//! (`effects/taa.wgsl`) adds the frame to what it kept: it finds where each pixel's surface
//! was in the frame before by its motion, which the graph's `distance` pass writes beside how
//! far ahead it is (`shaders/motion.wgsl`; the sky, with no surface, by the two frames'
//! cameras alone: [`reprojection`]); reads the kept picture there; holds that to the
//! colours round the pixel now (so what moved or changed is not smeared), with a margin
//! only where the surface is the one kept there (its distance then among those kept round
//! it) and stands still, so a line thinner than a pixel stays, and no wider than the kept
//! colours round it are apart beyond this frame's: where the light changed (a lamp moved
//! on) the kept colours moved all together, which widens nothing, so no old light is held
//! there; and mixes it with the new
//! frame, at full strength a thirty-second of the new where it stands and up to 0.15 where
//! it moves. What it wrote is kept for the next frame by `taa_keep` with each pixel's
//! distance, into a target of the runner's own (`run/steady.rs`). A camera that jumps
//! ([`cut`]) starts again with nothing kept.
//!
//! The motion is the camera's and what a material's `vertex` moves by the clock: that pass
//! places each corner twice, at this frame's clock and at the kept frame's, and sees the
//! second through that frame's camera. A thing a script moves and a posed mesh's joints are
//! followed as if they stood still (that would need each one's placement and joints the
//! frame before), and held to the colours round them, which leaves no trail but steadies
//! them less; a see-through part draws no distance and is followed as what is behind it is.
//! What see-through things show moves by itself (mist, falling water), so where they cover
//! a pixel the new frame takes up to half of it: in a graph with `taa` their pipelines leave
//! in the target's alpha what no see-through thing covers (`Mode::marks`), which `taa` reads
//! and gives back whole. A graph without `taa` draws as it did.
//! None of it is the world's: the jitter is counted in frames drawn, never in steps, and a
//! game's run is the same bits with it or without.

use crate::graph::{Format, Graph, PassSpec, Size, TargetSpec, Work, FRAME};

/// How many places [`jitter`] goes round.
pub const PLACES: u32 = 8;

/// The effect's name, and that of the one that keeps what it wrote.
pub(crate) const TAA: &str = "taa";
pub(crate) const KEEP: &str = "taa_keep";

/// Whether `work` is the pass `taa`: a graph runs it once at most, and screen-space
/// reflections are traced in what it kept (`ssr.rs`).
pub(crate) fn steadies(work: &crate::graph::Work) -> bool {
    matches!(work, crate::graph::Work::Effect { name, .. } if name == TAA)
}

/// The names [`Graph::steadied`] gives its targets and passes.
const STEADY: &str = "taa_steady";
const SEEN: &str = "taa_seen";
const SCENE: &str = "taa_scene";
const SHOWN: &str = "taa_shown";
const DISTANCE: &str = "taa_distance";
const DEPTH: &str = "taa_depth";

/// Where frame `frame` is drawn, as a part of a pixel across and up, each from -0.5 to 0.5:
/// the Halton sequence of bases 2 and 3 from its first place, round [`PLACES`].
pub fn jitter(frame: u32) -> [f32; 2] {
    let halton = |mut i: u32, base: u32| {
        let (mut fraction, mut result) = (1.0f64, 0.0f64);
        while i > 0 {
            fraction /= f64::from(base);
            result += fraction * f64::from(i % base);
            i /= base;
        }
        result
    };
    let i = frame % PLACES + 1;
    [(halton(i, 2) - 0.5) as f32, (halton(i, 3) - 0.5) as f32]
}

/// `clip` (columns one after another) moved `by` in clip space's `x` and `y` before the
/// division by `w`: every point lands that far aside, near or far.
pub fn moved(clip: &mut [f32; 16], by: [f32; 2]) {
    for column in clip.as_chunks_mut::<4>().0 {
        column[0] += by[0] * column[3];
        column[1] += by[1] * column[3];
    }
}

/// The matrix `effects/taa.wgsl` finds where a pixel was with: from `(x w, y w, ahead, 1)`,
/// where `x`, `y` is the pixel in clip space through `now` (unmoved), `ahead` how far ahead
/// its surface is and `w` that with perspective and 1 without, to clip space through
/// `before`. Columns one after another. None when `now` sees nothing (a lens of no size).
pub fn reprojection(now: &[f32; 16], before: &[f32; 16], eye: [f32; 3]) -> Option<[f32; 16]> {
    let at = |m: &[f32; 16], row: usize, column: usize| f64::from(m[column * 4 + row]);
    let row = |m: &[f32; 16], r: usize| [at(m, r, 0), at(m, r, 1), at(m, r, 2), at(m, r, 3)];
    // How far ahead a point is, as a row: `w` with perspective; without, along the way the
    // eye looks (`ahead` in `shaders/occlusion.wgsl`), which depth, reversed, falls along.
    let w = row(now, 3);
    let ahead = if w[..3].iter().any(|value| *value != 0.0) {
        w
    } else {
        let towards = row(now, 2);
        let length = (towards[0] * towards[0] + towards[1] * towards[1] + towards[2] * towards[2]).sqrt();
        if length == 0.0 {
            return None;
        }
        let n = [-towards[0] / length, -towards[1] / length, -towards[2] / length];
        let along = n[0] * f64::from(eye[0]) + n[1] * f64::from(eye[1]) + n[2] * f64::from(eye[2]);
        [n[0], n[1], n[2], -along]
    };
    let into = [row(now, 0), row(now, 1), ahead, [0.0, 0.0, 0.0, 1.0]];
    let back = inverse(into)?;
    let mut out = [0.0f32; 16];
    for r in 0..4 {
        for c in 0..4 {
            let sum: f64 = (0..4).map(|k| at(before, r, k) * back[k][c]).sum();
            out[c * 4 + r] = sum as f32;
        }
    }
    Some(out)
}

/// Whether a [`reprojection`] is a cut, not a camera moving: the point a metre ahead in the
/// middle of the view was behind the eye the frame before, or more than a quarter of the
/// view from the middle. Nothing kept is then of use, and all of it is let go.
pub fn cut(reprojection: &[f32; 16]) -> bool {
    // The point is (0, 0, 1, 1) as `taa` gives it: the matrix's third and fourth columns.
    let at = |row: usize| reprojection[8 + row] + reprojection[12 + row];
    let w = at(3);
    w <= 0.0 || at(0).abs() > 0.5 * w || at(1).abs() > 0.5 * w
}

/// The inverse of `m` (rows), by Gauss and Jordan with the largest pivot; None when it has
/// none.
fn inverse(mut m: [[f64; 4]; 4]) -> Option<[[f64; 4]; 4]> {
    let mut out = [[0.0; 4]; 4];
    for (i, row) in out.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for column in 0..4 {
        let pivot = (column..4).max_by(|a, b| m[*a][column].abs().total_cmp(&m[*b][column].abs()))?;
        if m[pivot][column].abs() < 1e-12 {
            return None;
        }
        m.swap(column, pivot);
        out.swap(column, pivot);
        let scale = 1.0 / m[column][column];
        for k in 0..4 {
            m[column][k] *= scale;
            out[column][k] *= scale;
        }
        for r in (0..4).filter(|r| *r != column) {
            let factor = m[r][column];
            for k in 0..4 {
                m[r][k] -= factor * m[column][k];
                out[r][k] -= factor * out[column][k];
            }
        }
    }
    Some(out)
}

impl Graph {
    /// This graph with temporal anti-aliasing (`[render] taa`) at `strength` (0 to 1: how
    /// much of what was kept stays, at most nine tenths). What its first pass that draws
    /// meshes writes is read by the pass `taa` into a target `taa_steady`, which the passes after
    /// read and draw into in its place; `taa` runs before the first that reads the meshes'
    /// target or draws layers into it. Meshes drawn into `frame` are drawn into `taa_scene`
    /// instead, and `taa_shown` copies `taa_steady` to the frame. How far ahead each surface
    /// is comes from the graph's `distance` pass before the meshes when it has one (ambient
    /// occlusion's), or from `taa_distance`, which `taa_seen` draws before them, into
    /// their own depth when they have one and one sample (else `taa_depth`). A graph that draws no
    /// meshes is as it was.
    pub fn steadied(mut self, strength: f32) -> Self {
        let Some(mut first) = self.passes.iter().position(|pass| pass.work == Work::Meshes) else {
            return self;
        };
        let drawn = self.passes[first].into.clone();
        let declared = self.targets.iter().find(|target| target.name == drawn);
        let (format, size) = declared.map_or((Format::Rgba8, Size::Frame), |t| (t.format, t.size));
        let known = self.passes[..first].iter().find(|pass| pass.work == Work::Distance);
        let distance = match known {
            Some(pass) => pass.into.clone(),
            None => {
                self.targets.push(TargetSpec { name: DISTANCE.to_owned(), format: Format::Rgba8, size });
                // With one sample it draws into the meshes' own depth, which they then test
                // and do not clear: what it hides is not lit, as behind a depth prepass, so
                // drawing the meshes twice costs little more than once.
                let shared = self.passes[first].depth.clone().filter(|_| self.raster.samples == 1);
                let depth = shared.unwrap_or_else(|| {
                    self.targets.push(TargetSpec { name: DEPTH.to_owned(), format: Format::Depth, size });
                    DEPTH.to_owned()
                });
                let seen = PassSpec {
                    name: SEEN.to_owned(),
                    work: Work::Distance,
                    into: DISTANCE.to_owned(),
                    read: Vec::new(),
                    depth: Some(depth),
                };
                self.passes.insert(first, seen);
                first += 1;
                DISTANCE.to_owned()
            }
        };
        // The first pass after the meshes that reads their target or draws layers into it.
        let after = self.passes[first + 1..]
            .iter()
            .position(|pass| {
                pass.read.contains(&drawn) || (pass.into == drawn && matches!(pass.work, Work::Layers { .. }))
            })
            .map_or(self.passes.len(), |at| first + 1 + at);
        // `taa` writes a target of its own, which what follows reads and draws into in the
        // place of the meshes' target. Drawn into the frame, what is drawn before goes into
        // `taa_scene` and `taa_shown` copies `taa` to the frame.
        self.targets.push(TargetSpec { name: STEADY.to_owned(), format, size });
        let scene = if drawn == FRAME {
            self.targets.push(TargetSpec { name: SCENE.to_owned(), format, size });
            for pass in self.passes[..after].iter_mut().filter(|pass| pass.into == FRAME) {
                pass.into = SCENE.to_owned();
            }
            SCENE.to_owned()
        } else {
            for pass in &mut self.passes[after..] {
                for read in pass.read.iter_mut().filter(|read| **read == drawn) {
                    *read = STEADY.to_owned();
                }
                if pass.into == drawn {
                    pass.into = STEADY.to_owned();
                }
            }
            drawn.clone()
        };
        let effect = |name: &str, effect: &str, read: Vec<String>, into: &str| PassSpec {
            name: name.to_owned(),
            work: Work::Effect { name: effect.to_owned(), threshold: 0.0, strength },
            into: into.to_owned(),
            read,
            depth: None,
        };
        self.passes.insert(after, effect(TAA, TAA, vec![scene, distance], STEADY));
        if drawn == FRAME {
            self.passes.insert(after + 1, effect(SHOWN, "copy", vec![STEADY.to_owned()], FRAME));
        }
        self
    }
}

#[cfg(test)]
#[path = "steady_tests.rs"]
mod tests;
