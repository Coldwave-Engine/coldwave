//! Scatters: rocks, bushes, trees and flowers over a ground as data, not as things a scene
//! lists. A `.scatter.toml` file names the ground it lies on and a table of kinds; the cook
//! places them, cell by cell, and keeps only what stands:
//!
//! ```toml
//! ground = "hills.ground.toml"   # beside this file; placed in its frame
//! seed = 7                       # another seed, other places
//! cell = 16                      # metres a cell: what is placed, and drawn, together
//! kinds = [
//!     { model = "Rock_3.glb", density = 2, slope = [0, 40], sink = 0.2, tilt = 1,
//!       scale = [0.6, 1.4], far = [90, 110], cast = true },
//!     { model = "Flowers.glb", density = 30, layers = ["grass.png"], least = 0.6,
//!       far = [40, 50], cast = false, sway = 1 },
//! ]
//! ```
//!
//! A kind is `density` placements a hundred square metres, each kept where the ground's
//! slope is within `slope` (degrees), its height within `height` (metres) and the summed
//! weight of the ground's `layers` (named by their pictures) is at least `least`, and, with
//! `drift = 20`, only in drifts some 20 metres across (patches of a smooth noise of its own
//! over the ground, thinned toward their edges: poppies in drifts, not salt). Each is
//! turned about up by `turn` (degrees, a range), sized by `scale` and made taller by
//! `tall` (ranges), leaned toward the ground's normal by `tilt` (0 upright, 1 square to the
//! slope) and sunk `sink` metres times its size. It is drawn out to `far = [start, end]`
//! metres from the eye, thinning out place by place over the band (none: always), casts
//! a shadow when `cast`, its colours are multiplied by `tint`, and the wind sways it by
//! `sway` (0, none: a rock; 1, a flower's; `frost_core::Wind`). `material = "leaves"` draws
//! it with that material of the game's `[render.materials]`, as `Mesh.material` draws a thing,
//! and `p = [a, b, c, d]` are its own four numbers, which the material's functions read as
//! `thing`. `impostor = 0.05` has a place smaller than that part of the picture's height drawn
//! as one square from pictures of its model (`far.rs`), 0 none; with none written the renderer
//! says which models are worth it.
//!
//! A kind with `places = "trees.places"` is placed by that file instead, a line a place
//! (`scatter/places.rs`): `{ model = "Pine.glb", places = "pines.places", far = [300, 340] }`.
//! It has no density and no rules, and a scatter whose kinds all have their places needs no
//! `ground`.
//!
//! A kind with `by = "cover.png"` stands as thick as that grey picture over the ground says,
//! and one with `grown = true` has no places at all: the device grows it round the eye
//! (`scatter/grown.rs`).
//!
//! The same file gives the same bytes on every machine: every number is made from whole
//! numbers by a seeded hash of the cell, the kind and the place's count, by + - * / and
//! square roots alone (the angles too, [`sin_cos`]).
//!
//! `VSCT` layout, little-endian: "VSCT", version u32 (1), cell f32, kinds u32; each kind
//! its model's name (length u32, then UTF-8), far start and end f32, cast u32, tint u32, the places
//! dropped u32 x 4 (off the ground, off its slope, off its heights, off its layers), the places
//! kept u32, then each place: x, y, z, its turn x, y, z, w and its size along x, y, z, f32.
//! Places are in cell order: rows of cells from -z, each from -x. Then, only when a kind
//! sways or has a material or numbers, each kind's `sway` f32 (a table that sways nothing is
//! the bytes it always was). Then, only when a kind has a material or numbers, each kind's
//! material's name (length u32, then UTF-8; none: empty) and its four numbers f32. Then, only
//! when a kind says an `impostor` or is grown (the two parts before it are then written
//! whatever they say), a word of what follows, in this order: 1, each kind's `impostor` f32,
//! below 0 where it says none; 4, whether each kind says `depth = "write"`, u32; 2, what
//! `scatter/grown.rs` says, to the end. A word with any other bit is refused.

const MAGIC: &[u8; 4] = b"VSCT";
const VERSION: u32 = 1;

/// What follows in a table that says more of its kinds: a bit each, in this order.
const IMPOSTORS: u32 = 1;
const GROWN: u32 = 2;
const DEPTHS: u32 = 4;

pub mod grown;

pub use grown::{Cover, Grown};

/// A ground's scatter, as cooked.
#[derive(Clone, Debug, PartialEq)]
pub struct Scatter {
    /// Metres a cell.
    pub cell: f32,
    /// Its kinds, in the file's order.
    pub kinds: Vec<Kind>,
    /// What its grown kinds share.
    pub cover: Cover,
}

/// One kind of a scatter and its places.
#[derive(Clone, Debug, PartialEq)]
pub struct Kind {
    /// Its model, by its path from the scatter's file.
    pub model: String,
    /// Metres from the eye where it starts fading and where it is gone; 0, 0: never.
    pub far: [f32; 2],
    /// Whether it casts a shadow.
    pub cast: bool,
    /// What its model's colours are multiplied by, 0xRRGGBB.
    pub tint: u32,
    /// How much the wind sways it: 0 not at all.
    pub sway: f32,
    /// The material it is drawn with, by its name among the game's; empty: none.
    pub material: String,
    /// Its own four numbers, which its material's functions read as `thing`.
    pub p: [f32; 4],
    /// The part of the picture's height under which a place is drawn from its model's far
    /// pictures (`far.rs`); 0: never; None: as the renderer finds best.
    pub impostor: Option<f32>,
    /// Whether its see-through parts write depth, as a whole thing does (`depth = "write"`).
    pub writes_depth: bool,
    /// How many places were dropped: off the ground, off its slope, off its heights, off its
    /// layers or its drifts.
    pub dropped: [u32; 4],
    /// The places kept, in cell order; none of a grown kind.
    pub placed: Vec<Placed>,
    /// Its rules when it is grown round the eye.
    pub grown: Option<Grown>,
}

/// One placement, in the ground's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Where its model's origin stands.
    pub at: [f32; 3],
    /// How it is turned: x, y, z, w.
    pub turn: [f32; 4],
    /// Its size along its own x, y and z.
    pub scale: [f32; 3],
}

/// The keys of a `.scatter.toml`.
pub const KEYS: [&str; 5] = ["ground", "seed", "cell", "kinds", "budget"];
/// The keys of one of its `kinds`.
pub const KIND_KEYS: [&str; 29] = [
    "model", "density", "slope", "height", "layers", "least", "sink", "tilt", "scale", "tall", "turn", "far",
    "cast", "tint", "sway", "places", "material", "p", "drift", "impostor", "by", "band", "grown", "near",
    "thin", "blend", "sizes", "rows", "depth",
];
/// The keys of a kind placed by its `places` file: where and how each stands is the file's.
pub const PLACED_KEYS: [&str; 10] =
    ["model", "places", "far", "cast", "tint", "sway", "material", "p", "impostor", "depth"];

/// The fewest and most metres a cell.
pub const CELLS: (f32, f32) = (1.0, 256.0);

/// The most places a scatter keeps.
pub const MOST: usize = 1 << 22;

impl Scatter {
    /// Every place of every kind.
    pub fn count(&self) -> usize {
        self.kinds.iter().map(|kind| kind.placed.len()).sum()
    }

    /// The `VSCT` bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(16 + self.count() * 40);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&self.cell.to_le_bytes());
        out.extend_from_slice(&(self.kinds.len() as u32).to_le_bytes());
        for kind in &self.kinds {
            out.extend_from_slice(&(kind.model.len() as u32).to_le_bytes());
            out.extend_from_slice(kind.model.as_bytes());
            out.extend_from_slice(&kind.far[0].to_le_bytes());
            out.extend_from_slice(&kind.far[1].to_le_bytes());
            out.extend_from_slice(&u32::from(kind.cast).to_le_bytes());
            out.extend_from_slice(&kind.tint.to_le_bytes());
            for dropped in kind.dropped.iter().chain([&(kind.placed.len() as u32)]) {
                out.extend_from_slice(&dropped.to_le_bytes());
            }
            for place in &kind.placed {
                for value in place.at.iter().chain(&place.turn).chain(&place.scale) {
                    out.extend_from_slice(&value.to_le_bytes());
                }
            }
        }
        let far = self.kinds.iter().any(|kind| kind.impostor.is_some());
        let grows = self.kinds.iter().any(|kind| kind.grown.is_some());
        let depths = self.kinds.iter().any(|kind| kind.writes_depth);
        let bit = |says: bool, bit: u32| if says { bit } else { 0 };
        let more = bit(far, IMPOSTORS) | bit(depths, DEPTHS) | bit(grows, GROWN);
        let own = more != 0 || self.kinds.iter().any(|kind| !kind.material.is_empty() || kind.p != [0.0; 4]);
        if own || self.kinds.iter().any(|kind| kind.sway != 0.0) {
            self.kinds.iter().for_each(|kind| out.extend_from_slice(&kind.sway.to_le_bytes()));
        }
        for kind in self.kinds.iter().filter(|_| own) {
            out.extend_from_slice(&(kind.material.len() as u32).to_le_bytes());
            out.extend_from_slice(kind.material.as_bytes());
            kind.p.iter().for_each(|n| out.extend_from_slice(&n.to_le_bytes()));
        }
        if more != 0 {
            out.extend_from_slice(&more.to_le_bytes());
        }
        for kind in self.kinds.iter().filter(|_| far) {
            out.extend_from_slice(&kind.impostor.unwrap_or(-1.0).to_le_bytes());
        }
        for kind in self.kinds.iter().filter(|_| depths) {
            out.extend_from_slice(&u32::from(kind.writes_depth).to_le_bytes());
        }
        if grows {
            grown::write(&self.cover, &self.kinds, &mut out);
        }
        out
    }

    /// A scatter from its `VSCT` bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let bad = || "it is not a cooked scatter (VSCT 1)".to_owned();
        let rest = bytes.strip_prefix(MAGIC).ok_or_else(bad)?;
        let word = |at: usize| {
            rest.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or_else(bad)
        };
        let float = |at: usize| word(at).map(f32::from_bits);
        if word(0)? != VERSION {
            return Err(bad());
        }
        let cell = float(4)?;
        let many = word(8)? as usize;
        let mut at = 12;
        let mut kinds = Vec::new();
        for _ in 0..many {
            let length = word(at)? as usize;
            let name = rest.get(at + 4..at + 4 + length).ok_or_else(bad)?;
            let model = String::from_utf8(name.to_vec()).map_err(|_| bad())?;
            at += 4 + length;
            let far = [float(at)?, float(at + 4)?];
            let (cast, tint) = (word(at + 8)? != 0, word(at + 12)?);
            let dropped = [word(at + 16)?, word(at + 20)?, word(at + 24)?, word(at + 28)?];
            let count = word(at + 32)? as usize;
            at += 36;
            if count > MOST || rest.len() < at + count * 40 {
                return Err(bad());
            }
            let placed = (0..count)
                .map(|n| {
                    let f = |k: usize| float(at + n * 40 + k * 4).unwrap_or(0.0);
                    Placed {
                        at: [f(0), f(1), f(2)],
                        turn: [f(3), f(4), f(5), f(6)],
                        scale: [f(7), f(8), f(9)],
                    }
                })
                .collect();
            at += count * 40;
            let (material, p) = (String::new(), [0.0; 4]);
            let (sway, impostor, writes_depth, grown) = (0.0, None, false, None);
            kinds.push(Kind {
                model,
                far,
                cast,
                tint,
                sway,
                material,
                p,
                impostor,
                writes_depth,
                dropped,
                placed,
                grown,
            });
        }
        if at + 4 * kinds.len() <= rest.len() && at != rest.len() {
            for kind in &mut kinds {
                kind.sway = float(at)?;
                at += 4;
            }
        }
        // Each kind's material and numbers, in a table that has any.
        if at != rest.len() {
            for kind in &mut kinds {
                let length = word(at)? as usize;
                let name = rest.get(at + 4..at + 4 + length).ok_or_else(bad)?;
                kind.material = String::from_utf8(name.to_vec()).map_err(|_| bad())?;
                at += 4 + length;
                kind.p = [float(at)?, float(at + 4)?, float(at + 8)?, float(at + 12)?];
                at += 16;
            }
        }
        // What else it says, in a table that says more.
        let mut cover = Cover::default();
        let mut more = 0;
        if at != rest.len() {
            more = word(at)?;
            at += 4;
        }
        if more & !(IMPOSTORS | DEPTHS | GROWN) != 0 {
            return Err(bad());
        }
        if more & IMPOSTORS != 0 {
            for kind in &mut kinds {
                kind.impostor = Some(float(at)?).filter(|size| *size >= 0.0);
                at += 4;
            }
        }
        if more & DEPTHS != 0 {
            for kind in &mut kinds {
                kind.writes_depth = word(at)? != 0;
                at += 4;
            }
        }
        if more & GROWN != 0 {
            cover = grown::read(&rest[at..], &mut kinds).ok_or_else(bad)?;
            at = rest.len();
        }
        if at != rest.len() {
            return Err(bad());
        }
        Ok(Self { cell, kinds, cover })
    }
}

/// What one kind of a `.scatter.toml` says.
#[cfg(feature = "cook")]
mod places;

#[cfg(feature = "cook")]
#[derive(Clone, Debug)]
struct Said {
    model: String,
    /// The file its places are written in; None: placed by `density` and the rules.
    places: Option<String>,
    density: f64,
    slope: [f64; 2],
    height: [f64; 2],
    layers: Vec<String>,
    least: f64,
    /// Metres across one of its drifts; 0: it stands everywhere its rules let it.
    drift: f64,
    /// The grey picture that says how thick it stands, and the band of it that counts.
    by: Option<String>,
    band: [f64; 2],
    /// Grown round the eye: what only such a kind says.
    grown: Option<grown::Said>,
    sink: f64,
    tilt: f64,
    scale: [f64; 2],
    tall: [f64; 2],
    turn: [f64; 2],
    far: [f64; 2],
    cast: bool,
    tint: u32,
    sway: f64,
    material: String,
    p: [f32; 4],
    impostor: Option<f32>,
    writes_depth: bool,
}

/// What a `.scatter.toml` says: its ground, seed, cell and kinds.
#[cfg(feature = "cook")]
struct File {
    /// The ground its kinds are placed over; None only when every kind has its `places`.
    ground: Option<String>,
    seed: u64,
    cell: f64,
    kinds: Vec<Said>,
    /// The most triangles its grown kinds are at once.
    budget: f64,
}

/// The ground a `.scatter.toml` names, then the pictures that ground names, each by its
/// path from the scatter's folder; `beside` reads the ground's file.
#[cfg(feature = "cook")]
pub(crate) fn files(
    source: &[u8],
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<String>, String> {
    let file = read(source)?;
    let mut files = Vec::new();
    if let Some(ground) = file.ground.filter(|_| file.kinds.iter().any(|kind| kind.places.is_none())) {
        let pictures = crate::ground::files(&beside(&ground)?)?;
        files.extend(pictures.iter().map(|name| near(&ground, name)));
        files.insert(0, ground);
    }
    files.extend(named(file.kinds.iter().map(|kind| (&kind.places, &kind.by))));
    Ok(files)
}

/// The files kinds name, each once.
#[cfg(feature = "cook")]
fn named<'a>(kinds: impl Iterator<Item = (&'a Option<String>, &'a Option<String>)>) -> Vec<String> {
    let mut files: Vec<String> = Vec::new();
    for name in kinds.flat_map(|(places, by)| places.iter().chain(by)) {
        if !files.contains(name) {
            files.push(name.clone());
        }
    }
    files
}

/// The files a `.scatter.toml`'s kinds are cooked from (their `places`, their `by` pictures),
/// each by its path from the scatter's folder; none for a file that is not one.
#[cfg(feature = "cook")]
pub fn places_of(source: &[u8]) -> Vec<String> {
    let read = read(source);
    read.map(|file| named(file.kinds.iter().map(|kind| (&kind.places, &kind.by)))).unwrap_or_default()
}

/// `name`, a path from the folder of the file `from`, as a path from `from`'s own folder.
#[cfg(feature = "cook")]
fn near(from: &str, name: &str) -> String {
    match from.rsplit_once('/') {
        Some((folder, _)) => format!("{folder}/{name}"),
        None => name.to_owned(),
    }
}

/// What a `.scatter.toml` says.
#[cfg(feature = "cook")]
fn read(source: &[u8]) -> Result<File, String> {
    use toml::de::{DeTable, DeValue};
    let text = std::str::from_utf8(source).map_err(|_| "it is not UTF-8 text".to_owned())?;
    let table = DeTable::parse(text).map_err(|error| format!("it is not TOML: {}", error.message()))?;
    let table = table.get_ref();
    for key in table.keys() {
        if !KEYS.contains(&key.get_ref().as_ref()) {
            return Err(format!("it has `{}`, which a scatter does not: {}", key.get_ref(), KEYS.join(", ")));
        }
    }
    let number = |value: &DeValue| match value {
        DeValue::Integer(x) => x.as_str().parse::<f64>().ok(),
        DeValue::Float(x) => x.as_str().parse::<f64>().ok(),
        _ => None,
    };
    let get = |key: &str| table.get(key).map(|item| item.get_ref());
    let ground = match get("ground") {
        Some(DeValue::String(name)) => Some(name.to_string()),
        // Only a scatter whose kinds all have their `places` lies on none.
        None if matches!(get("kinds"), Some(DeValue::Array(_))) => None,
        _ => return Err("it has no `ground = \"NAME.ground.toml\"`: the ground it lies on".to_owned()),
    };
    let seed = match get("seed") {
        None => 0,
        Some(DeValue::Integer(x)) => {
            x.as_str().parse::<u64>().map_err(|_| "its `seed` is not a whole number 0 or more")?
        }
        Some(_) => return Err("its `seed` is not a whole number 0 or more".to_owned()),
    };
    let cell = get("cell").map_or(Some(16.0), number);
    let cell = cell.filter(|cell| (f64::from(CELLS.0)..=f64::from(CELLS.1)).contains(cell));
    let cell =
        cell.ok_or_else(|| format!("its `cell` is not a number of metres from {} to {}", CELLS.0, CELLS.1))?;
    let budget = get("budget").map_or(Some(f64::from(grown::BUDGET)), number).filter(|n| *n >= 1.0);
    let budget = budget.ok_or("its `budget` is not a number of triangles, 1 or more")?;
    let Some(DeValue::Array(list)) = get("kinds") else {
        return Err("it has no `kinds = [{ model = \"NAME.glb\", density = 1 }, ...]`".to_owned());
    };
    let mut kinds = Vec::new();
    for (at, item) in list.iter().enumerate() {
        let wrong = |what: &str| format!("its kind {} {what}", at + 1);
        let DeValue::Table(kind) = item.get_ref() else { return Err(wrong("is not a table")) };
        for key in kind.keys() {
            if !KIND_KEYS.contains(&key.get_ref().as_ref()) {
                return Err(wrong(&format!("has `{}`: a kind has {}", key.get_ref(), KIND_KEYS.join(", "))));
            }
        }
        let field = |key: &str| kind.get(key).map(|item| item.get_ref());
        let Some(DeValue::String(model)) = field("model") else {
            return Err(wrong("has no `model = \"NAME.glb\"`"));
        };
        let places = match field("places") {
            None => None,
            Some(DeValue::String(name)) => Some(name.to_string()),
            Some(_) => return Err(wrong("has a `places` that is not a file's name, \"NAME.places\"")),
        };
        if places.is_some() {
            if let Some(key) = kind.keys().find(|key| !PLACED_KEYS.contains(&key.get_ref().as_ref())) {
                return Err(wrong(&format!(
                    "has `{}` beside `places`: its file says where and how each stands, and it has {}",
                    key.get_ref(),
                    PLACED_KEYS.join(", ")
                )));
            }
        } else if ground.is_none() {
            return Err(wrong(
                "has no `places`, and the file no `ground = \"NAME.ground.toml\"` to place it over",
            ));
        }
        let one = |key: &str, default: f64, ok: &dyn Fn(f64) -> bool, said: &str| match field(key) {
            None => Ok(default),
            Some(value) => number(value)
                .filter(|n| ok(*n))
                .ok_or_else(|| wrong(&format!("has a `{key}` that is not {said}"))),
        };
        let pair = |key: &str, default: [f64; 2], ok: &dyn Fn(f64) -> bool, said: &str| match field(key) {
            None => Ok(default),
            Some(DeValue::Array(pair)) if pair.len() == 2 => {
                let both: Option<Vec<f64>> =
                    pair.iter().map(|item| number(item.get_ref()).filter(|n| ok(*n))).collect();
                both.filter(|both| both[0] <= both[1])
                    .map(|both| [both[0], both[1]])
                    .ok_or_else(|| wrong(&format!("has a `{key}` that is not [least, most], {said}")))
            }
            Some(_) => Err(wrong(&format!("has a `{key}` that is not [least, most], {said}"))),
        };
        let any = |_: f64| true;
        let above = |n: f64| n > 0.0;
        let share = |n: f64| (0.0..=1.0).contains(&n);
        let density = one(
            "density",
            1.0,
            &|n| (0.0..=10_000.0).contains(&n),
            "a number of places a hundred square metres, 0 to 10000",
        )?;
        let slope = pair("slope", [0.0, 90.0], &|n| (0.0..=90.0).contains(&n), "degrees from 0 to 90")?;
        let height = pair("height", [f64::MIN, f64::MAX], &any, "metres")?;
        let layers = match field("layers") {
            None => Vec::new(),
            Some(DeValue::Array(names)) => names
                .iter()
                .map(|name| match name.get_ref() {
                    DeValue::String(name) => Ok(name.to_string()),
                    _ => Err(wrong("has a `layers` that is not a list of the ground's layers' pictures")),
                })
                .collect::<Result<_, _>>()?,
            Some(_) => {
                return Err(wrong("has a `layers` that is not a list of the ground's layers' pictures"))
            }
        };
        let least = one("least", 0.5, &share, "a share from 0 to 1")?;
        let drift = one("drift", 0.0, &|n| n == 0.0 || (1.0..=1000.0).contains(&n), "metres from 1 to 1000")?;
        let sink = one("sink", 0.0, &any, "metres")?;
        let tilt = one("tilt", 0.0, &share, "a share from 0 to 1")?;
        let scale = pair("scale", [1.0, 1.0], &above, "sizes above 0")?;
        let tall = pair("tall", [1.0, 1.0], &above, "sizes above 0")?;
        let turn = pair("turn", [0.0, 360.0], &any, "degrees")?;
        let far = pair("far", [0.0, 0.0], &|n| n >= 0.0, "metres 0 or more")?;
        let flag = |key: &str, none: bool| match field(key) {
            None => Ok(none),
            Some(DeValue::Boolean(on)) => Ok(*on),
            Some(_) => Err(wrong(&format!("has a `{key}` that is not true or false"))),
        };
        let grown = flag("grown", false)?;
        // Cover is dense and low: it casts only where the file says so.
        let cast = flag("cast", !grown)?;
        let by = match field("by") {
            None => None,
            Some(DeValue::String(name)) => Some(name.to_string()),
            Some(_) => return Err(wrong("has a `by` that is not a picture's name, \"NAME.png\"")),
        };
        let band = pair("band", [0.0, 1.0], &share, "shares of its picture from 0 to 1")?;
        if by.is_none() && field("band").is_some() {
            return Err(wrong("has a `band` and no `by = \"NAME.png\"`, the picture it is a band of"));
        }
        let sizes = match field("sizes") {
            None => [0.0; 2],
            Some(DeValue::Array(two)) if two.len() == 2 => {
                let two = [0, 1].map(|at| number(two[at].get_ref()).unwrap_or(-1.0));
                let falls = two[0] <= 1.0 && two[0] >= two[1] && two[1] >= 0.0 && two[0] > 0.0;
                falls.then_some(two).ok_or_else(|| wrong(grown::NO_SIZES))?
            }
            Some(_) => return Err(wrong(grown::NO_SIZES)),
        };
        let growth = grown::Said {
            near: pair("near", [0.0, 0.0], &|n| n >= 0.0, "metres 0 or more")?,
            thin: one("thin", 0.6, &share, "a share from 0 to 1")?,
            blend: one("blend", 0.0, &share, "a share from 0 to 1")?,
            sizes,
            rows: one("rows", 0.0, &|n| n == 0.0 || (0.05..=100.0).contains(&n), "metres from 0.05 to 100")?,
        };
        if let Some(key) = grown::KEYS.iter().find(|key| !grown && field(key).is_some()) {
            return Err(wrong(&format!("has `{key}`, which only a kind with `grown = true` has")));
        }
        let far = if grown && field("far").is_none() { [30.0, 40.0] } else { far };
        if grown && field("impostor").is_some() {
            return Err(wrong("has an `impostor`, and a kind with `grown = true` has none: levels beside its model (`.lod1.glb`) are what it is far off"));
        }
        if grown && far[1] <= 0.0 {
            return Err(wrong("is grown with no `far = [start, end]`: how far from the eye it grows"));
        }
        let grown = grown.then_some(growth);
        let tint = match field("tint") {
            None => 0xff_ffff,
            Some(DeValue::Integer(x)) => u32::from_str_radix(&x.as_str().replace('_', ""), x.radix())
                .ok()
                .filter(|n| *n <= 0xff_ffff)
                .ok_or_else(|| wrong("has a `tint` that is not a colour, 0xRRGGBB"))?,
            Some(_) => return Err(wrong("has a `tint` that is not a colour, 0xRRGGBB")),
        };
        let sway = one("sway", 0.0, &|n| (0.0..=4.0).contains(&n), "a number from 0 to 4")?;
        let material = match field("material") {
            None => String::new(),
            Some(DeValue::String(name)) => name.to_string(),
            Some(_) => return Err(wrong("has a `material` that is not a material's name")),
        };
        let p = match field("p") {
            None => [0.0; 4],
            Some(DeValue::Array(four)) if four.len() == 4 => {
                let all: Option<Vec<f64>> = four.iter().map(|item| number(item.get_ref())).collect();
                let all = all.ok_or_else(|| wrong("has a `p` that is not four numbers"))?;
                std::array::from_fn(|at| all[at] as f32)
            }
            Some(_) => return Err(wrong("has a `p` that is not four numbers")),
        };
        let part = |n: f64| (0.0..=1.0).contains(&n);
        let impostor = field("impostor")
            .map(|_| one("impostor", 0.0, &part, "a part of the picture's height from 0 to 1"));
        let impostor = impostor.transpose()?.map(|size| size as f32);
        let writes_depth = match field("depth") {
            None => false,
            Some(DeValue::String(how)) if how.as_ref() == "write" => true,
            Some(_) => return Err(wrong("has a `depth` that is not \"write\"")),
        };
        let model = model.to_string();
        // A kind with its places draws none by density.
        let density = if places.is_some() { 0.0 } else { density };
        kinds.push(Said {
            model,
            places,
            density,
            slope,
            height,
            layers,
            least,
            drift,
            by,
            band,
            grown,
            sink,
            tilt,
            scale,
            tall,
            turn,
            far,
            cast,
            tint,
            sway,
            material,
            p,
            impostor,
            writes_depth,
        });
    }
    if kinds.iter().filter(|kind| kind.grown.is_some()).count() > grown::MOST {
        return Err(format!("it grows more than {} kinds", grown::MOST));
    }
    Ok(File { ground, seed, cell, kinds, budget })
}

/// A `.scatter.toml` cooked: its ground cooked from the files `beside` reads, then every
/// kind placed over it, cell by cell.
#[cfg(feature = "cook")]
pub(crate) fn cook(
    source: &[u8],
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    let file = read(source)?;
    let mut scatter =
        match file.ground.as_ref().filter(|_| file.kinds.iter().any(|kind| kind.places.is_none())) {
            Some(ground_name) => {
                let text = beside(ground_name)?;
                let names = crate::ground::layer_images(&text)?;
                let ground_beside = |name: &str| beside(&near(ground_name, name));
                let cooked = crate::ground::cook(&text, &ground_beside, 4)
                    .map_err(|reason| format!("its ground, {ground_name}: {reason}"))?;
                let ground = crate::Ground::from_bytes(&cooked)?;
                let mut layers = Vec::new();
                for said in &file.kinds {
                    let found: Option<Vec<usize>> =
                        said.layers.iter().map(|name| names.iter().position(|known| known == name)).collect();
                    layers.push(found.ok_or_else(|| {
                        format!(
                            "its kind {} names a layer its ground has not: it has {}",
                            said.model,
                            names.join(", ")
                        )
                    })?);
                }
                let mut pictures = Vec::new();
                for name in named(file.kinds.iter().map(|said| (&None, &said.by))) {
                    let picture = grown::picture(&beside(&name)?)
                        .map_err(|reason| format!("its picture, {name}: {reason}"))?;
                    pictures.push((name, picture));
                }
                let mut scatter = place(&ground, &file, &layers, &pictures);
                if file.kinds.iter().any(|said| said.grown.is_some()) {
                    grown::keep(&mut scatter, (&file, ground_name), &layers, pictures);
                }
                scatter
            }
            None => Scatter { cell: file.cell as f32, kinds: bare(&file), cover: Cover::default() },
        };
    for (kind, said) in scatter.kinds.iter_mut().zip(&file.kinds) {
        if let Some(name) = &said.places {
            kind.placed = places::read(&beside(name)?, file.cell)
                .map_err(|reason| format!("its places, {name}: {reason}"))?;
        }
    }
    if scatter.count() > MOST {
        return Err(format!("it places {} things, and a scatter places at most {MOST}", scatter.count()));
    }
    Ok(scatter.to_bytes())
}

/// The kinds of `file`, nothing placed yet.
#[cfg(feature = "cook")]
fn bare(file: &File) -> Vec<Kind> {
    let kind = |said: &Said| Kind {
        model: said.model.clone(),
        far: said.far.map(|n| n as f32),
        cast: said.cast,
        tint: said.tint,
        sway: said.sway as f32,
        material: said.material.clone(),
        p: said.p,
        impostor: said.impostor,
        writes_depth: said.writes_depth,
        dropped: [0; 4],
        placed: Vec::new(),
        grown: None,
    };
    file.kinds.iter().map(kind).collect()
}

/// Every kind of `file` placed over `ground`, each kind's `layers` by their places among
/// the ground's, with the `pictures` kinds stand by; a grown kind has no place.
#[cfg(feature = "cook")]
fn place(
    ground: &crate::Ground,
    file: &File,
    layers: &[Vec<usize>],
    pictures: &[(String, grown::Picture)],
) -> Scatter {
    let cell = file.cell;
    let (across, along) = (f64::from(ground.size[0]), f64::from(ground.size[1]));
    let (columns, rows) = ((across / cell).ceil() as u64, (along / cell).ceil() as u64);
    let mut kinds = bare(file);
    // The slope's bounds as how far up the normal points.
    let ups: Vec<[f64; 2]> = file
        .kinds
        .iter()
        .map(|said| [sin_cos(said.slope[1].to_radians()).1, sin_cos(said.slope[0].to_radians()).1])
        .collect();
    let by: Vec<Option<&grown::Picture>> = file
        .kinds
        .iter()
        .map(|said| pictures.iter().find(|(name, _)| said.by.as_ref() == Some(name)).map(|(_, p)| p))
        .collect();
    // Past `MOST` places nothing more is placed: the cook refuses it (one over says so),
    // with no more room taken than that.
    let mut total = 0usize;
    for row in 0..rows {
        for column in 0..columns {
            for (k, said) in file.kinds.iter().enumerate().filter(|(_, said)| said.grown.is_none()) {
                let mut draws = Draws::of(file.seed, k as u64, column, row);
                let wanted = said.density * cell * cell / 100.0;
                let count = wanted.floor() as u64 + u64::from(draws.next() < wanted.fract());
                for _ in 0..count {
                    // Every draw is made whether the place stands or not, so one kind's
                    // rules never move another place.
                    let [jx, jz, turn, size, tall, keep] = std::array::from_fn(|_| draws.next());
                    let x = -across / 2.0 + (column as f64 + jx) * cell;
                    let z = -along / 2.0 + (row as f64 + jz) * cell;
                    let kind = &mut kinds[k];
                    let Some((height, normal)) = ground.at(x as f32, z as f32) else {
                        kind.dropped[0] += 1;
                        continue;
                    };
                    let up = f64::from(normal[1]);
                    if up < ups[k][0] || up > ups[k][1] {
                        kind.dropped[1] += 1;
                        continue;
                    }
                    let y = f64::from(height);
                    if y < said.height[0] || y > said.height[1] {
                        kind.dropped[2] += 1;
                        continue;
                    }
                    if !layers[k].is_empty() {
                        let weights = ground.weights(x as f32, z as f32, height);
                        let weight: f64 = layers[k]
                            .iter()
                            .map(|at| f64::from(weights.get(*at).copied().unwrap_or(0.0)))
                            .sum();
                        // Thinned toward the edge of its layers: kept where the weight is
                        // over a number drawn from `least` to 1.
                        if weight < said.least + (1.0 - said.least) * keep * 0.999 {
                            kind.dropped[3] += 1;
                            continue;
                        }
                    }
                    // In its drifts alone: where a smooth noise of the kind's own is high,
                    // thinned toward a drift's edge by the number that thins its layers.
                    if said.drift > 0.0 {
                        let lot = (file.seed as u32).wrapping_mul(31).wrapping_add(k as u32);
                        let here = crate::ground::painted::noise(x / said.drift, z / said.drift, lot);
                        if here < 0.5 + 0.15 * keep {
                            kind.dropped[3] += 1;
                            continue;
                        }
                    }
                    // As thick as its picture says there.
                    if let Some(picture) = by[k] {
                        let value = picture.at(x / across + 0.5, z / along + 0.5);
                        if grown::by_picture(value, said.band) <= keep {
                            kind.dropped[3] += 1;
                            continue;
                        }
                    }
                    let size = said.scale[0] + (said.scale[1] - said.scale[0]) * size;
                    let tall = said.tall[0] + (said.tall[1] - said.tall[0]) * tall;
                    let yaw = (said.turn[0] + (said.turn[1] - said.turn[0]) * turn).to_radians();
                    let (sine, cosine) = sin_cos(yaw / 2.0);
                    let yaw = [0.0, sine, 0.0, cosine];
                    // Up turned toward the normal by the kind's share: the shortest turn
                    // from up to it, (up x n, 1 + up . n), mixed with none and made one long.
                    let n = normal.map(f64::from);
                    let lean = [n[2], 0.0, -n[0], 1.0 + n[1]];
                    let long = lean.iter().map(|c| c * c).sum::<f64>().sqrt();
                    let lean = std::array::from_fn::<f64, 4, _>(|c| {
                        let none = if c == 3 { 1.0 } else { 0.0 };
                        none * (1.0 - said.tilt) + lean[c] / long * said.tilt
                    });
                    let long = lean.iter().map(|c| c * c).sum::<f64>().sqrt();
                    let turned = times(lean.map(|c| c / long), yaw);
                    let sunk = said.sink * size * tall;
                    kind.placed.push(Placed {
                        at: [x as f32, (y - sunk) as f32, z as f32],
                        turn: turned.map(|c| c as f32),
                        scale: [size as f32, (size * tall) as f32, size as f32],
                    });
                    total += 1;
                    if total > MOST {
                        return Scatter { cell: cell as f32, kinds, cover: Cover::default() };
                    }
                }
            }
        }
    }
    Scatter { cell: cell as f32, kinds, cover: Cover::default() }
}

/// The turn `a` then `b` (x, y, z, w): b first, then a.
#[cfg(feature = "cook")]
fn times(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

/// The sine and cosine of `x` radians, by + - * / alone, so the same on every machine: `x`
/// taken to within a quarter turn of 0, then their series to the 15th power (off by less
/// than 1e-15 there).
pub fn sin_cos(x: f64) -> (f64, f64) {
    const QUARTER: f64 = std::f64::consts::FRAC_PI_2;
    let k = (x / QUARTER).round();
    let r = x - k * QUARTER;
    let r2 = r * r;
    let (mut sine, mut cosine, mut term_s, mut term_c) = (r, 1.0, r, 1.0);
    for n in 1..8 {
        let n = f64::from(n);
        term_s *= -r2 / ((2.0 * n) * (2.0 * n + 1.0));
        term_c *= -r2 / ((2.0 * n - 1.0) * (2.0 * n));
        sine += term_s;
        cosine += term_c;
    }
    match (k as i64).rem_euclid(4) {
        0 => (sine, cosine),
        1 => (cosine, -sine),
        2 => (-sine, -cosine),
        _ => (-cosine, sine),
    }
}

/// The numbers one cell's places of one kind are made from: a stream from a hash of the
/// seed, the kind and the cell (splitmix64).
#[cfg(feature = "cook")]
struct Draws(u64);

#[cfg(feature = "cook")]
impl Draws {
    fn of(seed: u64, kind: u64, column: u64, row: u64) -> Self {
        let mut draws = Self(seed);
        for part in [kind, column, row] {
            draws.0 ^= part;
            draws.0 = draws.word();
        }
        draws
    }

    fn word(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number from 0 up to 1.
    fn next(&mut self) -> f64 {
        (self.word() >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[cfg(all(test, feature = "cook"))]
mod tests;
