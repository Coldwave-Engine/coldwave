//! The camera file `frost film` reads (`--cameras shots.toml`): cameras, cuts, the
//! overlay and the sound, every key from [`KEYS`], every error at its line and column.
//! Reading needs no game; what needs the run (a thing's name, the run's end) is the
//! plan's (`plan.rs`).

use toml::de::{DeTable, DeValue};
use toml::Spanned;

use super::FilmError;

type Item<'a, 'i> = &'a Spanned<DeValue<'i>>;
type Table<'a, 'i> = &'a toml::de::DeTable<'i>;

/// Every key a camera file takes, by where it is written: what the reader refuses by and
/// what an error lists. `(table, keys)`.
pub const KEYS: [(&str, &[&str]); 9] = [
    ("file", &["camera", "cut", "overlay", "sound"]),
    ("camera", &["keys", "at", "look", "fov", "ortho", "roll", "near", "far", "follow", "orbit", "game"]),
    ("key", &["step", "at", "look", "turn", "fov", "ortho", "roll", "ease"]),
    ("follow", &["of", "back", "up", "side", "lag"]),
    ("orbit", &["around", "radius", "height", "from", "speed"]),
    ("place", &["of", "offset", "frame", "up", "lead"]),
    ("cut", &["camera", "steps", "rate", "hold", "seconds"]),
    ("overlay", &["letterbox", "fade"]),
    ("sound", &["game"]),
];

/// The ways a camera arrives at a key.
pub const EASES: [&str; 6] = ["smooth", "linear", "in", "out", "inout", "cut"];

/// What a camera file says: its cameras by name, its cuts in film order.
#[derive(Clone, Debug)]
pub struct Track {
    /// Every camera, by name (a table's keys are read in that order).
    pub cameras: Vec<Camera>,
    /// The edit, in film order: none, and each camera is its own film.
    pub cuts: Vec<Cut>,
    /// What is drawn over each finished frame.
    pub overlay: Overlay,
    /// The game's own sound's volume, 1 when left out.
    pub sound: f32,
}

impl Default for Track {
    fn default() -> Self {
        Self { cameras: Vec::new(), cuts: Vec::new(), overlay: Overlay::default(), sound: 1.0 }
    }
}

/// Where in a file something was written, for an error of the plan's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spot {
    /// The file as it was named.
    pub file: String,
    /// From 1.
    pub line: usize,
    /// From 1, in characters.
    pub column: usize,
}

/// A point: a place in the world, or a thing's (with an offset, in the world's axes or
/// the thing's own), a part of a second ahead along its path.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub of: Option<String>,
    /// The place, or the offset from the thing.
    pub at: [f64; 3],
    /// The offset turns with the thing.
    pub own: bool,
    /// Seconds ahead along the thing's path.
    pub lead: f64,
    pub spot: Spot,
}

/// One key of a camera's path.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub step: f64,
    pub at: Option<Point>,
    pub look: Option<Point>,
    pub turn: Option<[f64; 4]>,
    pub fov: Option<f64>,
    pub ortho: Option<f64>,
    pub roll: Option<f64>,
    pub ease: &'static str,
    pub spot: Spot,
}

/// Behind a thing's front, smoothed over its path.
#[derive(Clone, Debug, PartialEq)]
pub struct Follow {
    pub of: String,
    pub back: f64,
    pub up: f64,
    pub side: f64,
    /// Seconds, centred.
    pub lag: f64,
    pub spot: Spot,
}

/// Round a thing or a point.
#[derive(Clone, Debug, PartialEq)]
pub struct Orbit {
    pub around: Point,
    pub radius: f64,
    pub height: f64,
    /// Degrees, and degrees a second.
    pub from: f64,
    pub speed: f64,
}

/// One camera.
#[derive(Clone, Debug, PartialEq)]
pub struct Camera {
    /// Its name, `[camera.NAME]`.
    pub name: String,
    /// Where its table is written.
    pub spot: Spot,
    /// Its path, by step: empty for a camera that follows, circles or stands.
    pub keys: Vec<Key>,
    /// Where it is when its keys do not say.
    pub at: Option<Point>,
    /// What it looks at when its keys do not say.
    pub look: Option<Point>,
    /// The lens, when its keys do not say: degrees bottom to top, or world units with none.
    pub fov: Option<f64>,
    /// See `fov`.
    pub ortho: Option<f64>,
    /// Degrees about its line of sight.
    pub roll: f64,
    /// The nearest and farthest distances drawn, as `Eye`'s: None, the game camera's.
    pub near: Option<f64>,
    /// See `near`.
    pub far: Option<f64>,
    /// Behind a thing, when it follows one.
    pub follow: Option<Follow>,
    /// Round a thing or a point, when it circles.
    pub orbit: Option<Orbit>,
    /// The game's own camera and all it draws over it.
    pub game: bool,
    /// How many numbers its places have: 2 (a 2D game's), 3, or 0 with none.
    pub sides: usize,
}

/// One cut of the edit: a stretch of the run, or time held at a step.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    /// The camera's name.
    pub camera: String,
    /// What of the run it shows.
    pub run: CutRun,
    /// Where it is written.
    pub spot: Spot,
}

/// What of the run a cut shows.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(missing_docs)] // each variant says its fields
pub enum CutRun {
    /// Steps `from` to `to`, at `rate` steps of the run a step of film.
    Steps { from: f64, to: f64, rate: f64 },
    /// The run held at `step` for `seconds`; the camera goes on.
    Hold { step: f64, seconds: f64 },
}

/// What is drawn over the finished frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Overlay {
    /// Bars to this shape (width over height); 0: none.
    pub letterbox: f64,
    /// Seconds from black at the start.
    pub fade_in: f64,
    /// Seconds to black at the end.
    pub fade_out: f64,
}

/// Reads one camera file's `text`, named `file` in its errors, into `track` (several
/// files make one track: a camera named twice is an error naming both).
pub fn read(file: &str, text: &str, track: &mut Track) -> Result<(), FilmError> {
    let reader = Reader { file, text };
    let root = DeTable::parse(text).map_err(|error| {
        let at = error.span().map_or(0, |span| span.start);
        reader.error(at, format!("this is not TOML: {}", error.message().trim()))
    })?;
    let root = root.get_ref();
    reader.only(root, "file")?;
    if let Some(cameras) = find(root, "camera") {
        let DeValue::Table(cameras) = cameras.get_ref() else {
            return Err(reader.at(cameras, "`camera` is a table of cameras, each `[camera.NAME]`.".into()));
        };
        for (name, camera) in cameras.iter() {
            let spot = reader.spot(name.span().start);
            if let Some(why) = unfit(name.get_ref()) {
                return Err(reader.error(name.span().start, why));
            }
            if let Some(before) = track.cameras.iter().find(|before| before.name == *name.get_ref()) {
                return Err(reader.error(
                    name.span().start,
                    format!(
                        "camera `{}` is named twice: here and at {}:{}. Give one of them another name.",
                        name.get_ref(),
                        before.spot.file,
                        before.spot.line
                    ),
                ));
            }
            track.cameras.push(reader.camera(name.get_ref(), spot, camera)?);
        }
    }
    if let Some(cuts) = find(root, "cut") {
        let DeValue::Array(cuts) = cuts.get_ref() else {
            return Err(reader.at(cuts, "`cut` is a list of cuts, each `[[cut]]`.".into()));
        };
        for cut in cuts.iter() {
            track.cuts.push(reader.cut(cut)?);
        }
    }
    if let Some(overlay) = find(root, "overlay") {
        let table = reader.table(overlay, "overlay", "`[overlay]`, with `letterbox` and `fade`")?;
        reader.only(table, "overlay")?;
        if let Some(shape) = find(table, "letterbox") {
            track.overlay.letterbox =
                reader.number_in(shape, "letterbox", 0.5, 10.0, "a shape, wide over tall, like 2.39")?;
        }
        if let Some(fade) = find(table, "fade") {
            let fades = reader.table(fade, "fade", "`{ in = SECONDS, out = SECONDS }`")?;
            for (key, value) in fades.iter() {
                let seconds = reader.number_in(value, "fade", 0.0, 60.0, "seconds, 0 to 60")?;
                match key.get_ref().as_ref() {
                    "in" => track.overlay.fade_in = seconds,
                    "out" => track.overlay.fade_out = seconds,
                    other => {
                        return Err(reader.error(
                            key.span().start,
                            format!("`fade` takes `in` and `out`, and not `{other}`."),
                        ))
                    }
                }
            }
        }
    }
    if let Some(sound) = find(root, "sound") {
        let table = reader.table(sound, "sound", "`[sound]`, with `game = VOLUME`")?;
        reader.only(table, "sound")?;
        if let Some(volume) = find(table, "game") {
            track.sound =
                reader.number_in(volume, "game", 0.0, 4.0, "the game's sound's volume, 0 to 4")? as f32;
        }
    }
    Ok(())
}

/// Why `name` cannot be a camera's, or None. A camera's name is a file's name in the
/// output folder (`NAME.mp4`, `NAME/`), so it is a plain word; `film` is the edit's.
fn unfit(name: &str) -> Option<String> {
    let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if name.is_empty() || !plain || name.starts_with('-') {
        return Some(format!(
            "`{name}` cannot name a camera: a camera's name is a file's name, so it is letters, digits, `_` and `-` (not first)."
        ));
    }
    (name == "film").then(|| {
        "`film` cannot name a camera: it is the name of the film the cuts make (film.mp4). Give the camera another name.".to_owned()
    })
}

fn find<'a, 'i>(table: Table<'a, 'i>, key: &str) -> Option<Item<'a, 'i>> {
    table.iter().find(|(k, _)| k.get_ref() == key).map(|(_, value)| value)
}

/// What the camera file is read from, for errors at a line and a column.
struct Reader<'t> {
    file: &'t str,
    text: &'t str,
}

impl Reader<'_> {
    fn spot(&self, byte: usize) -> Spot {
        let before = &self.text[..byte.min(self.text.len())];
        let line = before.matches('\n').count() + 1;
        let column =
            before.rfind('\n').map_or(before.chars().count(), |at| before[at + 1..].chars().count()) + 1;
        Spot { file: self.file.to_owned(), line, column }
    }

    fn error(&self, byte: usize, said: String) -> FilmError {
        FilmError::Track { spot: self.spot(byte), said }
    }

    fn at(&self, item: Item<'_, '_>, said: String) -> FilmError {
        self.error(item.span().start, said)
    }

    /// Refuses a key the table `kind` of [`KEYS`] does not take, listing those it does.
    fn only(&self, table: Table<'_, '_>, kind: &str) -> Result<(), FilmError> {
        let (_, keys) = KEYS.iter().find(|(name, _)| *name == kind).expect("a kind of KEYS");
        for (key, _) in table.iter() {
            if !keys.contains(&key.get_ref().as_ref()) {
                let meant = frost_core::meant::did_you_mean(key.get_ref(), keys.iter().copied());
                let place = if kind == "file" { "a camera file".to_owned() } else { format!("a {kind}") };
                return Err(self.error(
                    key.span().start,
                    format!("`{}` is not a key of {place}.{meant} It takes {}.", key.get_ref(), listed(keys)),
                ));
            }
        }
        Ok(())
    }

    fn table<'a, 'i>(&self, item: Item<'a, 'i>, key: &str, shape: &str) -> Result<Table<'a, 'i>, FilmError> {
        match item.get_ref() {
            DeValue::Table(table) => Ok(table),
            _ => Err(self.at(item, format!("`{key}` is {shape}."))),
        }
    }

    fn number(&self, item: Item<'_, '_>) -> Option<f64> {
        let number = match item.get_ref() {
            DeValue::Float(x) => x.as_str().replace('_', "").parse::<f64>().ok(),
            DeValue::Integer(x) => {
                i64::from_str_radix(&x.as_str().replace('_', ""), x.radix()).ok().map(|x| x as f64)
            }
            _ => None,
        };
        number.filter(|number| number.is_finite())
    }

    fn number_in(
        &self,
        item: Item<'_, '_>,
        key: &str,
        least: f64,
        most: f64,
        what: &str,
    ) -> Result<f64, FilmError> {
        match self.number(item).filter(|n| (least..=most).contains(n)) {
            Some(number) => Ok(number),
            None => Err(self.at(item, format!("`{key}` is {what}."))),
        }
    }

    fn text<'a>(&self, item: Item<'a, '_>, key: &str, what: &str) -> Result<&'a str, FilmError> {
        item.get_ref().as_str().ok_or_else(|| self.at(item, format!("`{key}` is {what}.")))
    }

    /// `[x, y, z]`, or `[x, y]` in 2D: the numbers and how many.
    fn numbers(&self, item: Item<'_, '_>, key: &str, sides: &mut usize) -> Result<[f64; 3], FilmError> {
        let shape = "[x, y, z] in a 3D game, [x, y] in a 2D one";
        let list = match item.get_ref() {
            DeValue::Array(list) => list,
            _ => return Err(self.at(item, format!("`{key}` is {shape}."))),
        };
        let numbers: Option<Vec<f64>> = list.iter().map(|n| self.number(n)).collect();
        let numbers = numbers.filter(|n| n.len() == 2 || n.len() == 3);
        let Some(numbers) = numbers else { return Err(self.at(item, format!("`{key}` is {shape}."))) };
        if *sides != 0 && *sides != numbers.len() {
            return Err(self.at(item, format!("`{key}` has {} numbers, and this camera's other places {}: a camera is 3D ([x, y, z]) or 2D ([x, y]).", numbers.len(), sides)));
        }
        *sides = numbers.len();
        Ok([numbers[0], numbers[1], numbers.get(2).copied().unwrap_or(0.0)])
    }

    /// A point: `[x, y, z]`, a thing's name, or `{of, offset, frame, up, lead}`.
    fn point(&self, item: Item<'_, '_>, key: &str, sides: &mut usize) -> Result<Point, FilmError> {
        let spot = self.spot(item.span().start);
        match item.get_ref() {
            DeValue::String(name) => Ok(Point { of: Some(name.to_string()), at: [0.0; 3], own: false, lead: 0.0, spot }),
            DeValue::Array(_) => Ok(Point { of: None, at: self.numbers(item, key, sides)?, own: false, lead: 0.0, spot }),
            DeValue::Table(table) => {
                self.only(table, "place")?;
                let of = find(table, "of").ok_or_else(|| self.at(item, format!("`{key} = {{ ... }}` names the thing with `of = \"NAME\"`.")))?;
                let of = self.text(of, "of", "a thing's name, in quotes")?.to_owned();
                let mut at = [0.0; 3];
                if let Some(offset) = find(table, "offset") {
                    at = self.numbers(offset, "offset", sides)?;
                }
                if let Some(up) = find(table, "up") {
                    at[1] += self.number_in(up, "up", -1e6, 1e6, "a number of metres")?;
                }
                let own = match find(table, "frame") {
                    None => false,
                    Some(frame) => match self.text(frame, "frame", "\"world\" or \"thing\"")? {
                        "world" => false,
                        "thing" => true,
                        _ => return Err(self.at(frame, "`frame` is \"world\" (the offset in the world's axes) or \"thing\" (it turns with the thing).".into())),
                    },
                };
                let lead = match find(table, "lead") {
                    Some(lead) => self.number_in(lead, "lead", -60.0, 60.0, "seconds ahead along the thing's path, -60 to 60")?,
                    None => 0.0,
                };
                Ok(Point { of: Some(of), at, own, lead, spot })
            }
            _ => Err(self.at(item, format!("`{key}` is a place ([x, y, z]), a thing's name in quotes, or {{ of = \"NAME\", offset = [x, y, z] }}."))),
        }
    }

    fn lens(
        &self,
        table: Table<'_, '_>,
        item: Item<'_, '_>,
    ) -> Result<(Option<f64>, Option<f64>), FilmError> {
        let fov = find(table, "fov")
            .map(|fov| {
                self.number_in(
                    fov,
                    "fov",
                    1.0,
                    179.0,
                    "degrees from the bottom of the picture to its top, 1 to 179",
                )
            })
            .transpose()?;
        let ortho = find(table, "ortho")
            .map(|o| {
                self.number_in(
                    o,
                    "ortho",
                    1e-6,
                    1e9,
                    "how much of the world the picture shows from bottom to top, in world units, more than 0",
                )
            })
            .transpose()?;
        if fov.is_some() && ortho.is_some() {
            return Err(self.at(item, "`fov` and `ortho` are both given: a picture has perspective (fov) or none (ortho), so give one.".into()));
        }
        Ok((fov, ortho))
    }

    fn camera(&self, name: &str, spot: Spot, item: Item<'_, '_>) -> Result<Camera, FilmError> {
        let table = self.table(
            item,
            name,
            "a camera's table: `[camera.NAME]` with `keys`, `follow`, `orbit`, `at` or `game`",
        )?;
        self.only(table, "camera")?;
        let mut sides = 0;
        let (fov, ortho) = self.lens(table, item)?;
        let mut camera = Camera {
            name: name.to_owned(),
            spot,
            keys: Vec::new(),
            at: find(table, "at").map(|at| self.point(at, "at", &mut sides)).transpose()?,
            look: find(table, "look").map(|look| self.point(look, "look", &mut sides)).transpose()?,
            fov,
            ortho,
            roll: find(table, "roll")
                .map(|r| self.number_in(r, "roll", -360.0, 360.0, "degrees, -360 to 360"))
                .transpose()?
                .unwrap_or(0.0),
            near: find(table, "near")
                .map(|n| {
                    self.number_in(n, "near", 0.0001, 1e6, "the nearest distance drawn, 0.0001 to 1000000")
                })
                .transpose()?,
            far: find(table, "far")
                .map(|f| {
                    self.number_in(f, "far", 0.0, 1e9, "the farthest distance drawn, or 0 for no far end")
                })
                .transpose()?,
            follow: None,
            orbit: None,
            game: false,
            sides: 0,
        };
        if let Some(game) = find(table, "game") {
            camera.game = game.get_ref().as_bool().ok_or_else(|| {
                self.at(game, "`game` is true: the game's own camera, as a player saw it.".into())
            })?;
        }
        if let Some(follow) = find(table, "follow") {
            let spot = self.spot(follow.span().start);
            let follow = self.table(follow, "follow", "{ of = \"NAME\", back, up, side, lag }")?;
            self.only(follow, "follow")?;
            let Some(of) = find(follow, "of") else {
                return Err(FilmError::Track {
                    spot,
                    said: "`follow` names the thing with `of = \"NAME\"`.".into(),
                });
            };
            let of = self.text(of, "of", "a thing's name, in quotes")?.to_owned();
            let metres = |key: &str, otherwise: f64| {
                find(follow, key)
                    .map_or(Ok(otherwise), |n| self.number_in(n, key, -1e6, 1e6, "a number of metres"))
            };
            camera.follow = Some(Follow {
                of,
                back: metres("back", 6.0)?,
                up: metres("up", 2.0)?,
                side: metres("side", 0.0)?,
                lag: find(follow, "lag").map_or(Ok(0.0), |n| {
                    self.number_in(n, "lag", 0.0, 10.0, "seconds the camera is smoothed over, 0 to 10")
                })?,
                spot,
            });
        }
        if let Some(orbit) = find(table, "orbit") {
            let around_item = orbit;
            let orbit = self.table(orbit, "orbit", "{ around, radius, height, from, speed }")?;
            self.only(orbit, "orbit")?;
            let around = find(orbit, "around").ok_or_else(|| {
                self.at(
                    around_item,
                    "`orbit` says what it goes round with `around`: a thing's name or a place.".into(),
                )
            })?;
            let number = |key: &str, otherwise: f64| {
                find(orbit, key).map_or(Ok(otherwise), |n| self.number_in(n, key, -1e6, 1e6, "a number"))
            };
            camera.orbit = Some(Orbit {
                around: self.point(around, "around", &mut sides)?,
                radius: number("radius", 10.0)?,
                height: number("height", 3.0)?,
                from: number("from", 0.0)?,
                speed: number("speed", 10.0)?,
            });
        }
        if let Some(keys) = find(table, "keys") {
            let DeValue::Array(list) = keys.get_ref() else {
                return Err(self.at(
                    keys,
                    "`keys` is a list of keys, each `{ step = N, at = [x, y, z], look = ... }`.".into(),
                ));
            };
            for key in list.iter() {
                let next = self.key(key, &mut sides)?;
                if let Some(before) = camera.keys.last() {
                    if next.step <= before.step {
                        return Err(FilmError::Track { spot: next.spot, said: format!("this key is at step {}, and the key before it at step {}: a camera's keys rise strictly.", next.step, before.step) });
                    }
                }
                camera.keys.push(next);
            }
            if camera.keys.is_empty() {
                return Err(self.at(keys, "`keys` is empty: give a key, or leave `keys` out.".into()));
            }
        }
        let ways = [!camera.keys.is_empty(), camera.follow.is_some(), camera.orbit.is_some(), camera.game];
        if ways.iter().filter(|way| **way).count() > 1 {
            return Err(self.at(item, format!("camera `{name}` has more than one of `keys`, `follow`, `orbit` and `game`: a camera moves one way. Make another camera and cut to it.")));
        }
        if !ways.iter().any(|way| *way) && camera.at.is_none() {
            return Err(self.at(item, format!("camera `{name}` says nowhere to be: give it `keys`, `follow`, `orbit`, `at` or `game = true`.")));
        }
        if let Some(first) = camera.keys.first() {
            if first.at.is_none() && camera.at.is_none() {
                return Err(FilmError::Track {
                    spot: first.spot.clone(),
                    said: "the first key says where the camera is: give it `at`.".into(),
                });
            }
        }
        camera.sides = sides;
        Ok(camera)
    }

    fn key(&self, item: Item<'_, '_>, sides: &mut usize) -> Result<Key, FilmError> {
        let spot = self.spot(item.span().start);
        let table = self.table(item, "key", "{ step = N, at = [x, y, z], look = ... }")?;
        self.only(table, "key")?;
        let step = find(table, "step")
            .ok_or_else(|| self.at(item, "a key says its step of the run: `step = N`.".into()))?;
        let step = self.number_in(step, "step", 0.0, 1e9, "a step of the run, 0 or more")?;
        let look = find(table, "look").map(|look| self.point(look, "look", sides)).transpose()?;
        let turn = match find(table, "turn") {
            None => None,
            Some(turn) => {
                let numbers: Option<Vec<f64>> = match turn.get_ref() {
                    DeValue::Array(list) => list.iter().map(|n| self.number(n)).collect(),
                    _ => None,
                };
                let numbers = numbers.filter(|n| n.len() == 4).ok_or_else(|| {
                    self.at(
                        turn,
                        "`turn` is a quaternion [x, y, z, w], as a Transform's qx, qy, qz and qw.".into(),
                    )
                })?;
                let long = numbers.iter().map(|n| n * n).sum::<f64>().sqrt();
                if (long - 1.0).abs() > 0.01 {
                    return Err(self.at(turn, format!("`turn` is {long} long, and a turn is a quaternion one long (within a hundredth).")));
                }
                Some([numbers[0], numbers[1], numbers[2], numbers[3]])
            }
        };
        if look.is_some() && turn.is_some() {
            return Err(self.at(
                item,
                "`look` and `turn` are both given: the camera looks at a point or is turned, so give one."
                    .into(),
            ));
        }
        let (fov, ortho) = self.lens(table, item)?;
        let ease = match find(table, "ease") {
            None => "smooth",
            Some(ease) => {
                let said = self.text(ease, "ease", "how the camera arrives at this key, in quotes")?;
                EASES.iter().copied().find(|e| *e == said).ok_or_else(|| {
                    self.at(
                        ease,
                        format!(
                            "`ease = \"{said}\"` is not a way to arrive. It is one of {}.",
                            listed(&EASES)
                        ),
                    )
                })?
            }
        };
        Ok(Key {
            step,
            at: find(table, "at").map(|at| self.point(at, "at", sides)).transpose()?,
            look,
            turn,
            fov,
            ortho,
            roll: find(table, "roll")
                .map(|r| self.number_in(r, "roll", -360.0, 360.0, "degrees, -360 to 360"))
                .transpose()?,
            ease,
            spot,
        })
    }

    fn cut(&self, item: Item<'_, '_>) -> Result<Cut, FilmError> {
        let spot = self.spot(item.span().start);
        let table = self.table(item, "cut", "a cut, `[[cut]]` with `camera` and `steps` or `hold`")?;
        self.only(table, "cut")?;
        let camera = find(table, "camera")
            .ok_or_else(|| self.at(item, "a cut names its camera: `camera = \"NAME\"`.".into()))?;
        let camera = self.text(camera, "camera", "a camera's name, in quotes")?.to_owned();
        let run = match (find(table, "steps"), find(table, "hold")) {
            (Some(steps), None) => {
                let pair: Option<Vec<f64>> = match steps.get_ref() {
                    DeValue::Array(list) => list.iter().map(|n| self.number(n)).collect(),
                    _ => None,
                };
                let pair = pair.filter(|p| p.len() == 2 && p[0] >= 0.0 && p[1] > p[0]);
                let pair = pair.ok_or_else(|| self.at(steps, "`steps` is [FIRST, LAST]: two steps of the run, the second after the first.".into()))?;
                if find(table, "seconds").is_some() {
                    return Err(self.at(item, "`seconds` is how long a `hold` lasts; a cut of `steps` lasts as long as its steps at its `rate`.".into()));
                }
                let rate = find(table, "rate").map_or(Ok(1.0), |r| self.number_in(r, "rate", 0.01, 100.0, "steps of the run a step of film, 0.01 to 100 (0.25: slow motion)"))?;
                CutRun::Steps { from: pair[0], to: pair[1], rate }
            }
            (None, Some(hold)) => {
                let step = self.number_in(hold, "hold", 0.0, 1e9, "the step the run is held at")?;
                let seconds = find(table, "seconds").ok_or_else(|| self.at(item, "a `hold` says how long it lasts: `seconds = N`.".into()))?;
                if find(table, "rate").is_some() {
                    return Err(self.at(item, "a `hold` has no `rate`: the run stands still while the camera goes on.".into()));
                }
                CutRun::Hold { step, seconds: self.number_in(seconds, "seconds", 0.01, 3600.0, "seconds, more than 0")? }
            }
            _ => return Err(self.at(item, "a cut is `steps = [FIRST, LAST]` (a stretch of the run) or `hold = STEP` with `seconds` (time stopped), one of the two.".into())),
        };
        Ok(Cut { camera, run, spot })
    }
}

/// `a`, `b` and `c`, each in backticks.
fn listed(keys: &[&str]) -> String {
    let quoted: Vec<String> = keys.iter().map(|key| format!("`{key}`")).collect();
    match quoted.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}
