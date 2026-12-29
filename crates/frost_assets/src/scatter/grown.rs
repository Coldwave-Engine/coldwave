//! Kinds grown round the eye (`grown = true` in a `.scatter.toml`): ground cover too dense to
//! keep a place of. The table keeps such a kind's rules, and no place: the renderer asks
//! [`Grown::share`] how much of the kind's density stands at each sample of the ground near
//! the eye, and the device places it there (`frost_render`'s `scatter/grown.rs`).
//!
//! ```toml
//! ground = "hills.ground.toml"
//! budget = 1000000                # the most triangles grown at once
//! kinds = [
//!     { model = "Tuft.glb", grown = true, density = 420, far = [16, 24], by = "cover.png",
//!       thin = 0.5, blend = 0.6, sway = 1 },
//!     { model = "Swathe.glb", grown = true, density = 9, near = [20, 30], far = [105, 150],
//!       layers = ["grass.png"], blend = 0.8 },
//! ]
//! ```
//!
//! Beside what a placed kind has, one is seen from `near = [none, all]` metres on, stands
//! `thin` times its height where its share nears none, and takes on the ground's own colour
//! and slope under it by `blend`. `by` is a grey picture over the whole ground, row 0 at -z:
//! white all of the density, black none, and none outside `band = [least, most]` of it; a
//! placed kind may have it too. `sizes` are where its model's levels change, in place of the
//! game's `[lods] sizes`, and `rows` puts it in lines that far apart, along its `turn`'s least.
//!
//! In a `VSCT` table that grows any, after the materials: the ground's name (length u32,
//! then UTF-8), the budget f32, how many pictures u32, each its width and height u32 and a
//! byte a sample; then for each kind u32 1 when it is grown (else 0) and its numbers
//! ([`Grown::words`]), four bytes each.

use crate::Ground;

/// The keys only a grown kind has.
pub const KEYS: [&str; 5] = ["near", "thin", "blend", "sizes", "rows"];

/// Why a kind's `sizes` are refused.
#[cfg(feature = "cook")]
pub(super) const NO_SIZES: &str = "has a `sizes` that is not [first, second], parts of the picture's height from 1 to 0, the first the larger";

/// What only a grown kind says, as its file has it.
#[cfg(feature = "cook")]
#[derive(Clone, Copy, Debug)]
pub(super) struct Said {
    pub near: [f64; 2],
    pub thin: f64,
    pub blend: f64,
    pub sizes: [f64; 2],
    pub rows: f64,
}

/// The most kinds a file grows: as many as the device keeps shares of at a sample.
pub const MOST: usize = 15;

/// The most triangles a file grows at once, unless it says.
pub const BUDGET: f32 = 1_000_000.0;

/// What a scatter's grown kinds share.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cover {
    /// The ground they grow on, by its path from the scatter's file; empty: nothing grows.
    pub ground: String,
    /// The most triangles they are at once, the whole way round the eye.
    pub budget: f32,
    /// The pictures they grow by.
    pub pictures: Vec<Picture>,
}

/// A grey picture over the whole ground: how much grows at each sample.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// Samples across x and along z, the first and the last on the ground's edges.
    pub size: [u32; 2],
    /// Each sample, row by row from -z.
    pub samples: Vec<u8>,
}

impl Picture {
    /// Its value from 0 to 1 at `u`, `v` across and along the ground (0 to 1), mixed between
    /// the four samples round it.
    pub fn at(&self, u: f64, v: f64) -> f64 {
        let place = |t: f64, side: u32| {
            let last = side.saturating_sub(1);
            let at = t.clamp(0.0, 1.0) * f64::from(last);
            let first = (at.floor() as u32).min(last.saturating_sub(1));
            (first, (first + 1).min(last), at - f64::from(first))
        };
        let ((x0, x1, fx), (z0, z1, fz)) = (place(u, self.size[0]), place(v, self.size[1]));
        let sample =
            |x: u32, z: u32| f64::from(self.samples[z as usize * self.size[0] as usize + x as usize]) / 255.0;
        let row = |z: u32| sample(x0, z) * (1.0 - fx) + sample(x1, z) * fx;
        row(z0) * (1.0 - fz) + row(z1) * fz
    }
}

/// How much of a kind's density a picture's `value` lets stand: the value, none outside `band`.
pub fn by_picture(value: f64, band: [f64; 2]) -> f64 {
    if value >= band[0] && value <= band[1] {
        value
    } else {
        0.0
    }
}

/// A grown kind's rules, as its file gives them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grown {
    /// Places a hundred square metres where its share is all.
    pub density: f32,
    /// How far up the ground's normal points at the least and the most.
    pub up: [f32; 2],
    /// The least and the most height of the ground.
    pub height: [f32; 2],
    /// The ground's layers it grows on, a bit each; none: all.
    pub layers: u32,
    /// The least their weight is where it stands.
    pub least: f32,
    /// Metres across one of its drifts (0: none), and the lot its noise is.
    pub drift: f32,
    /// See `drift`.
    pub lot: u32,
    /// The place of its picture among [`Cover::pictures`] plus one; 0: none.
    pub picture: u32,
    /// The band of its picture it stands in.
    pub band: [f32; 2],
    /// Metres from the eye where none of it is seen yet, and from where all is; 0, 0: from the eye on.
    pub near: [f32; 2],
    /// Metres it is sunk, times its size.
    pub sink: f32,
    /// How far it leans to the ground's normal: 0 upright, 1 square to the slope.
    pub tilt: f32,
    /// The least and the most size.
    pub scale: [f32; 2],
    /// The least and the most of its height beside that.
    pub tall: [f32; 2],
    /// The least and the most it is turned about up, in radians.
    pub turn: [f32; 2],
    /// How much of its height it has where its share nears none.
    pub thin: f32,
    /// How much of the ground's colour and slope it takes on.
    pub blend: f32,
    /// The parts of the picture's height its model's second and third level begin at; 0, 0:
    /// the game's own.
    pub sizes: [f32; 2],
    /// Metres between the lines it stands in, which run the way `turn` begins at; 0: none.
    pub rows: f32,
}

/// A place on a ground: `x` and `z` metres from its middle, and what the ground is there
/// ([`Ground::at`], [`Ground::weights`]).
#[derive(Clone, Copy, Debug)]
pub struct Spot<'a> {
    /// The ground.
    pub ground: &'a Ground,
    /// Metres from its middle.
    pub x: f32,
    /// See `x`.
    pub z: f32,
    /// Its height there, and its triangle's normal.
    pub height: f32,
    /// See `height`.
    pub normal: [f32; 3],
    /// Its layers' weights there.
    pub weights: &'a [f32],
}

/// How many four-byte words a grown kind's rules are.
const WORDS: usize = 27;

impl Grown {
    /// Its rules as the table has them.
    pub fn words(&self) -> [u32; WORDS] {
        let f = f32::to_bits;
        [
            f(self.density),
            f(self.up[0]),
            f(self.up[1]),
            f(self.height[0]),
            f(self.height[1]),
            self.layers,
            f(self.least),
            f(self.drift),
            self.lot,
            self.picture,
            f(self.band[0]),
            f(self.band[1]),
            f(self.near[0]),
            f(self.near[1]),
            f(self.sink),
            f(self.tilt),
            f(self.scale[0]),
            f(self.scale[1]),
            f(self.tall[0]),
            f(self.tall[1]),
            f(self.turn[0]),
            f(self.turn[1]),
            f(self.thin),
            f(self.blend),
            f(self.sizes[0]),
            f(self.sizes[1]),
            f(self.rows),
        ]
    }

    fn of(w: [u32; WORDS]) -> Self {
        let f = |at: usize| f32::from_bits(w[at]);
        let two = |at: usize| [f(at), f(at + 1)];
        Self {
            density: f(0),
            up: two(1),
            height: two(3),
            layers: w[5],
            least: f(6),
            drift: f(7),
            lot: w[8],
            picture: w[9],
            band: two(10),
            near: two(12),
            sink: f(14),
            tilt: f(15),
            scale: two(16),
            tall: two(18),
            turn: two(20),
            thin: f(22),
            blend: f(23),
            sizes: two(24),
            rows: f(26),
        }
    }

    /// How much of its density stands at `at`, 0 to 1: the rules that keep a placed kind's
    /// place, here as the share of places they would keep.
    pub fn share(&self, at: &Spot<'_>, pictures: &[Picture]) -> f32 {
        let Spot { ground, x, z, height, normal, weights } = *at;
        if normal[1] < self.up[0]
            || normal[1] > self.up[1]
            || height < self.height[0]
            || height > self.height[1]
        {
            return 0.0;
        }
        let mut share = 1.0f64;
        if self.layers != 0 {
            let on = weights.iter().enumerate().filter(|(at, _)| self.layers >> at & 1 == 1);
            let weight: f64 = on.map(|(_, weight)| f64::from(*weight)).sum();
            let least = f64::from(self.least);
            share = if least < 1.0 {
                ((weight - least) / (1.0 - least)).clamp(0.0, 1.0)
            } else {
                f64::from(u8::from(weight >= 1.0))
            };
        }
        if share > 0.0 && self.drift > 0.0 {
            let drift = f64::from(self.drift);
            let here = crate::ground::painted::noise(f64::from(x) / drift, f64::from(z) / drift, self.lot);
            share *= ((here - 0.5) / 0.15).clamp(0.0, 1.0);
        }
        if let Some(picture) = self.picture.checked_sub(1).and_then(|at| pictures.get(at as usize)) {
            let across = |at: f32, size: f32| f64::from(at) / f64::from(size) + 0.5;
            let value = picture.at(across(x, ground.size[0]), across(z, ground.size[1]));
            share *= by_picture(value, self.band.map(f64::from));
        }
        share as f32
    }
}

/// The picture of a grey PNG.
#[cfg(feature = "cook")]
pub(super) fn picture(file: &[u8]) -> Result<Picture, String> {
    let (width, height, samples) = crate::image::grey(file)?;
    if width < 2 || height < 2 {
        return Err(format!("it is {width} by {height}, and a picture of cover is 2 by 2 or more"));
    }
    Ok(Picture { size: [width, height], samples: samples.into_iter().map(|n| (n / 257) as u8).collect() })
}

/// Gives `scatter` the rules of the kinds `file` grows over the ground `ground`, each kind's
/// `layers` by their places among the ground's, and those of the `pictures` they grow by.
#[cfg(feature = "cook")]
pub(super) fn keep(
    scatter: &mut super::Scatter,
    (file, ground): (&super::File, &str),
    layers: &[Vec<usize>],
    mut pictures: Vec<(String, Picture)>,
) {
    pictures.retain(|(name, _)| file.kinds.iter().any(|k| k.grown.is_some() && k.by.as_ref() == Some(name)));
    let up = |degrees: f64| super::sin_cos(degrees.to_radians()).1 as f32;
    let two = |both: [f64; 2]| both.map(|n| n as f32);
    for (at, (kind, said)) in scatter.kinds.iter_mut().zip(&file.kinds).enumerate() {
        let Some(only) = said.grown else { continue };
        let picture = pictures.iter().position(|(name, _)| said.by.as_ref() == Some(name));
        kind.grown = Some(Grown {
            density: said.density as f32,
            up: [up(said.slope[1]), up(said.slope[0])],
            height: two(said.height),
            layers: layers[at].iter().fold(0, |bits, layer| bits | 1 << layer),
            least: said.least as f32,
            drift: said.drift as f32,
            lot: (file.seed as u32).wrapping_mul(31).wrapping_add(at as u32),
            picture: picture.map_or(0, |at| at as u32 + 1),
            band: two(said.band),
            near: two(only.near),
            sink: said.sink as f32,
            tilt: said.tilt as f32,
            scale: two(said.scale),
            tall: two(said.tall),
            turn: two(said.turn.map(f64::to_radians)),
            thin: only.thin as f32,
            blend: only.blend as f32,
            sizes: two(only.sizes),
            rows: only.rows as f32,
        });
    }
    let pictures = pictures.into_iter().map(|(_, picture)| picture).collect();
    scatter.cover = Cover { ground: ground.to_owned(), budget: file.budget as f32, pictures };
}

/// What a table that grows something ends in.
pub(super) fn write(cover: &Cover, kinds: &[super::Kind], out: &mut Vec<u8>) {
    out.extend_from_slice(&(cover.ground.len() as u32).to_le_bytes());
    out.extend_from_slice(cover.ground.as_bytes());
    out.extend_from_slice(&cover.budget.to_le_bytes());
    out.extend_from_slice(&(cover.pictures.len() as u32).to_le_bytes());
    for picture in &cover.pictures {
        out.extend(picture.size.iter().flat_map(|n| n.to_le_bytes()));
        out.extend_from_slice(&picture.samples);
    }
    for kind in kinds {
        out.extend_from_slice(&u32::from(kind.grown.is_some()).to_le_bytes());
        out.extend(kind.grown.iter().flat_map(Grown::words).flat_map(u32::to_le_bytes));
    }
}

/// Reads what [`write`] wrote, all of `rest`, for `kinds`; None when it is not that.
pub(super) fn read(mut rest: &[u8], kinds: &mut [super::Kind]) -> Option<Cover> {
    let mut take = |count: usize| {
        let (head, tail) = rest.split_at_checked(count)?;
        rest = tail;
        Some(head)
    };
    fn word(bytes: &[u8]) -> Option<u32> {
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    }
    let length = word(take(4)?)? as usize;
    let ground = String::from_utf8(take(length)?.to_vec()).ok()?;
    let budget = f32::from_bits(word(take(4)?)?);
    let many = word(take(4)?)?;
    let mut pictures = Vec::new();
    for _ in 0..many {
        let size = [word(take(4)?)?, word(take(4)?)?];
        let samples = take((size[0] as usize).checked_mul(size[1] as usize)?)?.to_vec();
        if samples.is_empty() {
            return None;
        }
        pictures.push(Picture { size, samples });
    }
    for kind in kinds {
        if word(take(4)?)? != 0 {
            let mut words = [0; WORDS];
            for to in &mut words {
                *to = word(take(4)?)?;
            }
            kind.grown = Some(Grown::of(words));
        }
    }
    rest.is_empty().then_some(Cover { ground, budget, pictures })
}

#[cfg(all(test, feature = "cook"))]
mod tests {
    use super::super::{cook, Scatter};
    use super::*;

    fn grey(side: u32, bytes: &[u8]) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = ::png::Encoder::new(&mut file, side, side);
        encoder.set_color(::png::ColorType::Grayscale);
        encoder.write_header().unwrap().write_image_data(bytes).unwrap();
        file
    }

    /// A flat ground 30 metres a side, and a cover picture white on its right half.
    fn beside(name: &str) -> Result<Vec<u8>, String> {
        match name {
            "flat.ground.toml" => Ok(b"heights = \"flat.png\"\nsize = [30, 30]\n".to_vec()),
            "flat.png" => Ok(grey(4, &[0; 16])),
            "cover.png" => Ok(grey(4, &[0, 0, 255, 255].repeat(4))),
            _ => Err(format!("{name} is not here")),
        }
    }

    fn cooked(kinds: &str) -> Result<Scatter, String> {
        let file = format!("ground = \"flat.ground.toml\"\nkinds = [{kinds}]\n");
        Scatter::from_bytes(&cook(file.as_bytes(), &beside)?)
    }

    #[test]
    fn a_grown_kind_has_its_rules_and_no_place_and_reads_back_as_it_was_written() {
        let scatter = cooked("{ model = \"a.glb\", grown = true, density = 420, far = [16, 24], by = \"cover.png\", band = [0.25, 1], thin = 0.5, blend = 0.6, sizes = [0.06, 0.02], rows = 0.4 }, { model = \"b.glb\", density = 5 }").unwrap();
        let [grown, placed] = &scatter.kinds[..] else { panic!("two kinds") };
        assert!(grown.placed.is_empty() && !grown.cast, "it casts only where it says so");
        assert!(!placed.placed.is_empty() && placed.grown.is_none());
        let rules = grown.grown.expect("its rules");
        assert_eq!((rules.density, rules.picture, rules.band), (420.0, 1, [0.25, 1.0]));
        assert_eq!((rules.thin, rules.blend, scatter.cover.budget), (0.5, 0.6, BUDGET));
        assert_eq!((rules.sizes, rules.rows), ([0.06, 0.02], 0.4));
        assert_eq!((scatter.cover.ground.as_str(), scatter.cover.pictures.len()), ("flat.ground.toml", 1));
        assert_eq!(Scatter::from_bytes(&scatter.to_bytes()), Ok(scatter.clone()));
        let mut cut = scatter.to_bytes();
        cut.pop();
        assert!(Scatter::from_bytes(&cut).is_err());
        // As much of it stands as its picture is white, and none outside its band of it.
        let ground = Ground::from_bytes(
            &crate::ground::cook(&beside("flat.ground.toml").unwrap(), &beside, 0).unwrap(),
        )
        .unwrap();
        let share = |x: f32| {
            let (height, normal) = ground.at(x, 0.0).unwrap();
            let spot = Spot { ground: &ground, x, z: 0.0, height, normal, weights: &[] };
            rules.share(&spot, &scatter.cover.pictures)
        };
        assert_eq!([share(-10.0), share(10.0), share(0.0)], [0.0, 1.0, 0.5]);
        assert_eq!(share(-4.0), 0.0, "a tenth is under its band");
    }

    #[test]
    fn a_placed_kind_stands_as_thick_as_its_picture_too() {
        let whole = cooked("{ model = \"a.glb\", density = 50 }").unwrap();
        let by = cooked("{ model = \"a.glb\", density = 50, by = \"cover.png\" }").unwrap();
        let of = |scatter: &Scatter| scatter.kinds[0].placed.clone();
        let left = |scatter: &Scatter| of(scatter).iter().filter(|p| p.at[0] < -5.0).count();
        assert!(left(&whole) > 0 && left(&by) == 0);
        assert!(of(&by).iter().all(|place| of(&whole).contains(place)), "none stands elsewhere for it");
        assert_eq!(by.cover, Cover::default(), "its picture is of no use past the cook");
    }

    #[test]
    fn a_grown_kind_s_mistakes_are_said() {
        let refused = |kinds: &str, said: &str| {
            let reason = cooked(kinds).unwrap_err();
            assert!(reason.contains(said), "{reason}");
        };
        refused("{ model = \"a.glb\", density = 5, blend = 0.5 }", "only a kind with `grown = true` has");
        refused("{ model = \"a.glb\", density = 5, rows = 0.4 }", "only a kind with `grown = true` has");
        for sizes in ["0.1", "[0.02, 0.06]", "[2, 1]", "[0, 0]", "[0.1, \"a\"]"] {
            refused(
                &format!("{{ model = \"a.glb\", grown = true, sizes = {sizes} }}"),
                "the first the larger",
            );
        }
        refused("{ model = \"a.glb\", density = 5, band = [0, 1] }", "no `by = \"NAME.png\"`");
        refused("{ model = \"a.glb\", density = 5, grown = true, by = \"no.png\" }", "no.png");
        refused("{ model = \"a.glb\", density = 5, grown = 1 }", "not true or false");
        refused("{ model = \"a.glb\", density = 5, grown = true, far = [0, 0] }", "how far from the eye");
        refused("{ model = \"a.glb\", density = 5, grown = true, impostor = 0.05 }", "an `impostor`");
        let many = vec!["{ model = \"a.glb\", density = 5, grown = true }"; MOST + 1].join(", ");
        refused(&many, "it grows more than 15 kinds");
    }
}
