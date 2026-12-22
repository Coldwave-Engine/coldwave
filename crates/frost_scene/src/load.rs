//! Reading a scene into a world.

use std::sync::atomic::{AtomicBool, Ordering};

use frost_core::{ComponentId, Entity, FieldType, Schema, Value, World, Writer, WriterKind};
use toml::de::{DeTable, DeValue};

use crate::error::SceneError;

/// What a scene put into a world: each thing it wrote, with the line its table starts on,
/// in the order they were made (the order of their names).
#[derive(Debug, Default)]
pub struct Loaded {
    /// Each thing made, with the line, from 1, its table starts on.
    pub things: Vec<(Entity, usize)>,
    /// How the text was read: the runs of things the scene reader read, and the runs, the
    /// things written inline and the whole texts the general parser read. Kept with the
    /// scene reader alone (the `reader` feature): without it the parser reads everything.
    #[cfg(feature = "reader")]
    pub read: Reading,
}

/// How a scene's text was read (`Loaded::read`, with the `reader` feature). The scene reader reads the forms scenes
/// are written in almost always, straight from the bytes; anything else is read by the
/// general TOML parser, with the same result and more time. A scene whose `parsed` is
/// most of it is written in a form the reader leaves to the parser.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    /// Runs of things the scene reader read.
    pub read: usize,
    /// Runs of things the general parser read: the reader gave up on them.
    pub parsed: usize,
    /// Things written inline in the root table, which the parser reads with it.
    pub inline: usize,
    /// Whether the whole text was read as one tree (it could not be cut, or had a fault).
    pub whole: bool,
}

impl std::ops::AddAssign for Reading {
    fn add_assign(&mut self, other: Self) {
        self.read += other.read;
        self.parsed += other.parsed;
        self.inline += other.inline;
        self.whole |= other.whole;
    }
}

static PARSER_ONLY: AtomicBool = AtomicBool::new(false);

/// For tests, never for a program that ships: while on, [`load`] reads every text with
/// the general parser alone, in every thread of the process, as it did before the scene
/// reader. A scene must load the same either way; a test loads it both ways and compares.
#[doc(hidden)]
pub fn parser_only(on: bool) {
    PARSER_ONLY.store(on, Ordering::Relaxed);
}

/// Loads a scene from TOML text into `world`. Components must already be declared.
/// Each entity is given its key as its name ([`World::name`]), which is how it is found
/// afterwards ([`World::named`]), and is made in the order of the names. If anything is
/// wrong, nothing is left behind: every entity the call spawned is removed.
///
/// The text is read a thing at a time where it can be cut (`cut.rs`), so a scene of a
/// million things never stands whole as a tree beside the world; any text that cannot be
/// cut, and any fault, is read whole, which says what is wrong exactly as it always did.
pub fn load(world: &mut World, text: &str) -> Result<Loaded, SceneError> {
    match crate::cut::cut(text) {
        Some(cut) => by_thing(world, text, &cut),
        None => whole(world, text),
    }
}

fn parse(text: &str) -> Result<toml::Spanned<DeTable<'_>>, SceneError> {
    DeTable::parse(text).map_err(|error| SceneError::Syntax {
        message: error.message().to_owned(),
        line: error.span().map(|span| line_at(text, span.start)),
    })
}

/// [`load`] from one tree of the whole text.
fn whole(world: &mut World, text: &str) -> Result<Loaded, SceneError> {
    let table = parse(text)?;
    included(&table, text)?;
    let lines = Lines::of(text);
    let mut loaded = Loaded::default();
    #[cfg(feature = "reader")]
    {
        loaded.read.whole = true;
    }
    for (name, value) in
        table.get_ref().iter().filter(|(name, value)| !is_include(name.get_ref(), value.get_ref()))
    {
        let read = (text, &lines, 0);
        if let Err(error) =
            thing(world, &mut loaded, (name.get_ref(), name.span().start), value.get_ref(), read)
        {
            undo(world, loaded);
            return Err(error);
        }
    }
    Ok(loaded)
}

/// A thing of a cut text: written inline in the root table, or under headers of its own.
enum Piece<'t, 'v> {
    Inline(&'v toml::Spanned<std::borrow::Cow<'t, str>>, &'v DeValue<'t>),
    Headed(&'t str, std::ops::Range<usize>),
}

impl Piece<'_, '_> {
    fn name(&self) -> &str {
        match self {
            Piece::Inline(name, _) => name.get_ref(),
            Piece::Headed(name, _) => name,
        }
    }
}

/// [`load`] a thing at a time: the root table, then each thing's own text when its turn
/// comes. What the whole would say of a fault, it says.
fn by_thing(world: &mut World, text: &str, cut: &crate::cut::Cut<'_>) -> Result<Loaded, SceneError> {
    let Ok(root) = DeTable::parse(cut.root) else { return whole(world, text) };
    if included(&root, text).is_err() {
        return whole(world, text);
    }
    let mut pieces: Vec<Piece<'_, '_>> = (root.get_ref().iter())
        .filter(|(name, value)| !is_include(name.get_ref(), value.get_ref()))
        .map(|(name, value)| Piece::Inline(name, value.get_ref()))
        .chain(cut.things.iter().map(|(name, range)| Piece::Headed(name, range.clone())))
        .collect();
    pieces.sort_by(|a, b| a.name().cmp(b.name()));
    // A name written inline and under a header is one thing to TOML: read whole.
    if pieces.windows(2).any(|pair| pair[0].name() == pair[1].name()) {
        return whole(world, text);
    }
    let lines = Lines::of(text);
    let mut loaded = Loaded::default();
    #[cfg(feature = "reader")]
    let reader = !PARSER_ONLY.load(Ordering::Relaxed);
    // A name this text gives twice is read whole (above, and `cut`): only a name the world
    // had before can be one a thing of a run takes.
    #[cfg(feature = "reader")]
    let (named, mut kept) = (world.names().next().is_some(), crate::read::Run::default());
    let mut at = 0;
    while at < pieces.len() {
        let done = match &pieces[at] {
            Piece::Inline(name, value) => {
                at += 1;
                #[cfg(feature = "reader")]
                {
                    loaded.read.inline += 1;
                }
                thing(world, &mut loaded, (name.get_ref(), name.span().start), value, (text, &lines, 0))
            }
            Piece::Headed(_, first) => {
                // A run of things next to each other by name and in the text is one piece
                // of text to the parser, whose tree holds them in the order of their names:
                // a call of the parser for each thing cost as much again as the reading.
                let mut end = at + 1;
                while let Some(Piece::Headed(_, range)) = pieces.get(end) {
                    let Piece::Headed(_, last) = &pieces[end - 1] else { break };
                    if range.start != last.end || end - at == RUN {
                        break;
                    }
                    end += 1;
                }
                let Piece::Headed(_, last) = &pieces[end - 1] else {
                    unreachable!("a run is of headed things")
                };
                let span = first.start..last.end;
                let run = &pieces[at..end];
                at = end;
                // The scene reader first: all of the run read and every value found a
                // place before anything is made, so that when it gives up nothing is.
                #[cfg(feature = "reader")]
                if reader
                    && crate::read::read(
                        world,
                        &mut loaded,
                        (text, span.clone(), lines.at(span.start)),
                        run.iter().map(Piece::name),
                        named,
                        &mut kept,
                    )
                {
                    loaded.read.read += 1;
                    continue;
                }
                #[cfg(feature = "reader")]
                {
                    loaded.read.parsed += 1;
                }
                // Each thing's sections are one table of its name; anything else, read whole.
                let table = DeTable::parse(&text[span.clone()]).ok();
                let entries = table.as_ref().map(|table| table.get_ref());
                let names = run.iter().map(Piece::name);
                if !entries.is_some_and(|entries| {
                    entries.len() == run.len() && entries.keys().map(|key| key.get_ref().as_ref()).eq(names)
                }) {
                    undo(world, loaded);
                    return whole(world, text);
                }
                let read = (text, &lines, span.start);
                entries.into_iter().flatten().try_for_each(|(key, value)| {
                    thing(
                        world,
                        &mut loaded,
                        (key.get_ref(), span.start + key.span().start),
                        value.get_ref(),
                        read,
                    )
                })
            }
        };
        if let Err(error) = done {
            undo(world, loaded);
            // The whole text read first, as one tree: a fault of its syntax is said before
            // any of a thing.
            return Err(parse(text).err().unwrap_or(error));
        }
    }
    Ok(loaded)
}

/// The most things read as one piece of text: enough that a call of the parser costs
/// nothing beside them, few enough that their tree is small beside the world.
const RUN: usize = 256;

/// Takes away what a load that failed made.
fn undo(world: &mut World, loaded: Loaded) {
    for (entity, _) in loaded.things {
        world.despawn(entity);
    }
}

/// Makes the thing `name`, whose key starts at byte `key` of the text, from `value`, whose
/// spans start at byte `base` of the text.
fn thing(
    world: &mut World,
    loaded: &mut Loaded,
    (name, key): (&str, usize),
    value: &DeValue<'_>,
    (text, lines, base): (&str, &Lines, usize),
) -> Result<(), SceneError> {
    let at = lines.at(key);
    let line = Some(at);
    let (entity, named) = spawned(world, loaded, name, at);
    if !named {
        return Err(SceneError::NameTaken { name: name.to_owned(), line });
    }
    fill(world, entity, name, value, line, (text, lines, base))
}

/// Says that the scene's line `line` writes what is written next.
fn writing(world: &mut World, line: usize) {
    let file = world.writer().a;
    world.writing(Writer { kind: WriterKind::Scene, a: file, b: line as u32 });
}

/// Makes a thing, written on `line`, and names it `name`: false when a living thing has the
/// name. Both readers make a thing so.
pub(crate) fn spawned(world: &mut World, loaded: &mut Loaded, name: &str, line: usize) -> (Entity, bool) {
    writing(world, line);
    let entity = world.spawn();
    loaded.things.push((entity, line));
    (entity, world.name(entity, name).is_ok())
}

/// Writes a field that [`wanted`] found, written on `line`.
pub(crate) fn wrote(
    world: &mut World,
    (entity, component): (Entity, ComponentId),
    field: &str,
    value: Value,
    line: usize,
) {
    writing(world, line);
    world.set(entity, component, field, value).expect("the field and type were checked");
}

/// Writes a 3D turn's quaternion, written on `line`.
pub(crate) fn turned(
    world: &mut World,
    (entity, component): (Entity, ComponentId),
    turn: [f32; 4],
    line: usize,
) {
    for (field, value) in ["qx", "qy", "qz", "qw"].into_iter().zip(turn) {
        wrote(world, (entity, component), field, Value::F32(value), line);
    }
}

/// Whether a top-level key is the scene's list of included scenes and not an entity.
fn is_include(name: &str, value: &DeValue<'_>) -> bool {
    name == "include" && !matches!(value, DeValue::Table(_))
}

fn included(table: &toml::Spanned<DeTable<'_>>, text: &str) -> Result<Vec<String>, SceneError> {
    let Some((name, value)) =
        table.get_ref().iter().find(|(name, value)| is_include(name.get_ref(), value.get_ref()))
    else {
        return Ok(Vec::new());
    };
    let wrong = || SceneError::Include { line: Some(line_at(text, name.span().start)) };
    let DeValue::Array(files) = value.get_ref() else { return Err(wrong()) };
    files.iter().map(|file| file.get_ref().as_str().map(str::to_owned).ok_or_else(wrong)).collect()
}

/// Each entity a scene writes, by its name, with the line its table starts on, in the
/// order of the text: the order a person sees the scene's things in. (`load` makes them
/// in the order of their names, which is what their slots and the checksum follow.)
pub fn lines(text: &str) -> Result<Vec<(String, usize)>, SceneError> {
    let table = DeTable::parse(text).map_err(|error| SceneError::Syntax {
        message: error.message().to_owned(),
        line: error.span().map(|span| line_at(text, span.start)),
    })?;
    let at = Lines::of(text);
    let mut lines: Vec<(String, usize)> = table
        .get_ref()
        .iter()
        .filter(|(name, value)| !is_include(name.get_ref(), value.get_ref()))
        .map(|(name, _)| (name.get_ref().to_string(), at.at(name.span().start)))
        .collect();
    lines.sort_by_key(|(_, line)| *line);
    Ok(lines)
}

/// The scenes a scene includes: the file names of its top-level `include` list, in the
/// order written, or none. Whoever reads scene files loads those first, each with
/// [`load`], and then this one: a scene starts with the entities of the scenes it
/// includes. `load` itself reads no files and skips the key.
///
/// Only the root table is read, the text before its first header, where the list must be:
/// a fault in the rest of the text is not looked for here, and [`load`] says it.
pub fn includes(text: &str) -> Result<Vec<String>, SceneError> {
    match crate::cut::root(text).map(DeTable::parse) {
        Some(Ok(root)) => included(&root, text),
        _ => included(&parse(text)?, text),
    }
}

fn fill(
    world: &mut World,
    entity: Entity,
    name: &str,
    value: &DeValue<'_>,
    line: Option<usize>,
    (text, lines, base): (&str, &Lines, usize),
) -> Result<(), SceneError> {
    let DeValue::Table(components) = value else {
        return Err(SceneError::NotATable { path: name.to_owned(), line });
    };
    for (component_key, fields) in components {
        let component_name: &str = component_key.get_ref();
        let line = Some(lines.at(base + component_key.span().start));
        let Some(component) = world.component(component_name) else {
            let mut declared: Vec<String> =
                world.components().map(|c| world.schema(c).name().to_owned()).collect();
            declared.sort();
            // Every other line that gives a thing the same component: a key of it, or a
            // table named `[thing.Component]`.
            let keyed = |text: &str| {
                let text = text.trim();
                let given =
                    text.strip_prefix(component_name).is_some_and(|rest| rest.trim_start().starts_with('='));
                let table = text.strip_prefix('[').and_then(|rest| rest.split(']').next());
                given
                    || table
                        .is_some_and(|table| table.rsplit('.').next().map(str::trim) == Some(component_name))
            };
            let also = (text.lines().enumerate())
                .filter(|(at, text)| Some(at + 1) != line && keyed(text))
                .map(|(at, _)| at + 1)
                .collect();
            return Err(SceneError::UnknownComponent {
                entity: name.to_owned(),
                component: component_name.to_owned(),
                declared,
                line,
                also,
            });
        };
        let DeValue::Table(fields) = fields.get_ref() else {
            return Err(SceneError::NotATable { path: format!("{name}.{component_name}"), line });
        };
        world.insert(entity, component).expect("the entity was just spawned");
        // A preset is written first, so what is written beside it changes it.
        let schema = world.schema(component);
        let preset = schema.preset_field().map(|at| schema.fields()[at].name.clone());
        let is_preset = |key: &str| Some(key) == preset.as_deref();
        let given = fields.iter().filter(|(key, _)| is_preset(key.get_ref()));
        for (field_key, written) in given.chain(fields.iter().filter(|(key, _)| !is_preset(key.get_ref()))) {
            let field_name: &str = field_key.get_ref();
            let at = lines.at(base + field_key.span().start);
            let line = Some(at);
            let schema = world.schema(component);
            let path = || format!("{name}.{component_name}.{field_name}");
            match wanted(schema, field_name, lit(written.get_ref())) {
                // Who wrote it, for a world that keeps its writers: this line of the file
                // whose number the caller put in the writer.
                Ok(Wanted::Set(value)) => wrote(world, (entity, component), field_name, value, at),
                // A 3D turn written in degrees: the quaternion fields are what is set.
                Ok(Wanted::Turn) => {
                    let quaternion = turn_written(written.get_ref()).ok_or(SceneError::WrongType {
                        path: path(),
                        expected: "degrees about each axis, as `{ x = 0, y = 90, z = 0 }`",
                        found: written.get_ref().type_str(),
                        line,
                    })?;
                    turned(world, (entity, component), quaternion, at);
                }
                Err(Wrong::Field) => {
                    return Err(SceneError::UnknownField {
                        entity: name.to_owned(),
                        component: component_name.to_owned(),
                        field: field_name.to_owned(),
                        fields: schema.fields().iter().map(|f| f.name.clone()).collect(),
                        line,
                    })
                }
                Err(Wrong::Name(index)) => {
                    let names = &schema.fields()[index].names;
                    return Err(SceneError::UnknownName {
                        path: path(),
                        name: written.get_ref().as_str().unwrap_or_default().to_owned(),
                        names: names.iter().map(|(name, _)| name.clone()).collect(),
                        line,
                    });
                }
                Err(Wrong::Preset(index)) => {
                    return Err(SceneError::UnknownPreset {
                        path: path(),
                        name: written.get_ref().as_str().unwrap_or_default().to_owned(),
                        names: schema.fields()[index]
                            .words
                            .unwrap_or_default()
                            .iter()
                            .map(|n| (*n).to_owned())
                            .collect(),
                        line,
                    });
                }
                Err(Wrong::Type(index)) => {
                    return Err(SceneError::WrongType {
                        path: path(),
                        expected: type_name(schema.fields()[index].default.field_type()),
                        found: written.get_ref().type_str(),
                        line,
                    })
                }
            }
        }
    }
    Ok(())
}

/// What a field written in a scene comes to in its part: a 3D turn, or a value for the
/// field at an index. Both readers ask it.
pub(crate) enum Wanted {
    /// `turn` in a part with a quaternion: the quaternion fields are what is set.
    Turn,
    Set(Value),
}

/// Why a field written comes to nothing: no field of that name, a name of a number the
/// field does not give, or a value of another type (the field's index).
enum Wrong {
    Field,
    Name(usize),
    Type(usize),
    Preset(usize),
}

/// What `field` written as `written` comes to in a part of `schema`.
fn wanted(schema: &Schema, field: &str, written: Lit<'_>) -> Result<Wanted, Wrong> {
    if field == "turn" && schema.field_index("qw").is_some() {
        return Ok(Wanted::Turn);
    }
    let index = schema.field_index(field).ok_or(Wrong::Field)?;
    let of = &schema.fields()[index];
    if let Lit::Str(name) = written {
        if schema.preset_field() == Some(index) && !name.is_empty() && schema.preset(name).is_none() {
            return Err(Wrong::Preset(index));
        }
    }
    // A name the game gives one of the field's numbers (a drawn `layer`, by the project's
    // `[layers]`) is a way to write that number.
    match written {
        Lit::Str(written) if !of.names.is_empty() => {
            let found = of.names.iter().find(|(known, _)| known == written).ok_or(Wrong::Name(index))?;
            Ok(Wanted::Set(Value::I32(found.1)))
        }
        written => convert(written, of.default.field_type()).map(Wanted::Set).ok_or(Wrong::Type(index)),
    }
}

/// [`wanted`], for the scene reader, which needs no reason.
#[cfg(feature = "reader")]
pub(crate) fn wanted_by(schema: &Schema, field: &str, written: Lit<'_>) -> Option<Wanted> {
    wanted(schema, field, written).ok()
}

/// A value as the parser's decoder would hand it on: a number's text as `DeInteger` and
/// `DeFloat` keep it (`as_str`), a string's bytes, a truth. What [`convert`] reads; the
/// scene reader makes them straight from the bytes, the parser's tree by [`lit`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Lit<'t> {
    /// A whole number: its digits as `DeInteger::as_str` keeps them, and their radix.
    Int(&'t str, u32),
    /// A float, as `DeFloat::as_str` keeps it.
    Float(&'t str),
    Bool(bool),
    Str(&'t str),
    /// A table, for the scene reader: the range of its entries.
    #[cfg_attr(not(feature = "reader"), allow(dead_code))]
    Table(u32, u32),
    /// Anything else the parser reads (an array, a table, a date): no field takes one.
    Other,
}

/// A value of the parser's tree as the scene reader reads one: what [`convert`] takes.
fn lit<'a>(value: &'a DeValue<'_>) -> Lit<'a> {
    match value {
        DeValue::Integer(x) => Lit::Int(x.as_str(), x.radix()),
        DeValue::Float(x) => Lit::Float(x.as_str()),
        DeValue::Boolean(x) => Lit::Bool(*x),
        DeValue::String(x) => Lit::Str(x),
        _ => Lit::Other,
    }
}

/// The parser's tree of a turn as its quaternion: each axis by [`axis`].
fn turn_written(written: &DeValue<'_>) -> Option<[f32; 4]> {
    let DeValue::Table(axes) = written else { return None };
    let mut degrees = [0.0; 3];
    for (key, value) in axes {
        axis(&mut degrees, key.get_ref(), lit(value.get_ref()))?;
    }
    Some(quaternion(degrees))
}

/// One axis of a turn written as degrees about each axis, `{ x, y, z }` (each left out is
/// 0), into `degrees`. None for anything else.
pub(crate) fn axis(degrees: &mut [f64; 3], axis: &str, value: Lit<'_>) -> Option<()> {
    let at = ["x", "y", "z"].iter().position(|name| *name == axis)?;
    degrees[at] = match value {
        Lit::Float(x) => x.parse::<f64>().ok()?,
        Lit::Int(digits, radix) => integer(digits, radix)? as f64,
        _ => return None,
    };
    Some(())
}

/// Degrees about x, y and z as the quaternion of a 3D `Transform`: yaw about y, then pitch
/// about x, then roll about z (`frost_core::quat::turn`).
pub(crate) fn quaternion([pitch, yaw, roll]: [f64; 3]) -> [f32; 4] {
    frost_core::quat::fields(frost_core::quat::turn(yaw, pitch, roll))
}

/// Turns a TOML value into a field value. A whole number is accepted for a float field,
/// because people write `x = 2`.
fn convert(written: Lit<'_>, expected: FieldType) -> Option<Value> {
    match (expected, written) {
        (FieldType::F32, Lit::Float(x)) => x.parse::<f32>().ok().map(Value::F32),
        (FieldType::F32, Lit::Int(digits, radix)) => integer(digits, radix).map(|i| Value::F32(i as f32)),
        (FieldType::I32, Lit::Int(digits, radix)) => {
            integer(digits, radix).and_then(|i| i32::try_from(i).ok()).map(Value::I32)
        }
        (FieldType::F64, Lit::Float(x)) => x.parse::<f64>().ok().map(Value::F64),
        (FieldType::F64, Lit::Int(digits, radix)) => integer(digits, radix).map(|i| Value::F64(i as f64)),
        (FieldType::U32, Lit::Int(digits, radix)) => {
            integer(digits, radix).and_then(|i| u32::try_from(i).ok()).map(Value::U32)
        }
        (FieldType::Bool, Lit::Bool(x)) => Some(Value::Bool(x)),
        (FieldType::Str, Lit::Str(x)) => Some(Value::Str(x.to_owned())),
        _ => None,
    }
}

fn integer(digits: &str, radix: u32) -> Option<i64> {
    i64::from_str_radix(digits, radix).ok()
}

fn type_name(ty: FieldType) -> &'static str {
    match ty {
        FieldType::F32 | FieldType::F64 => "a number",
        FieldType::U32 => "a whole number from 0 to 4294967295",
        FieldType::I32 => "a whole number that fits 32 bits",
        FieldType::Bool => "true or false",
        FieldType::Str => "a string in quotes",
    }
}

/// Where each line of a text ends: the line of any byte of it without reading the text
/// again, which a scene of many things asks once a thing, a component and a field.
struct Lines(Vec<usize>);

impl Lines {
    fn of(text: &str) -> Self {
        #[cfg(test)]
        looked::add(text.len());
        Self(text.bytes().enumerate().filter(|(_, byte)| *byte == b'\n').map(|(at, _)| at).collect())
    }

    /// The line, from 1, that byte `byte` is on: [`line_at`]'s answer.
    fn at(&self, byte: usize) -> usize {
        self.0.partition_point(|&end| {
            #[cfg(test)]
            looked::add(1);
            end < byte
        }) + 1
    }
}

fn line_at(text: &str, byte: usize) -> usize {
    #[cfg(test)]
    looked::add(byte.min(text.len()));
    text[..byte.min(text.len())].bytes().filter(|b| *b == b'\n').count() + 1
}

/// The steps taken to find lines on this thread: each byte of text read and each line end
/// compared. What `scaling.rs` counts in place of time, so no clock is asked.
#[cfg(test)]
pub(crate) mod looked {
    use std::cell::Cell;

    thread_local! {
        // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
        #[allow(clippy::missing_const_for_thread_local)]
        static STEPS: Cell<u64> = const { Cell::new(0) };
    }

    pub(crate) fn add(steps: usize) {
        STEPS.with(|all| all.set(all.get() + steps as u64));
    }

    /// The steps since the last asking, on this thread.
    pub(crate) fn take() -> u64 {
        STEPS.with(|all| all.replace(0))
    }
}

#[cfg(test)]
mod line_numbers {
    use super::*;

    #[test]
    fn a_byte_s_line_is_the_one_line_at_says() {
        for text in ["", "a", "\n", "a\nb", "a\n\nb\n", "[x]\nA = 1\n\n[y]\nB = { c = 2 }\n"] {
            let lines = Lines::of(text);
            for byte in 0..=text.len() + 2 {
                assert_eq!(lines.at(byte), line_at(text, byte), "{text:?} at {byte}");
            }
        }
    }
}

#[cfg(test)]
mod cut_or_whole {
    use frost_core::{Schema, Value, World};

    fn world() -> World {
        let mut world = World::new();
        world.track(true);
        let transform = Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0));
        world.declare(transform).unwrap();
        world.declare(Schema::new("Sprite").field("image", Value::Str(String::new()))).unwrap();
        world
    }

    /// What a load gives: the things with their lines and the world's checksum, or the
    /// fault, said in full.
    fn outcome(read: fn(&mut World, &str) -> Result<super::Loaded, crate::SceneError>, text: &str) -> String {
        let mut world = world();
        let first = world.spawn();
        world.name(first, "taken").unwrap();
        match read(&mut world, text) {
            Ok(loaded) => {
                let named: Vec<_> =
                    loaded.things.iter().map(|(e, line)| (world.name_of(*e), *line)).collect();
                format!("{named:?} {} {}", world.checksum(), world.living().count())
            }
            Err(error) => format!("{error:?} {}", world.living().count()),
        }
    }

    #[test]
    fn a_text_read_a_thing_at_a_time_is_the_text_read_whole() {
        let texts = [
            "",
            "include = [\"a.toml\"]\n[b]\nTransform = { x = 1 }\n[a]\nSprite = { image = \"[c]\" }\n",
            "z = { Transform = { x = 3 } }\ninclude = []\n[m]\nTransform = { y = 2 }\n[m.Sprite]\nimage = \"\"\"\n[q]\n\"\"\"\n",
            "[b]\nTransform = { x = 1 }\n[a]\n[b.Sprite]\nimage = \"x\"\n",
            "[\"q r\"]\nTransform = {}\n[a]\n",
            "a = { Transform = {} }\n[a.Sprite]\n",
            // Faults: of syntax after a thing that is wrong too, a duplicate, an unknown part,
            // a wrong type, a name the world has, a bad include.
            "[a]\nNope = {}\n[b]\nTransform = { x = \n",
            "[a]\nTransform = {}\n[a]\n",
            "[a]\nTransform = { x = 1 }\n[b]\nNope = {}\n[c]\nSprite = {}\n",
            "[b]\nTransform = { x = \"one\" }\n[a]\nTransform = {}\n",
            "include = 3\n[a]\nTransform = {}\n",
            "include = [1]\n[a]\nTransform = {\n",
            "[a]\nTransform = 1\n",
            "[[a]]\nTransform = {}\n",
            "[b]\nTransform = {}\n[taken]\nTransform = {}\n[c]\nTransform = {}\n",
        ];
        for text in texts {
            assert_eq!(outcome(super::load, text), outcome(super::whole, text), "{text:?}");
        }
        // A thing's lines are where its table starts, cut or whole.
        let text = "[b]\nTransform = { x = 1 }\n\n[a]\nTransform = {}\n";
        assert_eq!(outcome(super::load, text).split(" ").next(), Some("[(Some(\"a\"),"));
        assert!(outcome(super::load, text).starts_with("[(Some(\"a\"), 4), (Some(\"b\"), 1)]"));
    }

    #[test]
    fn includes_are_read_from_the_root_table_alone() {
        assert_eq!(
            crate::includes("include = [\"a.toml\", \"b.toml\"]\n[x]\nT = 1\n").unwrap(),
            ["a.toml", "b.toml"]
        );
        assert_eq!(crate::includes("[include]\nT = {}\n").unwrap(), Vec::<String>::new());
        // A fault after the root table is the load's to say; one in it is said here.
        assert_eq!(crate::includes("include = [\"a\"]\n[x]\nT = \n").unwrap(), ["a"]);
        assert!(crate::includes("include = [\"a\"\n").is_err());
        assert!(crate::includes("include = 3\n").is_err());
    }
}
