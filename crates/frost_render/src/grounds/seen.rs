//! Which of a ground's squares a picture draws, and each at which level: from its widest
//! squares down, one out of the view (and of every shadow's) is left out with all under it,
//! one whose surface is within half a pixel of the finest's is drawn as it is, and any other
//! gives way to the four under it, down to the tiles and their three levels.

use frost_gfx::{MeshDraw, Tile, View3};

use super::{Tiled, STEPS, TILE};

/// How a picture sees a ground: its view and its shadows' as numbers, the ground's matrix,
/// and how many pixels a metre a metre from the eye moves.
struct Seeing {
    clip: [f64; 16],
    shadows: Vec<[f64; 16]>,
    rows: [[f64; 4]; 3],
    eye: [f64; 3],
    perspective: bool,
    /// How much the ground's matrix stretches it, the pixels a metre spans a metre ahead
    /// (with perspective) or anywhere (with none), and how much more off the picture's middle.
    scale: [f64; 3],
    /// The picture's pixels from top to bottom; 0: every tile in full.
    tall: f64,
}

impl Seeing {
    /// Whether the box is in the view, and in a shadow's.
    fn of(&self, around: &[f64; 6]) -> (bool, bool) {
        let seen = inside(&self.clip, &self.rows, around);
        (seen, self.shadows.iter().any(|shadow| inside(shadow, &self.rows, around)))
    }

    /// Whether a surface `metres` off the finest's, in the box, is under half a pixel off.
    fn within(&self, metres: f64, around: &[f64; 6]) -> bool {
        let near = if self.perspective { nearest(&self.rows, around, self.eye) } else { 1.0 };
        let [stretch, pixels, slant] = self.scale;
        self.tall > 0.0 && metres * stretch * pixels * slant / near < 0.5
    }
}

impl Tiled {
    /// Pushes a draw for each of its squares that the view, or the sun's view, sees, placed by
    /// `rows` (the ground's matrix), with the `base` draw's colour, material and numbers: at
    /// the coarsest level that moves its surface under half a pixel of a picture `tall`
    /// pixels from top to bottom (0: every tile in full).
    pub(crate) fn draws(&self, base: MeshDraw, view: &View3, tall: f64, out: &mut Vec<MeshDraw>) {
        let clip = view.clip.map(f64::from);
        let mut shadows: Vec<[f64; 16]> = view.sun_maps().map(|shadow| shadow.clip.map(f64::from)).collect();
        shadows.extend(view.spot_shadow.map(|spot| spot.shadow.clip.map(f64::from)));
        let rows = base.rows.map(|row| row.map(f64::from));
        // How many pixels a metre at the box's nearest moves at most, a metre from the eye
        // (with perspective) or anywhere (with none): the pixels a unit spans at a unit
        // ahead, more off the middle of the picture (as much as the corners' slant adds), and
        // more by as much as the ground's matrix stretches it.
        let pixels = tall * clip[5].abs() / 2.0;
        let perspective = clip[11] != 0.0;
        let slant = if perspective {
            let tan = |c: f64| if c != 0.0 { 1.0 / (c * c) } else { 0.0 };
            1.0 + tan(clip[0]) + tan(clip[5])
        } else {
            1.0
        };
        let stretch = (0..3)
            .map(|c| (rows[0][c] * rows[0][c] + rows[1][c] * rows[1][c] + rows[2][c] * rows[2][c]).sqrt())
            .fold(0.0, f64::max);
        let eye = view.eye.map(f64::from);
        let seeing = Seeing { clip, shadows, rows, eye, perspective, scale: [stretch, pixels, slant], tall };
        match self.wide.len() {
            0 => (0..self.across * self.across).for_each(|at| self.tile(at, &seeing, base, out)),
            top => {
                let across = self.wide[top - 1].across;
                (0..across * across).for_each(|at| self.square(top - 1, at, &seeing, base, out));
            }
        }
    }

    /// The wide square `at` of the wide level `level`: itself, or what is under it.
    fn square(&self, level: usize, at: usize, seeing: &Seeing, base: MeshDraw, out: &mut Vec<MeshDraw>) {
        let wide = &self.wide[level];
        let around = &wide.boxes[at];
        let (seen, casts) = seeing.of(around);
        if !(seen || casts) {
            return;
        }
        let (column, row) = (at % wide.across, at / wide.across);
        if seeing.within(wide.errors[at], around) {
            let step = wide.span / (super::COARSE - 1);
            let place =
                [(column * wide.span) as f32, (row * wide.span) as f32, step as f32, self.last as f32];
            let tile = Tile { level: (STEPS.len() + level) as u32, at: at as u32, seen, casts, place };
            out.push(MeshDraw { tile: Some(tile), ..base });
            return;
        }
        // The four under it: squares of the level below, or tiles.
        let under = if level == 0 { self.across } else { self.wide[level - 1].across };
        for (x, z) in [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| (2 * column + i, 2 * row + j)) {
            if x < under && z < under {
                match level {
                    0 => self.tile(z * under + x, seeing, base, out),
                    _ => self.square(level - 1, z * under + x, seeing, base, out),
                }
            }
        }
    }

    /// The tile `at`, at the coarsest of its three levels that is fine enough.
    fn tile(&self, at: usize, seeing: &Seeing, base: MeshDraw, out: &mut Vec<MeshDraw>) {
        let around = &self.boxes[at];
        let (seen, casts) = seeing.of(around);
        if !(seen || casts) {
            return;
        }
        let level = (1..STEPS.len()).rev().find(|&k| seeing.within(self.errors[k][at], around)).unwrap_or(0);
        let (column, row) = ((at % self.across * TILE) as f32, (at / self.across * TILE) as f32);
        let place = [column, row, STEPS[level] as f32, self.last as f32];
        let tile = Tile { level: level as u32, at: at as u32, seen, casts, place };
        out.push(MeshDraw { tile: Some(tile), ..base });
    }
}

/// How far the eye at `eye` is from the nearest of the box `around` (in a frame `rows` places
/// in the world): the box round its eight corners placed, 0 from inside it.
fn nearest(rows: &[[f64; 4]; 3], around: &[f64; 6], eye: [f64; 3]) -> f64 {
    let mut low = [f64::MAX; 3];
    let mut high = [f64::MIN; 3];
    for corner in 0..8 {
        let local = [0, 1, 2].map(|k| around[k + if corner >> k & 1 == 1 { 3 } else { 0 }]);
        let world = rows.map(|row| row[0] * local[0] + row[1] * local[1] + row[2] * local[2] + row[3]);
        for k in 0..3 {
            (low[k], high[k]) = (low[k].min(world[k]), high[k].max(world[k]));
        }
    }
    let off: f64 = (0..3).map(|k| (low[k] - eye[k]).max(eye[k] - high[k]).max(0.0).powi(2)).sum();
    off.sqrt()
}

/// Whether any of the box `around` (in a frame `rows` places in the world) may be inside
/// the volume the matrix `clip` sees, depth reversed: false only when all eight of its
/// corners are outside one of its planes.
fn inside(clip: &[f64; 16], rows: &[[f64; 4]; 3], around: &[f64; 6]) -> bool {
    let mut outside = [true; 6];
    for corner in 0..8 {
        let local = [0, 1, 2].map(|k| around[k + if corner >> k & 1 == 1 { 3 } else { 0 }]);
        let world = rows.map(|row| row[0] * local[0] + row[1] * local[1] + row[2] * local[2] + row[3]);
        let seen: [f64; 4] = std::array::from_fn(|r| {
            clip[r] * world[0] + clip[4 + r] * world[1] + clip[8 + r] * world[2] + clip[12 + r]
        });
        let [x, y, z, w] = seen;
        let out = [x < -w, x > w, y < -w, y > w, z < 0.0, z > w];
        for (plane, out) in outside.iter_mut().zip(out) {
            *plane &= out;
        }
    }
    !outside.iter().any(|plane| *plane)
}
