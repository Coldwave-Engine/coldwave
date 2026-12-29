//! Which of a ground's squares a picture draws, and each at which level: from its widest
//! squares down, one neither the view nor a shadow map sees is left out with all under it (nor does
//! the view see what stands behind the hills, `hills.rs`), one whose surface is within half
//! a pixel of the finest's is drawn as it is, and any other gives way to the four under it, down to the tiles and their three levels. Where the sun's
//! maps go by their own texels (`[lods] shadows`), a square the picture and a map ask for at
//! two levels is two draws: one for the picture alone, one for the maps.

use frost_gfx::{MeshDraw, Tile, View3};

use super::{hills::Hills, Rule, Tiled, STEPS, TILE};

/// How a picture sees a ground: its view and its shadows' as numbers, the ground's matrix,
/// and how many pixels a metre a metre from the eye moves.
struct Seeing<'a> {
    clip: [f64; 16],
    /// Each shadow map's matrix, and the most metres a surface may be off in it (None: as
    /// much as in the picture).
    shadows: Vec<([f64; 16], Option<f64>)>,
    rows: [[f64; 4]; 3],
    eye: [f64; 3],
    perspective: bool,
    /// How much the ground's matrix stretches it, the pixels a metre spans a metre ahead
    /// (with perspective) or anywhere (with none), and how much more off the picture's middle.
    scale: [f64; 3],
    /// The picture's pixels from top to bottom; 0: every tile in full.
    tall: f64,
    /// How many of them a surface may be off the finest's.
    pixels: f64,
    hills: Option<&'a Hills>,
}

/// What is asked of a box: whether the picture draws it, whether a shadow map does, and the
/// most metres off its surface may be for the maps (None: as much as for the picture).
#[derive(Clone, Copy)]
struct Asked {
    seen: bool,
    casts: bool,
    off: Option<f64>,
}

impl Seeing<'_> {
    /// What is asked of the box, of what is asked of the one round it.
    fn of(&self, around: &[f64; 6], asked: Asked) -> Asked {
        let shows = || {
            let (low, high) = placed(&self.rows, around);
            !self.hills.is_some_and(|hills| hills.hide(low, high))
        };
        let seen = asked.seen && inside(&self.clip, &self.rows, around) && shows();
        let mut maps =
            self.shadows.iter().filter(|(clip, _)| asked.casts && inside(clip, &self.rows, around));
        let first = maps.next();
        // The finest any map asks for; the picture's, where one goes by the picture.
        let off = maps.fold(first.and_then(|(_, off)| *off), |least, (_, off)| Some(least?.min((*off)?)));
        Asked { seen, casts: first.is_some(), off }
    }

    /// Whether a surface `metres` off the finest's, in the box, is fine enough for the
    /// picture, and for the shadow maps.
    fn within(&self, metres: f64, around: &[f64; 6], asked: Asked) -> [bool; 2] {
        let near = if self.perspective { nearest(&self.rows, around, self.eye) } else { 1.0 };
        let [stretch, pixels, slant] = self.scale;
        let picture = self.tall > 0.0 && metres * stretch * pixels * slant / near < self.pixels;
        [picture, asked.off.map_or(picture, |off| metres * stretch < off)]
    }
}

impl Tiled {
    /// Pushes a draw for each of its squares that the view, or the sun's view, sees, placed by
    /// `rows` (the ground's matrix), with the `base` draw's colour, material and numbers: at
    /// the coarsest level that moves its surface under the `rule`'s pixels of a picture `tall`
    /// pixels from top to bottom (0: every tile in full); and none for the view that `hills`
    /// hide from it.
    pub(crate) fn draws(
        &self,
        base: MeshDraw,
        (view, hills): (&View3, Option<&Hills>),
        tall: f64,
        rule: Rule,
        out: &mut Vec<MeshDraw>,
    ) {
        let clip = view.clip.map(f64::from);
        // A map's lift is a texel and a half: its surfaces may be off by half a texel.
        let sun = view.sun_maps().map(|shadow| (shadow, rule.by_map.then_some(f64::from(shadow.lift) / 3.0)));
        let torch = view.spot_shadow.map(|spot| (spot.shadow, None));
        let shadows = sun.chain(torch).map(|(shadow, off)| (shadow.clip.map(f64::from), off)).collect();
        let rows = base.rows.map(|row| row.map(f64::from));
        // How many pixels a metre at the box's nearest moves at most, a metre from the eye
        // (with perspective) or anywhere (with none): the pixels a unit spans at a unit
        // ahead, more off the middle of the picture (as much as the corners' slant adds), and
        // more by as much as the ground's matrix stretches it.
        let focal = lens(&clip);
        let pixels = tall * focal[1] / 2.0;
        let perspective = perspective(&clip);
        let slant = if perspective {
            let tan = |c: f64| if c != 0.0 { 1.0 / (c * c) } else { 0.0 };
            1.0 + tan(focal[0]) + tan(focal[1])
        } else {
            1.0
        };
        let stretch = (0..3)
            .map(|c| (rows[0][c] * rows[0][c] + rows[1][c] * rows[1][c] + rows[2][c] * rows[2][c]).sqrt())
            .fold(0.0, f64::max);
        let eye = view.eye.map(f64::from);
        let scale = [stretch, pixels, slant];
        let seeing =
            Seeing { clip, shadows, rows, eye, perspective, scale, tall, pixels: rule.pixels, hills };
        let asked = Asked { seen: true, casts: true, off: None };
        match self.wide.len() {
            0 => (0..self.across * self.across).for_each(|at| self.tile(at, &seeing, asked, base, out)),
            top => {
                let across = self.wide[top - 1].across;
                (0..across * across).for_each(|at| self.square(top - 1, at, &seeing, asked, base, out));
            }
        }
    }

    /// The wide square `at` of the wide level `level`: itself, or what is under it, for each
    /// of the picture and the maps that asks for it.
    fn square(
        &self,
        level: usize,
        at: usize,
        seeing: &Seeing<'_>,
        asked: Asked,
        base: MeshDraw,
        out: &mut Vec<MeshDraw>,
    ) {
        let wide = &self.wide[level];
        let around = &wide.boxes[at];
        let asked = seeing.of(around, asked);
        if !(asked.seen || asked.casts) {
            return;
        }
        let (column, row) = (at % wide.across, at / wide.across);
        let fine = seeing.within(wide.errors[at], around, asked);
        let (seen, casts) = (asked.seen && fine[0], asked.casts && fine[1]);
        if seen || casts {
            let step = wide.span / (super::COARSE - 1);
            let place =
                [(column * wide.span) as f32, (row * wide.span) as f32, step as f32, self.last as f32];
            let tile = Tile { level: (STEPS.len() + level) as u32, at: at as u32, seen, casts, place };
            out.push(MeshDraw { tile: Some(tile), ..base });
        }
        let left = Asked { seen: asked.seen && !seen, casts: asked.casts && !casts, ..asked };
        if !(left.seen || left.casts) {
            return;
        }
        // The four under it: squares of the level below, or tiles.
        let under = if level == 0 { self.across } else { self.wide[level - 1].across };
        for (x, z) in [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| (2 * column + i, 2 * row + j)) {
            if x < under && z < under {
                match level {
                    0 => self.tile(z * under + x, seeing, left, base, out),
                    _ => self.square(level - 1, z * under + x, seeing, left, base, out),
                }
            }
        }
    }

    /// The tile `at`, at the coarsest of its three levels that is fine enough for the picture,
    /// and for the maps: one draw where the two are one.
    fn tile(&self, at: usize, seeing: &Seeing<'_>, asked: Asked, base: MeshDraw, out: &mut Vec<MeshDraw>) {
        let around = &self.boxes[at];
        let asked = seeing.of(around, asked);
        if !(asked.seen || asked.casts) {
            return;
        }
        let coarsest = |who: usize| {
            (1..STEPS.len())
                .rev()
                .find(|&k| seeing.within(self.errors[k][at], around, asked)[who])
                .unwrap_or(0)
        };
        let levels = [coarsest(0), coarsest(1)];
        let (column, row) = ((at % self.across * TILE) as f32, (at / self.across * TILE) as f32);
        let mut push = |level: usize, seen: bool, casts: bool| {
            let place = [column, row, STEPS[level] as f32, self.last as f32];
            let tile = Tile { level: level as u32, at: at as u32, seen, casts, place };
            out.push(MeshDraw { tile: Some(tile), ..base });
        };
        if asked.seen && asked.casts && levels[0] != levels[1] {
            push(levels[0], true, false);
            push(levels[1], false, true);
        } else {
            push(levels[usize::from(!asked.seen)], asked.seen, asked.casts);
        }
    }
}

/// How many half pictures across, and up, a unit spans a unit ahead of the eye (anywhere,
/// with no perspective), whichever way it looks.
pub(super) fn lens(clip: &[f64; 16]) -> [f64; 2] {
    [0, 1].map(|r| (clip[r] * clip[r] + clip[4 + r] * clip[4 + r] + clip[8 + r] * clip[8 + r]).sqrt())
}

/// Whether what is farther off is smaller, whichever way the eye looks: straight down, only one of
/// the three is not 0, and it is not the last.
pub(super) fn perspective(clip: &[f64; 16]) -> bool {
    [clip[3], clip[7], clip[11]] != [0.0; 3]
}

/// The box round the box `around` (in a frame `rows` places in the world), in the world: its
/// lowest corner and its highest.
fn placed(rows: &[[f64; 4]; 3], around: &[f64; 6]) -> ([f64; 3], [f64; 3]) {
    let mut low = [f64::MAX; 3];
    let mut high = [f64::MIN; 3];
    for corner in 0..8 {
        let local = [0, 1, 2].map(|k| around[k + if corner >> k & 1 == 1 { 3 } else { 0 }]);
        let world = rows.map(|row| row[0] * local[0] + row[1] * local[1] + row[2] * local[2] + row[3]);
        for k in 0..3 {
            (low[k], high[k]) = (low[k].min(world[k]), high[k].max(world[k]));
        }
    }
    (low, high)
}

/// How far the eye at `eye` is from the nearest of the box round `around` placed by `rows`, 0
/// from inside it.
fn nearest(rows: &[[f64; 4]; 3], around: &[f64; 6], eye: [f64; 3]) -> f64 {
    let (low, high) = placed(rows, around);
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
