//! Reading a shape file's text into what it says: its parts in the order they are written,
//! its materials, bones and sockets, every name looked up, every number checked. Each
//! refusal names the line and says what to write (`E0610`, a name that is not there `E0611`,
//! more copies than a cook can ask `E0612`).

use toml::de::{DeString, DeTable, DeValue};
use toml::Spanned;

use super::{Bone, Op, Paint, Part, Repeat, Shape, Socket, Solid, V3};
use crate::{SHAPE_LINE, SHAPE_MAKES, SHAPE_NAMES};

/// The keys a shape file has at its top.
pub const KEYS: [&str; 6] = ["detail", "triangles", "part", "material", "bone", "socket"];
/// The solids: a part has exactly one of these keys, with its size.
pub const SOLIDS: [&str; 10] =
    ["box", "sphere", "capsule", "cylinder", "cone", "torus", "wedge", "lathe", "extrude", "tube"];
/// A part's other keys.
pub const PART_KEYS: [&str; 19] = [
    "at", "turn", "round", "op", "blend", "in", "mirror", "repeat", "bend", "twist", "taper", "shell",
    "color", "material", "fur", "bone", "height", "radius", "cap",
];
/// A material's keys.
pub const MATERIAL_KEYS: [&str; 4] = ["color", "rough", "metal", "glow"];
/// A bone's keys.
pub const BONE_KEYS: [&str; 3] = ["at", "parent", "mirror"];
/// A socket's keys.
pub const SOCKET_KEYS: [&str; 3] = ["at", "turn", "bone"];

/// The colour of a part that says none, under no material: a light grey.
const GREY: u32 = 0xb0_b0b0;
/// The triangles a shape that says no budget is thinned to.
const TRIANGLES: u32 = 4000;
/// The most solids of a shape, each copy one: a question of its field may ask them all.
const SOLIDS_ASKED: u32 = 4096;
/// The most parts one inside another, by `in`.
const DEEP: usize = 16;

type Item<'a> = Spanned<DeValue<'a>>;

/// One table of the file, read key by key, with the words an error calls it by.
struct Table<'a> {
    text: &'a str,
    table: &'a DeTable<'a>,
    /// "part \"band\"", as an error says it.
    what: String,
    line: usize,
}

/// The line of the byte `at` of `text`, counted from 1.
fn line_of(text: &str, at: usize) -> usize {
    text.as_bytes()[..at.min(text.len())].iter().filter(|byte| **byte == b'\n').count() + 1
}

fn refused(line: usize, problem: &str) -> String {
    format!("{SHAPE_LINE}{line}: {problem}")
}

fn number(value: &DeValue) -> Option<f64> {
    let parsed = match value {
        DeValue::Integer(x) => i64::from_str_radix(&x.as_str().replace('_', ""), x.radix()).ok()? as f64,
        DeValue::Float(x) => x.as_str().replace('_', "").parse::<f64>().ok()?,
        _ => return None,
    };
    // Past these no number is one a file means, and its square or a quotient of two is none.
    match parsed.abs() {
        size if size < 1e-30 => Some(0.0),
        size => (size <= 1e30).then_some(parsed),
    }
}

fn numbers<const N: usize>(value: &DeValue) -> Option<[f64; N]> {
    let DeValue::Array(list) = value else { return None };
    if list.len() != N {
        return None;
    }
    let mut out = [0.0; N];
    for (slot, item) in out.iter_mut().zip(list.iter()) {
        *slot = number(item.get_ref())?;
    }
    Some(out)
}

fn points<const N: usize>(value: &DeValue) -> Option<Vec<[f64; N]>> {
    let DeValue::Array(list) = value else { return None };
    list.iter().map(|item| numbers::<N>(item.get_ref())).collect()
}

impl<'a> Table<'a> {
    fn item(&self, key: &str) -> Option<&'a Item<'a>> {
        self.table.iter().find(|(name, _)| name.get_ref() == key).map(|(_, value)| value)
    }

    fn line(&self, key: &str) -> usize {
        self.item(key).map_or(self.line, |item| line_of(self.text, item.span().start))
    }

    /// The refusal of `key`: what it is and an example of it.
    fn wrong(&self, key: &str, is: &str, write: &str) -> String {
        refused(self.line(key), &format!("{}'s `{key}` is {is}. Write `{key} = {write}`", self.what))
    }

    fn get<T>(
        &self,
        key: &str,
        read: impl Fn(&'a DeValue<'a>) -> Option<T>,
        (is, write): (&str, &str),
    ) -> Result<Option<T>, String> {
        match self.item(key) {
            None => Ok(None),
            Some(item) => read(item.get_ref()).map(Some).ok_or_else(|| self.wrong(key, is, write)),
        }
    }

    fn metres(&self, key: &str, write: &str) -> Result<Option<f64>, String> {
        self.get(key, |value| number(value).filter(|n| *n >= 0.0), ("metres, 0 or more", write))
    }

    fn place(&self, key: &str) -> Result<Option<V3>, String> {
        self.get(key, numbers::<3>, ("a place in the model, [x, y, z] in metres", "[0, 0.5, 0]"))
    }

    fn turn(&self) -> Result<Option<V3>, String> {
        let said =
            ("degrees about its own x, y and z, as a scene's `turn`: y first, then x, then z", "[0, 90, 0]");
        self.get("turn", numbers::<3>, said)
    }

    fn name(&self, key: &str, of: &str) -> Result<Option<(String, usize)>, String> {
        let read = |value: &'a DeValue<'a>| match value {
            DeValue::String(name) => Some(name.to_string()),
            _ => None,
        };
        let said = (format!("the name of {of}, in quotes"), "\"NAME\"".to_owned());
        Ok(self.get(key, read, (&said.0, &said.1))?.map(|name| (name, self.line(key))))
    }

    fn colour(&self) -> Result<Option<[f64; 3]>, String> {
        let read = |value: &'a DeValue<'a>| match value {
            DeValue::Integer(x) => u32::from_str_radix(&x.as_str().replace('_', ""), x.radix())
                .ok()
                .filter(|colour| *colour <= 0xff_ffff),
            _ => None,
        };
        Ok(self.get("color", read, ("a colour as 0xRRGGBB", "0x8a5a2b"))?.map(linear))
    }

    /// Refuses a key that is none of `known`.
    fn only(&self, known: &[&str]) -> Result<(), String> {
        self.table.iter().try_for_each(|(key, _)| self.known(key, known))
    }

    fn known(&self, key: &Spanned<DeString>, known: &[&str]) -> Result<(), String> {
        let name: &str = key.get_ref();
        if known.contains(&name) {
            return Ok(());
        }
        let near = did_you_mean(name, known);
        let keys = known.join(", ");
        Err(refused(
            line_of(self.text, key.span().start),
            &format!("{} has `{name}`, which is not a key of it.{near} Its keys: {keys}", self.what),
        ))
    }
}

/// " Did you mean `X`?" for the nearest of `known` within two letters of `name`.
fn did_you_mean(name: &str, known: &[&str]) -> String {
    let distance = |a: &str, b: &str| {
        let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for (i, x) in a.iter().enumerate() {
            let mut last = row[0];
            row[0] = i + 1;
            for (j, y) in b.iter().enumerate() {
                let next = (last + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
                last = row[j + 1];
                row[j + 1] = next;
            }
        }
        row[b.len()]
    };
    let near = known.iter().map(|known| (distance(name, known), *known)).min();
    match near {
        Some((far, known)) if far <= 2 => format!(" Did you mean `{known}`?"),
        _ => String::new(),
    }
}

/// A colour's three bytes in linear light: the sRGB curve by + - * / alone (its power of
/// 2.4 is a square times the square of a fifth root, found by Newton's steps), so the same
/// bits on every machine.
fn linear(colour: u32) -> [f64; 3] {
    [16, 8, 0].map(|shift| {
        let c = f64::from((colour >> shift) & 0xff) / 255.0;
        if c <= 0.04045 {
            return c / 12.92;
        }
        let t = (c + 0.055) / 1.055;
        let mut root = 1.0f64;
        for _ in 0..40 {
            let fourth = root * root * root * root;
            root -= (fourth * root - t) / (5.0 * fourth);
        }
        t * t * root * root
    })
}

/// The name of the bone on the other side: `.l` and `.r`, `_l` and `_r`, `.L`, `_L`, or
/// `left` and `right` in it, swapped. None for a name that says no side.
pub(super) fn twin(name: &str) -> Option<String> {
    for (a, b) in [(".l", ".r"), ("_l", "_r"), (".L", ".R"), ("_L", "_R")] {
        for (from, to) in [(a, b), (b, a)] {
            if let Some(stem) = name.strip_suffix(from) {
                return Some(format!("{stem}{to}"));
            }
        }
    }
    for (a, b) in [("left", "right"), ("Left", "Right"), ("LEFT", "RIGHT")] {
        for (from, to) in [(a, b), (b, a)] {
            if name.contains(from) {
                return Some(name.replacen(from, to, 1));
            }
        }
    }
    None
}

/// Which of x, y and z a text names, each once: "x", "xz".
fn axes(value: &DeValue) -> Option<[bool; 3]> {
    let DeValue::String(text) = value else { return None };
    let mut out = [false; 3];
    for letter in text.chars() {
        let at = "xyz".find(letter)?;
        if out[at] {
            return None;
        }
        out[at] = true;
    }
    out.contains(&true).then_some(out)
}

/// The table of `item` when it is written as a header or a dotted key, not as `{ ... }`.
fn dotted<'a>(text: &str, item: &'a Item<'a>) -> Option<&'a DeTable<'a>> {
    match item.get_ref() {
        DeValue::Table(table) if !text[item.span().start..].starts_with('{') => Some(table),
        _ => None,
    }
}

/// The things of a kind in the order they are written, each with where its name starts.
type Things<'a> = Vec<(usize, String, Table<'a>)>;

/// Into `found`, the `kind` called `name` that `table` is and the ones named with a dot after
/// it: `[bone.leg.l]` is the bone "leg.l", whether there is a bone "leg" or not. One of `keys`
/// is the thing's own (`[part.wheel.repeat]`), and a table of nothing of its own is no thing.
fn things<'a>(
    (text, kind, keys): (&'a str, &str, &[&str]),
    (start, name): (usize, String),
    table: &'a DeTable<'a>,
    found: &mut Things<'a>,
) -> Result<(), String> {
    let thing = Table { text, table, what: format!("{kind} \"{name}\""), line: line_of(text, start) };
    let mut own = table.is_empty();
    for (key, item) in table.iter() {
        match dotted(text, item) {
            Some(inner) if !keys.contains(&&**key.get_ref()) => {
                let named = (key.span().start, format!("{name}.{}", key.get_ref()));
                things((text, kind, keys), named, inner, found)?;
            }
            _ => {
                thing.known(key, keys)?;
                own = true;
            }
        }
    }
    if own {
        found.push((start, name, thing));
    }
    Ok(())
}

/// The things under `kind` at the file's top (`[part.NAME]`, a name with a dot in it in
/// quotes or not), each with its name and with none but `keys` of its own.
fn tables<'a>(
    text: &'a str,
    top: &'a DeTable<'a>,
    kind: &str,
    keys: &[&str],
) -> Result<Vec<(String, Table<'a>)>, String> {
    let Some((_, item)) = top.iter().find(|(name, _)| name.get_ref() == kind) else {
        return Ok(Vec::new());
    };
    let DeValue::Table(named) = item.get_ref() else {
        let problem =
            format!("`{kind}` is not a table. Write each as `[{kind}.NAME]` with its keys under it");
        return Err(refused(line_of(text, item.span().start), &problem));
    };
    let mut found = Things::new();
    for (key, item) in named.iter() {
        let (start, name) = (key.span().start, key.get_ref());
        let DeValue::Table(table) = item.get_ref() else {
            let problem =
                format!("`{kind}.{name}` is not a table. Write `[{kind}.{name}]` with its keys under it");
            return Err(refused(line_of(text, start), &problem));
        };
        things((text, kind, keys), (start, name.to_string()), table, &mut found)?;
    }
    found.sort_by_key(|(start, ..)| *start);
    for (at, (_, name, thing)) in found.iter().enumerate() {
        if found[..at].iter().any(|(_, before, _)| before == name) {
            let problem = format!("there are two {kind}s called \"{name}\": `[{kind}.\"{name}\"]` and `[{kind}.{name}]` are one name. Name one of them otherwise");
            return Err(refused(thing.line, &problem));
        }
    }
    Ok(found.into_iter().map(|(_, name, thing)| (name, thing)).collect())
}

/// A part's solid, from the one of [`SOLIDS`] it has.
fn solid(table: &Table) -> Result<Solid, String> {
    let has: Vec<&str> = SOLIDS.iter().copied().filter(|key| table.item(key).is_some()).collect();
    let [key] = has[..] else {
        let problem = match has.len() {
            0 => format!(
                "{} has no solid. Give it one of {}: `box = [0.4, 0.3, 0.2]`",
                table.what,
                SOLIDS.join(", ")
            ),
            _ => format!(
                "{} has {} solids ({}), and a part is one. Make each a part of its own, the second `in` the first",
                table.what,
                has.len(),
                has.join(", ")
            ),
        };
        return Err(refused(table.line, &problem));
    };
    let above = |n: &f64| *n > 0.0;
    let sizes3 = |value: &DeValue| numbers::<3>(value).filter(|sizes| sizes.iter().all(above));
    let sizes2 = |value: &DeValue| numbers::<2>(value).filter(|sizes| sizes.iter().all(above));
    let half = |sizes: V3| sizes.map(|size| size / 2.0);
    let got = |read: Option<Solid>, is: &str, write: &str| read.ok_or_else(|| table.wrong(key, is, write));
    let value = table.item(key).expect("found above").get_ref();
    for (other, of) in [("height", "extrude"), ("radius", "tube"), ("cap", "tube")] {
        if key != of && table.item(other).is_some() {
            return Err(refused(
                table.line(other),
                &format!(
                    "{} has `{other}`, which only `{of}` reads: a {key}'s size is all in `{key}`",
                    table.what
                ),
            ));
        }
    }
    if !["box", "cylinder", "cone", "wedge", "extrude"].contains(&key) && table.item("round").is_some() {
        return Err(refused(
            table.line("round"),
            &format!(
                "{} has `round`, and a {key} has no edge to round: `round` is for box, cylinder, cone, wedge and extrude. Take `round` out",
                table.what
            ),
        ));
    }
    match key {
        "box" => got(
            sizes3(value).map(|sizes| Solid::Box { half: half(sizes) }),
            "its size, [x, y, z] in metres, each above 0",
            "[0.4, 0.3, 0.2]",
        ),
        "wedge" => got(
            sizes3(value).map(|sizes| Solid::Wedge { half: half(sizes) }),
            "its size, [x, y, z] in metres, each above 0 (a ramp: full height at -z, none at +z)",
            "[0.4, 0.3, 0.6]",
        ),
        "sphere" => got(
            number(value)
                .filter(above)
                .map(|r| [r; 3])
                .or_else(|| sizes3(value))
                .map(|radii| Solid::Sphere { radii }),
            "its radius in metres, or [rx, ry, rz] for an egg, each above 0",
            "0.2",
        ),
        "capsule" => got(
            sizes2(value)
                .filter(|[r, h]| *h >= 2.0 * r)
                .map(|[radius, height]| Solid::Capsule { radius, half: height / 2.0 - radius }),
            "[radius, height] in metres along its y, the height tip to tip and at least twice the radius",
            "[0.1, 0.5]",
        ),
        "cylinder" => got(
            sizes2(value).map(|[radius, height]| Solid::Cylinder { radius, half: height / 2.0 }),
            "[radius, height] in metres along its y, each above 0",
            "[0.2, 0.5]",
        ),
        "cone" => got(
            numbers::<3>(value)
                .filter(|[bottom, top, height]| {
                    *bottom >= 0.0 && *top >= 0.0 && bottom + top > 0.0 && *height > 0.0
                })
                .map(|[bottom, top, height]| Solid::Cone { bottom, top, half: height / 2.0 }),
            "[bottom radius, top radius, height] in metres along its y (a top of 0 is a point)",
            "[0.2, 0, 0.4]",
        ),
        "torus" => got(
            sizes2(value)
                .filter(|[major, minor]| minor < major)
                .map(|[major, minor]| Solid::Torus { major, minor }),
            "[ring radius, tube radius] in metres, lying flat about its y, the tube the thinner",
            "[0.3, 0.05]",
        ),
        "lathe" => got(
            points::<2>(value)
                .filter(|profile| profile.len() >= 3 && profile.iter().all(|[r, _]| *r >= 0.0))
                .map(|profile| Solid::Lathe { profile }),
            "a closed outline of three or more [radius, y] points, turned about its y; no radius below 0",
            "[[0, 0], [0.2, 0], [0.1, 0.4], [0, 0.4]]",
        ),
        "extrude" => {
            let height = table.metres("height", "0.1")?.filter(above).ok_or_else(|| {
                refused(
                    table.line,
                    &format!("{} is an `extrude` with no `height`: how far the outline is pulled along its y. Write `height = 0.1`", table.what),
                )
            })?;
            got(
                points::<2>(value)
                    .filter(|outline| outline.len() >= 3)
                    .map(|outline| Solid::Extrude { outline, half: height / 2.0 }),
                "a closed outline of three or more [x, z] points, pulled along its y by `height`",
                "[[0, 0], [0.3, 0], [0, 0.2]]",
            )
        }
        _ => {
            let said = ("its radius in metres, or [start, end] for one that thins", "0.05");
            let read =
                |value: &DeValue| number(value).filter(above).map(|r| [r; 2]).or_else(|| sizes2(value));
            let radii = table.get("radius", read, said)?.ok_or_else(|| {
                refused(
                    table.line,
                    &format!("{} is a `tube` with no `radius`. Write `radius = 0.05`", table.what),
                )
            })?;
            let flat = match table.item("cap").map(Spanned::get_ref) {
                None => false,
                Some(DeValue::String(cap)) if cap == "round" => false,
                Some(DeValue::String(cap)) if cap == "flat" => true,
                Some(_) => {
                    return Err(table.wrong("cap", "how a tube ends, \"round\" or \"flat\"", "\"flat\""))
                }
            };
            got(
                points::<3>(value)
                    .filter(|points| points.len() >= 2)
                    .map(|points| Solid::Tube { points: thinning(points, radii), flat }),
                "the two or more [x, y, z] points it runs along",
                "[[0, 0, 0], [0, 0.3, 0.1], [0, 0.5, 0.4]]",
            )
        }
    }
}

/// The points of a tube, each with its radius: from the first to the last evenly along it.
fn thinning(points: Vec<V3>, [start, end]: [f64; 2]) -> Vec<(V3, f64)> {
    let mut along = vec![0.0];
    for ab in points.windows(2) {
        let way = super::sub(ab[1], ab[0]);
        along.push(along[along.len() - 1] + super::dot(way, way).sqrt());
    }
    let whole = along[along.len() - 1].max(1e-9);
    points
        .into_iter()
        .zip(along)
        .map(|(point, along)| (point, start + (end - start) * along / whole))
        .collect()
}

/// What is to be looked up once every table is read: a part's `in`, `material` and
/// `bone`, each with the line that says it; and its `fur`, which may be that of what it is in.
#[derive(Default)]
struct Named {
    inside: Option<(String, usize)>,
    material: Option<(String, usize)>,
    bone: Option<(String, usize)>,
    fur: Option<f64>,
}

fn part(table: &Table, name: &str) -> Result<(Part, Named, Option<[f64; 3]>), String> {
    let solid = solid(table)?;
    let op = match table.item("op").map(Spanned::get_ref) {
        None => Op::Union,
        Some(DeValue::String(op)) if op == "union" => Op::Union,
        Some(DeValue::String(op)) if op == "cut" => Op::Cut,
        Some(DeValue::String(op)) if op == "intersect" => Op::Intersect,
        Some(_) => return Err(table.wrong(
            "op",
            "how the part joins what is written before it: \"union\" (left out), \"cut\" or \"intersect\"",
            "\"cut\"",
        )),
    };
    let rate = |key: &str| {
        table
            .get(key, number, ("degrees a metre along the part's own y", "45"))
            .map(|rate| rate.unwrap_or(0.0))
    };
    let bend = rate("bend")?;
    let around = solid.bounds();
    let tall = around.high[1] - around.low[1];
    if bend.abs() * tall > 360.0 {
        let most = (36_000.0 / tall).floor().copysign(bend) / 100.0;
        return Err(refused(
            table.line("bend"),
            &format!("{} is {tall} m along its y, and its `bend` turns it {} degrees over them: past a whole turn it runs through itself. Write `bend = {most}`, or one nearer 0", table.what, (bend * tall).abs()),
        ));
    }
    let repeat = match table.item("repeat").map(Spanned::get_ref) {
        None => None,
        Some(DeValue::Table(said)) => {
            let inner = Table {
                text: table.text,
                table: said,
                what: format!("{}'s `repeat`", table.what),
                line: table.line("repeat"),
            };
            inner.only(&["count", "step", "around", "centre"])?;
            let count = inner
                .get(
                    "count",
                    |v| number(v).filter(|n| n.fract() == 0.0 && (2.0..=64.0).contains(n)),
                    ("how many, a whole number from 2 to 64", "4"),
                )?
                .ok_or_else(|| inner.wrong("count", "missing: how many, a whole number from 2 to 64", "4"))?
                as u32;
            let step = inner.get(
                "step",
                numbers::<3>,
                ("the way from each to the next, [x, y, z] in metres", "[0.2, 0, 0]"),
            )?;
            let around = inner.get(
                "around",
                |v| axes(v).filter(|axes| axes.iter().filter(|on| **on).count() == 1),
                ("the model's axis the copies go round, \"x\", \"y\" or \"z\"", "\"y\""),
            )?;
            let centre = inner.place("centre")?;
            match (step, around) {
                (Some(step), None) if centre.is_none() => Some(Repeat::Line { count, step }),
                (None, Some(around)) => Some(Repeat::Ring {
                    count,
                    axis: around.iter().position(|on| *on).expect("one axis"),
                    centre: centre.unwrap_or([0.0; 3]),
                }),
                _ => {
                    return Err(refused(
                        inner.line,
                        &format!("{} is a line (`count` and `step`) or a ring (`count` and `around`, with a `centre` when not the origin), not both. Write `repeat = {{ count = 4, around = \"y\" }}`", inner.what),
                    ))
                }
            }
        }
        Some(_) => {
            return Err(table.wrong(
                "repeat",
                "a table: copies in a line or a ring",
                "{ count = 4, step = [0.2, 0, 0] }",
            ))
        }
    };
    let taper = table
        .get(
            "taper",
            |v| number(v).filter(|n| (0.05..=20.0).contains(n)),
            ("how wide its top (+y) is beside its bottom, 0.05 to 20", "0.5"),
        )?
        .unwrap_or(1.0);
    let named = Named {
        inside: table.name("in", "the part it is a piece of")?,
        material: table.name("material", "a material of this file")?,
        bone: table.name("bone", "a bone of this file")?,
        fur: table.get(
            "fur",
            |v| number(v).filter(|n| (0.0..=1.0).contains(n)),
            ("how long a `Fur`'s hair grows on it, from 0 (none) to 1", "0.5"),
        )?,
    };
    let part = Part {
        name: name.to_owned(),
        line: table.line,
        solid,
        at: table.place("at")?.unwrap_or([0.0; 3]),
        turn: super::turned(table.turn()?.unwrap_or([0.0; 3])),
        round: table.metres("round", "0.02")?.unwrap_or(0.0),
        taper,
        twist: rate("twist")?,
        bend,
        shell: table.metres("shell", "0.02")?.unwrap_or(0.0),
        op,
        blend: table.metres("blend", "0.05")?.unwrap_or(0.0),
        inside: None,
        children: Vec::new(),
        mirror: table
            .get("mirror", axes, ("the model's axes it is copied across, \"x\", \"z\" or \"xz\"", "\"x\""))?
            .unwrap_or([false; 3]),
        repeat,
        paint: 0,
        painted: table.item("color").is_some() || named.material.is_some(),
        bone: None,
        other: None,
    };
    Ok((part, named, table.colour()?))
}

/// What the text of a shape file says.
pub(super) fn read(source: &[u8]) -> Result<Shape, String> {
    let text = std::str::from_utf8(source).map_err(|_| refused(1, "the file is not UTF-8 text"))?;
    let top = DeTable::parse(text).map_err(|error| {
        let line = error.span().map_or(1, |span| line_of(text, span.start));
        refused(line, &format!("it is not TOML: {}", error.message()))
    })?;
    let top = top.get_ref();
    let whole = Table { text, table: top, what: "a shape".to_owned(), line: 1 };
    whole.only(&KEYS)?;
    let detail = whole.get(
        "detail",
        |v| number(v).filter(|n| (0.001..=super::contour::COARSEST).contains(n)),
        ("the size of the smallest thing kept, in metres, 0.001 to 10", "0.02"),
    )?;
    let triangles = whole
        .get(
            "triangles",
            |v| number(v).filter(|n| n.fract() == 0.0 && (4.0..=200_000.0).contains(n)),
            ("the triangles the model is thinned to, a whole number from 4 to 200000", "1500"),
        )?
        .map_or(TRIANGLES, |most| most as u32);

    // Materials: each a slot of the model; the first slot is the plain one of parts that
    // name none.
    let mut slots = vec![super::Slot {
        name: "shape".to_owned(),
        colour: linear(GREY),
        rough: 0.8,
        metal: 0.0,
        glow: 0.0,
    }];
    for (name, table) in tables(text, top, "material", &MATERIAL_KEYS)? {
        let share = |key: &str, default: f64| {
            table
                .get(key, |v| number(v).filter(|n| (0.0..=1.0).contains(n)), ("a share from 0 to 1", "0.5"))
                .map(|share| share.unwrap_or(default))
        };
        let glow = table.metres("glow", "2.0")?.unwrap_or(0.0);
        slots.push(super::Slot {
            name,
            colour: table.colour()?.unwrap_or([1.0; 3]),
            rough: share("rough", 0.8)?,
            metal: share("metal", 0.0)?,
            glow,
        });
    }

    // Bones, each mirrored one followed by its twin.
    let mut bones: Vec<Bone> = Vec::new();
    let mut parents: Vec<Option<(String, usize)>> = Vec::new();
    let mut mirrored: Vec<[bool; 3]> = Vec::new();
    for (name, table) in tables(text, top, "bone", &BONE_KEYS)? {
        let line = table.line;
        let at = table.place("at")?.ok_or_else(|| {
            refused(
                line,
                &format!(
                    "{} has no `at`: where the joint is, [x, y, z] in metres. Write `at = [0, 0.5, 0]`",
                    table.what
                ),
            )
        })?;
        let mirror = table
            .get(
                "mirror",
                |v| axes(v).filter(|axes| *axes == [true, false, false]),
                ("\"x\": a bone has its twin on the model's other side", "\"x\""),
            )?
            .is_some();
        let parent = table.name("parent", "the bone it hangs from")?;
        let mut both = vec![(name.clone(), at)];
        if mirror {
            let other = twin(&name).ok_or_else(|| {
                refused(table.line("mirror"), &format!("{} is mirrored, and its name says no side to swap. Name it with `.l` or `.r`, `_l` or `_r`, or `left` or `right` in it: \"{name}.l\"", table.what))
            })?;
            both.push((other, [-at[0], at[1], at[2]]));
        }
        for (at, (name, place)) in both.into_iter().enumerate() {
            if bones.iter().any(|bone| bone.name == name) {
                return Err(refused(line, &format!("there are two bones called \"{name}\" (a mirrored bone makes its twin). Name one of them otherwise")));
            }
            bones.push(Bone { name, parent: None, at: place });
            parents.push(parent.clone());
            mirrored.push([at == 1, false, false]);
        }
    }
    for at in 0..bones.len() {
        let Some((parent, line)) = &parents[at] else { continue };
        // A twin hangs from its parent's twin where the parent has one.
        let wanted = match mirrored[at][0] {
            true => twin(parent)
                .filter(|other| bones.iter().any(|bone| bone.name == *other))
                .unwrap_or(parent.clone()),
            false => parent.clone(),
        };
        let found = bones.iter().position(|bone| bone.name == wanted);
        bones[at].parent =
            Some(found.ok_or_else(|| {
                missing(*line, "bone", parent, bones.iter().map(|bone| bone.name.as_str()))
            })?);
    }
    for start in 0..bones.len() {
        let (mut at, mut steps) = (start, 0);
        while let Some(up) = bones[at].parent {
            (at, steps) = (up, steps + 1);
            if steps > bones.len() {
                return Err(refused(1, &format!("bone \"{}\" hangs from itself by way of its parents. Give one bone of the ring no `parent`", bones[start].name)));
            }
        }
    }

    // Parts, in the order written.
    let mut parts: Vec<Part> = Vec::new();
    let mut named: Vec<Named> = Vec::new();
    let mut colours: Vec<Option<[f64; 3]>> = Vec::new();
    let keys: Vec<&str> = SOLIDS.iter().chain(&PART_KEYS).copied().collect();
    for (name, table) in tables(text, top, "part", &keys)? {
        let (part, names, colour) = part(&table, &name)?;
        parts.push(part);
        named.push(names);
        colours.push(colour);
    }
    if parts.is_empty() {
        return Err(refused(
            1,
            "a shape has no part. Write one: `[part.body]` and under it `box = [0.4, 0.3, 0.2]`",
        ));
    }
    let mut paints: Vec<Paint> = Vec::new();
    for at in 0..parts.len() {
        let names = &named[at];
        if let Some((inside, line)) = &names.inside {
            let found = parts[..at].iter().position(|part| part.name == *inside).ok_or_else(|| {
                match parts.iter().any(|part| part.name == *inside) {
                    true => refused(*line, &format!("part \"{}\" is `in` \"{inside}\", which is written after it. Write part \"{inside}\" first", parts[at].name)),
                    false => missing(*line, "part", inside, parts.iter().map(|part| part.name.as_str())),
                }
            })?;
            parts[at].inside = Some(found);
            parts[found].children.push(at);
        }
        let above = parts[at].inside;
        let slot = match &names.material {
            // The first slot is no material of the file, whatever the file calls its own.
            Some((material, line)) => {
                let found = slots[1..].iter().position(|slot| slot.name == *material);
                let known = slots[1..].iter().map(|slot| slot.name.as_str());
                1 + found.ok_or_else(|| missing(*line, "material", material, known))?
            }
            // A piece with nothing said of its own is painted as what it is a piece of.
            None => match (above, colours[at]) {
                (Some(above), None) => paints[parts[above].paint].slot,
                _ => 0,
            },
        };
        let colour = match (colours[at], &names.material, above) {
            (Some(colour), ..) => colour,
            (None, None, Some(above)) => paints[parts[above].paint].colour,
            _ => slots[slot].colour,
        };
        let fur = names.fur.unwrap_or(above.map_or(1.0, |above| paints[parts[above].paint].fur));
        let paint = Paint { slot, colour, fur };
        parts[at].paint = paints.iter().position(|known| *known == paint).unwrap_or_else(|| {
            paints.push(paint);
            paints.len() - 1
        });
        let bone = match &names.bone {
            Some((bone, line)) => {
                Some(bones.iter().position(|known| known.name == *bone).ok_or_else(|| {
                    missing(*line, "bone", bone, bones.iter().map(|bone| bone.name.as_str()))
                })?)
            }
            None => above.and_then(|above| parts[above].bone).or((!bones.is_empty()).then_some(0)),
        };
        parts[at].bone = bone;
        // Its copy across x is bent by the bone's twin, where there is one.
        parts[at].other = bone.map(|bone| {
            let other = twin(&bones[bone].name);
            other.and_then(|other| bones.iter().position(|known| known.name == other)).unwrap_or(bone)
        });
        if above.is_none() && at == 0 && parts[at].op != Op::Union {
            return Err(refused(parts[at].line, &format!("part \"{}\" is the first and has an `op`: there is nothing before it to cut or to keep. Write the solid part first", parts[at].name)));
        }
    }
    if let Some(cut) = parts.iter().find(|part| {
        part.op != Op::Union
            && part.inside.is_none()
            && !parts.iter().any(|other| other.inside.is_none() && other.op == Op::Union)
    }) {
        return Err(refused(cut.line, &format!("part \"{}\" cuts, and no part is solid", cut.name)));
    }
    askable(&parts)?;

    let mut sockets = Vec::new();
    for (name, table) in tables(text, top, "socket", &SOCKET_KEYS)? {
        let line = table.line;
        let at = table.place("at")?.ok_or_else(|| {
            refused(
                line,
                &format!(
                    "{} has no `at`: where a held thing sits, [x, y, z] in metres. Write `at = [0, 0.5, 0]`",
                    table.what
                ),
            )
        })?;
        let bone = match table.name("bone", "the bone it rides")? {
            Some((bone, line)) => {
                Some(bones.iter().position(|known| known.name == bone).ok_or_else(|| {
                    missing(line, "bone", &bone, bones.iter().map(|bone| bone.name.as_str()))
                })?)
            }
            None => None,
        };
        if bones.iter().any(|bone| bone.name == name)
            || sockets.iter().any(|socket: &Socket| socket.name == name)
        {
            return Err(refused(line, &format!("socket \"{name}\" has the name of a bone or of another socket. A thing finds it by that name: name it otherwise")));
        }
        sockets.push(Socket { name, bone, at, turn: table.turn()?.unwrap_or([0.0; 3]) });
    }
    // A socket rides a bone: a shape with sockets and no bone has one, at the origin.
    if !sockets.is_empty() && bones.is_empty() {
        bones.push(Bone { name: unnamed("root", &bones, &sockets), parent: None, at: [0.0; 3] });
        for part in &mut parts {
            (part.bone, part.other) = (Some(0), Some(0));
        }
    }
    Ok(Shape { detail, triangles, parts, paints, slots, bones, sockets })
}

/// `name`, with a `_` after it for as long as a bone or a socket is called that: a thing
/// finds each node by its name.
pub(super) fn unnamed(name: &str, bones: &[Bone], sockets: &[Socket]) -> String {
    let names: Vec<&str> =
        bones.iter().map(|bone| &*bone.name).chain(sockets.iter().map(|socket| &*socket.name)).collect();
    let mut name = name.to_owned();
    while names.contains(&&*name) {
        name.push('_');
    }
    name
}

/// Refuses parts whose cook would never end: more copies than [`SOLIDS_ASKED`], each part's
/// its pieces' too, or a part [`DEEP`] others down.
fn askable(parts: &[Part]) -> Result<(), String> {
    let mut deep = vec![1; parts.len()];
    for (at, part) in parts.iter().enumerate() {
        deep[at] = part.inside.map_or(1, |up| deep[up] + 1);
        if deep[at] > DEEP {
            return Err(format!("{SHAPE_MAKES}a chain of {} parts by `in`, down to part \"{}\" on line {}, and at most {DEEP} are followed. Write it `in` a part nearer the first", deep[at], part.name, part.line));
        }
    }
    // Every part is after the one it is in, so from the last a part's pieces are counted first.
    let mut solids = vec![1u32; parts.len()];
    let mut all = 0u32;
    for (at, part) in parts.iter().enumerate().rev() {
        let mirrors = 1u32 << part.mirror.iter().filter(|on| **on).count();
        let repeats = part.repeat.as_ref().map_or(1, |repeat| match repeat {
            Repeat::Line { count, .. } | Repeat::Ring { count, .. } => *count,
        });
        let own = solids[at].saturating_mul(mirrors * repeats);
        solids[at] = own;
        let sum = part.inside.map_or(&mut all, |up| &mut solids[up]);
        *sum = sum.saturating_add(own);
    }
    if all <= SOLIDS_ASKED {
        return Ok(());
    }
    let most = (0..parts.len()).filter(|at| parts[*at].inside.is_none()).max_by_key(|at| solids[*at]);
    let most = most.map_or(String::new(), |at| {
        format!(" (part \"{}\" on line {} and its pieces: {})", parts[at].name, parts[at].line, solids[at])
    });
    Err(format!("{SHAPE_MAKES}{all} solids, each copy counted{most}, over the {SOLIDS_ASKED} the cook asks. Write a smaller `count` in a `repeat`, or fewer pieces in a part that is copied"))
}

/// The refusal of a name that is not there (`E0611`), with the names that are.
fn missing<'a>(line: usize, kind: &str, name: &str, known: impl Iterator<Item = &'a str>) -> String {
    let known: Vec<&str> = known.collect();
    let has = match known.is_empty() {
        true => format!("the file has no {kind}. Add `[{kind}.{name}]`, or take the name out"),
        false => {
            let near = did_you_mean(name, &known);
            let fix = match near.strip_prefix(" Did you mean `").and_then(|rest| rest.strip_suffix("`?")) {
                Some(meant) => format!("Write \"{meant}\""),
                None => "Write one of those".to_owned(),
            };
            format!("its {kind}s are {}. {fix}", known.join(", "))
        }
    };
    format!("{SHAPE_NAMES}the {kind} \"{name}\" on line {line}, and {has}")
}
