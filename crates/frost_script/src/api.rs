//! The functions scripts can call. This is the whole Luau API; keep it small.
//!
//! Every function reads or writes the [`Context`], which holds the world for the length of
//! one step. Nothing here reaches a file, the clock or the network.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use frost_core::{
    ActionId, ComponentId, Entity, InputFrame, InputMap, PlayerId, SoundRequest, Value, World, WorldError,
    Writer, WriterKind,
};
use mlua::{Lua, LuaString, Result, Table, Value as LuaValue, Variadic};

/// An entity is a plain number in a script: `generation * 2^32 + index`. A Luau number
/// holds 53 bits exactly, so a slot may be reused this many times before the engine stops
/// handing it to scripts.
const GENERATIONS: u32 = 1 << 21;
const SLOTS: f64 = 4_294_967_296.0;
/// How many script functions a writer is named with: the one whose line wrote, and
/// those that called it. A write that goes through a helper names the helper's caller.
pub(crate) const FRAMES: usize = 3;
/// How many versions of one chunk's code are kept for blame to quote: a long `frost dev`
/// session saves a script hundreds of times.
pub(crate) const VERSIONS_KEPT: usize = 32;
/// One function on the way to a write: the chunk it is in (its place in
/// [`Context::sources`] plus one; 0 is no function), the line it starts on (0 for a
/// chunk's own top level), and the line it was at.
pub(crate) type Frame = (u32, u32, u32);

/// What the script functions work on. The host lends the world in for each step.
/// A hasher for the keys of a write's site, a few numbers: FxHash's multiply and
/// rotate, which is all such keys need. Not for keys a client chooses.
#[derive(Clone, Copy, Default)]
pub(crate) struct Quick;

impl std::hash::BuildHasher for Quick {
    type Hasher = QuickHasher;
    fn build_hasher(&self) -> QuickHasher {
        QuickHasher(0)
    }
}

/// The hasher of [`Quick`].
pub(crate) struct QuickHasher(u64);

impl std::hash::Hasher for QuickHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.write_u64(u64::from_le_bytes(word));
        }
    }
    fn write_u32(&mut self, value: u32) {
        self.write_u64(u64::from(value));
    }
    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }
}

pub(crate) struct Context {
    /// The world, present only while a step runs.
    pub(crate) world: Option<World>,
    /// Whether it is lent to be looked at and not to be written in, as a pilot has it.
    pub(crate) looks: bool,
    /// The last completed whole step, supplied by the session, never hashed state: none
    /// when the session did not keep it, because no script's source names `checksum`.
    pub(crate) checksum: Option<u64>,
    /// This step's input, and the action names it is read by.
    pub(crate) frame: InputFrame,
    /// The step before's input: what `input.just_pressed` holds this step's against. At
    /// rest until the host is told ([`crate::ScriptHost::input_before`]).
    pub(crate) before: InputFrame,
    pub(crate) map: InputMap,
    pub(crate) bindings: Vec<frost_core::InputKey>,
    /// The entity last handed to a script for each slot, to turn its number back into a
    /// handle. `frost_core` has no way to build an `Entity` from its parts.
    slots: Vec<Option<Entity>>,
    /// The names scripts said, resolved for the world that is lent in.
    pub(crate) names: RefCell<crate::names::Names>,
    /// The entity a script last named to `get`, `set` or `despawn` in the run that is
    /// going on: what an error is most likely about.
    pub(crate) last: Cell<Option<Entity>>,
    /// What scripts asked to be heard and the host has not handed on yet.
    pub(crate) sounds: Vec<SoundRequest>,
    pub(crate) sound_id: u64,
    /// Whether the game turned its haptics off (`haptic.on(false)`): one switch for the
    /// scripts of both languages, never the world's.
    pub(crate) haptics_off: Rc<Cell<bool>>,
    /// The libraries a script can take in with `library`: each name with its source text.
    pub(crate) libraries: Vec<(String, String)>,
    /// The data files a script can read with `data`: each name with its values.
    pub(crate) data: Vec<(String, frost_core::Data)>,
    /// The scene a script asked for with `scene.load`, until the host hands it on.
    pub(crate) scene: Option<String>,
    /// The line that asked for it, when the world keeps its writers: who let the scene
    /// that leaves go.
    pub(crate) scene_by: Option<frost_core::Writer>,
    /// The name of the scene the game is in, as the host was last told.
    pub(crate) current: String,
    /// What answers `physics.ray`, `physics.cast` and `physics.overlap`, when the game has
    /// physics.
    pub(crate) queries: Option<Rc<dyn frost_core::Queries>>,
    /// What answers `ground.at`, in a 3D game.
    pub(crate) grounds: Option<Rc<dyn frost_core::Grounds>>,
    /// How long the step that is running is, in seconds: what `physics.force` pushes for.
    pub(crate) seconds: f32,
    /// The frame's width and height in frame units, as the host was told: what
    /// `frame.size()` answers, and the width says how far to a side a sound is. 0 until
    /// then: every sound is in the middle.
    pub(crate) size: (f32, f32),
    /// The frame's safe insets, left, right, top and bottom, in its units: `frame.safe()`.
    pub(crate) safe: [f32; 4],
    /// What the game asks of the display, as the host was told and scripts changed it
    /// since: `frame.fps` and `frame.scale`. Never the world's.
    pub(crate) display: frost_core::Display,
    /// The project's quality tiers, as the host was told: what `frame.tier` asks among.
    pub(crate) tiers: Vec<(String, frost_core::Display)>,
    pub(crate) measure: Option<std::rc::Rc<dyn frost_core::TextMeasure>>,
    /// What says which node has the interface's focus, in a game with an interface.
    pub(crate) focused: Option<std::rc::Rc<dyn frost_core::Focused>>,
    /// In a 3D game, how far a sound played at a thing is heard, as the host was told
    /// (`[sound]`): None is `frost_core::HEARING`.
    pub(crate) hearing: Option<(f32, f32)>,
    /// The project's tuning values by name, as the host was last told: what `tuning.x` reads.
    pub(crate) tuning: Vec<(String, f64)>,
    /// The chunks whose lines have written to a world that keeps its writers: a writer
    /// names one by its place here. A chunk loaded again with other code is another
    /// place, so a writer names the code that wrote, not the code there is now.
    pub(crate) sources: Vec<String>,
    /// The code of each place of `sources`, as it was loaded, when it was seen loading.
    pub(crate) texts: Vec<Option<std::rc::Rc<str>>>,
    /// What scripts printed since the host last took it, with the file and line of each
    /// `print`, when the host asked for that to be kept ([`crate::ScriptHost::keep_prints`]).
    pub(crate) printed: Option<Vec<crate::prints::Printed>>,
    /// While a script's top level runs: the code compiled for it, each under its file's
    /// name. The debugger sets breakpoints in it.
    #[cfg(feature = "debug")]
    pub(crate) taken: Option<Vec<(String, mlua::Function)>>,
    /// Every way a write has come about in a world that keeps its writers: the line
    /// that wrote and its callers. A writer names one by its place here, so a run of
    /// writes holds no more for having callers.
    pub(crate) sites: Vec<[Frame; FRAMES]>,
    /// Where each is in `sites`.
    found: std::collections::HashMap<[Frame; FRAMES], u32, Quick>,
    /// The place in `sources` of a chunk's name as the interpreter holds it, by where its
    /// bytes are: a cache only, never what is recorded. Emptied whenever a chunk loads,
    /// since a chunk loaded again is another place and its name may be held elsewhere.
    chunks: crate::site::Chunks,
    /// What keeps the game's saves, when the game was given somewhere to keep them.
    pub(crate) saves: Option<Rc<dyn frost_core::Saves>>,
    /// While a script's top level runs: the paths of `state` its `keeps_things` said are
    /// things. `None` at any other time, when `keeps_things` is refused.
    pub(crate) keeps: Option<Vec<String>>,
    /// Each old name a script used, once, as the `W0314` that names the new one.
    pub(crate) renamed: Vec<String>,
}

impl Context {
    pub(crate) fn new() -> Self {
        let map = InputMap::new();
        Self {
            world: None,
            looks: false,
            checksum: None,
            frame: InputFrame::new(0, &map),
            before: InputFrame::new(0, &map),
            map,
            bindings: Vec::new(),
            slots: Vec::new(),
            names: RefCell::default(),
            last: Cell::new(None),
            sounds: Vec::new(),
            sound_id: 0,
            haptics_off: Rc::default(),
            libraries: Vec::new(),
            data: Vec::new(),
            scene: None,
            scene_by: None,
            current: String::new(),
            queries: None,
            grounds: None,
            size: (0.0, 0.0),
            safe: [0.0; 4],
            display: frost_core::Display::default(),
            tiers: Vec::new(),
            measure: None,
            focused: None,
            hearing: None,
            seconds: 1.0 / 60.0,
            tuning: Vec::new(),
            sources: Vec::new(),
            texts: Vec::new(),
            printed: None,
            #[cfg(feature = "debug")]
            taken: None,
            sites: Vec::new(),
            found: std::collections::HashMap::default(),
            chunks: std::collections::HashMap::default(),
            saves: None,
            keeps: None,
            renamed: Vec::new(),
        }
    }

    /// Says that the script line calling the engine now is who writes to the world from
    /// here on, with the functions that called it, when the world keeps its writers;
    /// otherwise nothing, and at no cost but one test. Called by each function a script
    /// can write with.
    pub(crate) fn sign(&mut self, lua: &Lua) {
        let Some(world) = self.world.as_mut().filter(|world| world.tracking()) else { return };
        let (site, taken) = crate::site::walk(lua, &mut self.chunks, &mut self.sources, &mut self.texts);
        if taken == 0 {
            return;
        }
        let next = self.sites.len() as u32;
        let place = *self.found.entry(site).or_insert(next);
        if place == next {
            self.sites.push(site);
        }
        world.writing(Writer { kind: WriterKind::Script, a: place, b: site[0].2 });
    }

    /// The code a chunk (a script or a library, by its name) was last loaded with, when
    /// that was seen.
    pub(crate) fn code_of(&self, chunk: &str) -> Option<std::rc::Rc<str>> {
        let at = self.sources.iter().rposition(|known| known == chunk)?;
        self.texts[at].clone()
    }

    /// A chunk is about to run `text`: from now on a write from it is named with that
    /// code, unless it is the code the chunk ran last. The code of a chunk's newest
    /// [`VERSIONS_KEPT`] versions is kept; an older version keeps its place, so a write
    /// from it is still named by file and line, without its text.
    pub(crate) fn loading(&mut self, chunk: &str, text: &str) {
        let latest = self.sources.iter().rposition(|known| known == chunk);
        if latest.is_some_and(|at| self.texts[at].as_deref() == Some(text)) {
            return;
        }
        self.sources.push(chunk.to_owned());
        self.texts.push(Some(std::rc::Rc::from(text)));
        // The chunk's name now names this place: what was cached of any name goes.
        self.chunks.clear();
        let kept: Vec<usize> = (0..self.sources.len())
            .filter(|at| self.sources[*at] == chunk && self.texts[*at].is_some())
            .collect();
        for at in kept.iter().take(kept.len().saturating_sub(VERSIONS_KEPT)) {
            self.texts[*at] = None;
        }
    }

    pub(crate) fn world(&self) -> Result<&World> {
        self.world.as_ref().ok_or_else(outside_step)
    }

    /// The one way a call has to write in the world.
    pub(crate) fn world_mut(&mut self) -> Result<&mut World> {
        if self.looks {
            return Err(mlua::Error::runtime("a pilot writes nothing in the game's world."));
        }
        self.world.as_mut().ok_or_else(outside_step)
    }

    /// The number a script sees for an entity. Living entities are remembered so the
    /// number can be turned back.
    pub(crate) fn number(&mut self, entity: Entity) -> Result<f64> {
        check_generation(entity)?;
        if self.world()?.is_alive(entity) {
            let slot = entity.index() as usize;
            if self.slots.len() <= slot {
                self.slots.resize(slot + 1, None);
            }
            self.slots[slot] = Some(entity);
        }
        Ok(encode(entity))
    }

    /// The query snapshot, shared by ordinary and column queries.
    pub(crate) fn each(&mut self, lua: &Lua, components: &[ComponentId]) -> Result<Table> {
        // Register handles before allocating the Lua result, as before: a refused
        // allocation must not change which handles the host knows. Count at the same
        // time, so the result is allocated once without either temporary Rust vector.
        let Context { world, slots, .. } = self;
        let world = world.as_ref().ok_or_else(outside_step)?;
        let mut count = 0usize;
        for entity in world.query(components) {
            check_generation(entity)?;
            let slot = entity.index() as usize;
            if slots.len() <= slot {
                slots.resize(slot + 1, None);
            }
            slots[slot] = Some(entity);
            count += 1;
        }
        let mut found = world.query(components);
        lua.create_sequence_from((0..count).map(|_| encode(found.next().expect("query counted above"))))
    }

    /// Forgets which numbers were handed out and takes every entity living in `world` as
    /// handed out: for a world put back to another moment, where what the scripts keep
    /// in `state` names the entities of then.
    pub(crate) fn know(&mut self, world: &World) {
        self.slots.clear();
        for entity in world.living() {
            let slot = entity.index() as usize;
            if self.slots.len() <= slot {
                self.slots.resize(slot + 1, None);
            }
            self.slots[slot] = Some(entity);
        }
    }

    /// The entity a script's number names. A number the host never handed out, or one
    /// whose slot has since been given to a newer entity, is a dead entity.
    pub(crate) fn entity(&self, number: f64) -> Result<Entity> {
        let slot = (number % SLOTS) as usize;
        let known = self.slots.get(slot).copied().flatten();
        let found = known.filter(|entity| encode(*entity) == number);
        if found.is_some() {
            self.last.set(found);
        }
        found.ok_or_else(|| world_error(WorldError::DeadEntity))
    }

    /// The entity `number` was handed to a script as, if it was: for the debugger, which
    /// touches nothing by looking.
    #[cfg(feature = "debug")]
    pub(crate) fn handed(&self, number: f64) -> Option<Entity> {
        let whole = number >= 0.0 && number.fract() == 0.0;
        let known = self.slots.get((number % SLOTS) as usize).copied().flatten();
        known.filter(|entity| whole && encode(*entity) == number)
    }

    pub(crate) fn component(&self, name: &LuaString) -> Result<ComponentId> {
        /// What to say of a component of the physics, the fonts or the interface that
        /// this game does not have.
        fn engines_own(name: &str) -> &'static str {
            match name {
                "Body" | "Collider" | "TileCollider" | "Mover" | "Joint" => " It is one of the physics' components, and this game has no physics: add a `[physics]` table to the project file (an empty one will do), or give an entity one of them in a scene.",
                "Font" => " `Font` is in a game whose project file has a `[fonts]` table: add one, with a text style.",
                "Node" => " `Node` is the interface's, in a game whose project file has a `[ui]` table or that has a `Node` in a scene.",
                "Emitter" | "Burst" => " `Emitter` and `Burst` are a game's specks, declared when a scene, a script or the project file names one: a name built as the script runs is not seen, so write it out.",
                _ => "",
            }
        }
        let world = self.world()?;
        if let Some(component) = self.names.borrow_mut().component(world, name) {
            return Ok(component);
        }
        let name = name.to_str()?;
        world.component(&name).ok_or_else(|| {
            let mut declared: Vec<&str> = world.components().map(|c| world.schema(c).name()).collect();
            declared.sort_unstable();
            mlua::Error::runtime(format!(
                "no component is named \"{}\".{} Declared components: {}.{} See `frost reference project`.",
                &*name,
                frost_core::meant::did_you_mean(&name, declared.iter().copied()),
                declared.join(", "),
                engines_own(&name)
            ))
        })
    }

    pub(crate) fn action(&self, player: f64, name: &LuaString) -> Result<(PlayerId, ActionId)> {
        let player = self.player(player)?;
        let name = name.to_str()?;
        let action = self.map.action(&name).ok_or_else(|| {
            mlua::Error::runtime(format!(
                "no input action is named \"{}\". Check the spelling against the game's input map. See `frost reference input.get`.",
                &*name
            ))
        })?;
        Ok((player, action))
    }

    /// One of the game's players, counted from 0, or the error that says how many it has.
    pub(crate) fn player(&self, player: f64) -> Result<PlayerId> {
        self.world()?;
        let players = self.frame.players();
        if player.fract() != 0.0 || !(0.0..f64::from(players)).contains(&player) {
            return Err(mlua::Error::runtime(format!(
                "there is no player {player}. This game has {players}, counted from 0: {}. The project file sets how many with `players` under `[input]`. See `frost reference input.get`.",
                match players {
                    0 => "none".to_owned(),
                    1 => "player 0".to_owned(),
                    _ => format!("players 0 to {}", players - 1),
                }
            )));
        }
        Ok(PlayerId(player as u8))
    }
}

fn check_generation(entity: Entity) -> Result<()> {
    if entity.generation() >= GENERATIONS {
        return Err(mlua::Error::runtime(format!(
                "entity slot {} was reused more than {GENERATIONS} times, which a script number cannot hold. Reuse entities instead of spawning and despawning one every step.",
                entity.index()
            )));
    }
    Ok(())
}

fn encode(entity: Entity) -> f64 {
    f64::from(entity.generation()) * SLOTS + f64::from(entity.index())
}

/// The file of the Luau code that called the engine's function, as the project names it:
/// the nearest frame that is not one of Luau's own (`pcall`). `None` from Rust.
fn caller(lua: &Lua) -> Option<String> {
    (1..=3).find_map(|level| {
        lua.inspect_stack(level, |frame| {
            let source = frame.source();
            let file = source.source.as_deref().filter(|_| source.what != "C")?;
            Some(file.strip_prefix('=').unwrap_or(file).to_owned())
        })
        .flatten()
    })
}

/// The path a library name stands for: `./x` and `../x` from the folder of `from` (the
/// file that takes it in), anything else as written; `.` and `..` parts worked out, so
/// `rush/./num.luau` and `rush/sim/../num.luau` are `rush/num.luau`. A `..` that climbs
/// above where it started is kept, as a project file may name `../lib/kit.luau`.
pub(crate) fn library_path(name: &str, from: Option<&str>) -> String {
    let relative = name.starts_with("./") || name.starts_with("../");
    let folder = match (relative, from) {
        (true, Some(from)) => from.rsplit_once('/').map_or("", |(folder, _)| folder),
        _ => "",
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in folder.split('/').chain(name.split('/')) {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// Times an engine call a script makes as a span at the line that called it, a span of
/// its own for each line, when anybody keeps spans (`frost_profile::keeping`); when nobody
/// does, as in an exported player, it is none and no line is looked up. Only the calls
/// whose cost depends on the world are timed: `get`, `set`, `has` and the like cost about
/// what timing them would, and stay in the time of the function that called them. It
/// reads the stack and nothing of the game.
pub(crate) fn timed(lua: &Lua, name: &'static str) -> Option<frost_profile::Span> {
    if !frost_profile::keeping() {
        return None;
    }
    // Level 1 is the function that called the engine's, unless that is one of Luau's own
    // (`pcall`) that was handed it: then the place is the Luau function above. The tools
    // ask Luau once a frame; a build without the debugger, which keeps no spans, through
    // the binding.
    #[cfg(feature = "debug")]
    return crate::debug::place(lua, |file, line| frost_profile::span_at(name, file, line));
    #[cfg(not(feature = "debug"))]
    (1..=3).find_map(|level| {
        lua.inspect_stack(level, |frame| {
            let source = frame.source();
            let file = source.source.as_deref().filter(|_| source.what != "C")?;
            let line = u32::try_from(frame.current_line()?).ok()?;
            Some(frost_profile::span_at(name, file.strip_prefix('=').unwrap_or(file), line))
        })
        .flatten()
    })
}

fn outside_step() -> mlua::Error {
    mlua::Error::runtime(
        "the world is only available while `step` runs. Move this call into `function step(dt)`. See `frost reference scripts`.",
    )
}

/// A world error in a script author's words: the same stable code, with advice about the
/// script API instead of the Rust one.
pub(crate) fn world_error(error: WorldError) -> mlua::Error {
    let advice = match &error {
        WorldError::DeadEntity => {
            "this entity no longer exists. It was despawned, or the number did not come from `each` or `spawn`. Forget an entity when you despawn it. See `frost reference despawn`.".to_owned()
        }
        WorldError::MissingComponent(name) => format!(
            "the entity has no \"{name}\" component. Ask first with `has(entity, \"{name}\")`, or find entities that have it with `each(...)`. See `frost reference has`."
        ),
        WorldError::UnknownField { component, field, .. } => format!(
            "component \"{component}\" has no field \"{field}\".{} See `frost reference get`.",
            error.fields_said()
        ),
        WorldError::DuplicateName(name) => format!(
            "another entity is already named \"{name}\". A name belongs to one entity at a time: despawn the one that has it first, or spawn this one without a name and keep its number in `state`. See `frost reference spawn`."
        ),
        WorldError::UnknownPreset { .. } => return mlua::Error::runtime(error),
        // Scripts cannot declare components, and `set` checks the type before it writes.
        WorldError::DuplicateComponent(_) | WorldError::TypeMismatch { .. } => return mlua::Error::runtime(error),
    };
    mlua::Error::runtime(format!("{}: {advice}", error.code()))
}

#[inline(always)]
pub(crate) fn to_lua(lua: &Lua, value: Value) -> Result<LuaValue> {
    Ok(match value {
        Value::F32(x) => LuaValue::Number(f64::from(x)),
        Value::I32(x) => LuaValue::Number(f64::from(x)),
        Value::F64(x) => LuaValue::Number(x),
        Value::U32(x) => LuaValue::Number(f64::from(x)),
        Value::Bool(x) => LuaValue::Boolean(x),
        Value::Str(x) => LuaValue::String(lua.create_string(x)?),
    })
}

/// Turns a script value into a field value of the same type as `like`.
#[inline]
pub(crate) fn from_lua(written: &LuaValue, like: &Value) -> Option<Value> {
    match (like, written) {
        (Value::F32(_), _) => number(written).map(|x| Value::F32(x as f32)),
        (Value::F64(_), _) => number(written).map(Value::F64),
        (Value::U32(_), _) => number(written)
            .filter(|x| x.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(x))
            .map(|x| Value::U32(x as u32)),
        (Value::I32(_), _) => number(written)
            .filter(|x| x.fract() == 0.0 && x.abs() <= f64::from(i32::MAX))
            .map(|x| Value::I32(x as i32)),
        (Value::Bool(_), LuaValue::Boolean(x)) => Some(Value::Bool(*x)),
        (Value::Str(_), LuaValue::String(x)) => x.to_str().ok().map(|x| Value::Str(x.to_owned())),
        _ => None,
    }
}

/// A script number. The binding reports whole numbers apart from the rest; to a script
/// they are one type.
#[inline]
pub(crate) fn number(written: &LuaValue) -> Option<f64> {
    match written {
        LuaValue::Integer(x) => Some(*x as f64),
        LuaValue::Number(x) => Some(*x),
        _ => None,
    }
}

/// What a script would call the type of a value.
fn type_name(written: &LuaValue) -> &'static str {
    number(written).map_or(written.type_name(), |_| "number")
}

/// What a script handed to `set`, in words that say why the field cannot take it.
fn given(written: &LuaValue, field: &Value) -> String {
    match (number(written), field) {
        (Some(x), Value::I32(_)) if x.fract() != 0.0 => format!("{x}, which is not a whole number. Round it with math.floor or math.round, or declare the field with a fraction (0.0) in the project file"),
        (Some(x), Value::I32(_)) => format!("{x}, which does not fit 32 bits"),
        (Some(x), Value::U32(_)) => format!("{x}, which is not a whole number from 0 to 4294967295"),
        (Some(x), _) => format!("the number {x}"),
        (None, _) => format!("a {}", type_name(written)),
    }
}

/// Writes one field from a script value, refusing a value of another type than the
/// field's. `set` and `spawn` both write through here.
pub(crate) fn write(
    world: &mut World,
    entity: Entity,
    component: ComponentId,
    field: &str,
    written: &LuaValue,
) -> Result<()> {
    let current = world.get(entity, component, field).map_err(world_error)?;
    let value = from_lua(written, &current).ok_or_else(|| {
        mlua::Error::runtime(format!(
            "field \"{}.{field}\" holds {}, but was given {}. See `frost reference set`.",
            world.schema(component).name(),
            type_words(&current),
            given(written, &current)
        ))
    })?;
    world.set(entity, component, field, value).map_err(world_error)
}

fn spawn_shape() -> mlua::Error {
    mlua::Error::runtime(
        "`spawn` takes component names and tables of values, like spawn(\"Solid\", { name = \"door\", Transform = { x = 10, y = 20 } }): each key of a table is a component's name and holds a table of its fields, but for `name`, which holds the entity's name as text. See `frost reference spawn`.",
    )
}

fn type_words(value: &Value) -> &'static str {
    match value {
        Value::F32(_) | Value::F64(_) => "a number",
        Value::U32(_) => "a whole number from 0 to 4294967295",
        Value::I32(_) => "a whole number that fits 32 bits",
        Value::Bool(_) => "true or false",
        Value::Str(_) => "a string",
    }
}

/// Installs the script API into `globals`. Call before the sandbox makes them read-only.
pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    // `library` runs a library the host was given, in an environment of its own, and
    // returns what it returns. It reads no file: the name is looked up among the
    // libraries, and every call runs the library again, so two scripts share nothing.
    // A name that starts with `./` or `../` is from the folder of the file that calls
    // `library`; any other is as the project file writes it.
    let ctx = Rc::clone(context);
    let library = lua.create_function(move |lua, name: LuaString| {
        let _timed = timed(lua, "library");
        let name = name.to_str()?;
        let from = caller(lua);
        let wanted = library_path(&name, from.as_deref());
        let (known, source) = {
            let ctx = ctx.borrow();
            let found = ctx
                .libraries
                .iter()
                .find(|(known, _)| *known == *name)
                .or_else(|| ctx.libraries.iter().find(|(known, _)| library_path(known, None) == wanted));
            found.map(|(known, source)| (known.clone(), source.clone())).ok_or_else(|| {
                let names: Vec<&str> = ctx.libraries.iter().map(|(known, _)| known.as_str()).collect();
                let have = if names.is_empty() { "none".to_owned() } else { names.join(", ") };
                let read = match &from {
                    Some(from) if wanted != *name => format!(" (from {from}, that is \"{wanted}\")"),
                    _ => String::new(),
                };
                mlua::Error::runtime(format!(
                    "there is no library named \"{}\"{read}. The project's libraries: {have}. A library is a Luau file the project file lists under `libraries`, named by the path written there, or from the folder of the file that takes it in with `./` or `../`. See `frost reference library`.",
                    &*name
                ))
            })?
        };
        let environment = lua.create_table()?;
        let fallback = lua.create_table()?;
        fallback.raw_set("__index", lua.globals())?;
        environment.set_metatable(Some(fallback))?;
        crate::math::safe(&environment);
        // Named as the project writes it, so the names it takes in with `./` are from its folder.
        ctx.borrow_mut().loading(&known, &source);
        let chunk = lua.load(source).set_name(format!("={known}")).set_environment(environment);
        let chunk = chunk.into_function()?;
        #[cfg(feature = "debug")]
        if let Some(taken) = &mut ctx.borrow_mut().taken {
            taken.push((known.clone(), chunk.clone()));
        }
        chunk.call::<LuaValue>(())
    })?;
    // `require` is Luau's own spelling of the same: one function, two names.
    globals.raw_set("require", library.clone())?;
    globals.raw_set("library", library)?;

    // `data` hands a script a data file's values as a new plain table: a TOML file the
    // project lists under `data`, read when the game loaded. Every call makes a new table,
    // so a script that changes it changes only its own. Names as `library` takes them.
    let ctx = Rc::clone(context);
    let data = lua.create_function(move |lua, name: LuaString| {
        let name = name.to_str()?;
        let from = caller(lua);
        let wanted = library_path(&name, from.as_deref());
        let ctx = ctx.borrow();
        let found = ctx
            .data
            .iter()
            .find(|(known, _)| *known == *name)
            .or_else(|| ctx.data.iter().find(|(known, _)| library_path(known, None) == wanted));
        let Some((_, values)) = found else {
            let names: Vec<&str> = ctx.data.iter().map(|(known, _)| known.as_str()).collect();
            let have = if names.is_empty() { "none".to_owned() } else { names.join(", ") };
            let read = match &from {
                Some(from) if wanted != *name => format!(" (from {from}, that is \"{wanted}\")"),
                _ => String::new(),
            };
            return Err(mlua::Error::runtime(format!(
                "there is no data file named \"{}\"{read}. The project's data files: {have}. A data file is a TOML file the project file lists under `data`, named by the path written there, or from the folder of the file that reads it with `./` or `../`. See `frost reference data`.",
                &*name
            )));
        };
        let table = lua.create_table()?;
        crate::state::fill(lua, &table, values)?;
        Ok(table)
    })?;
    globals.raw_set("data", data)?;

    let ctx = Rc::clone(context);
    let get = lua.create_function(move |lua, (entity, component, field): (f64, LuaString, LuaString)| {
        let ctx = ctx.borrow();
        let (entity, component) = (ctx.entity(entity)?, ctx.component(&component)?);
        let world = ctx.world()?;
        // A field named before is read by its place; anything else, and every mistake,
        // goes the long way, which has the words for it.
        let known = ctx.names.borrow_mut().field(world, component, &field);
        match known.and_then(|field| world.value(entity, field)) {
            Some(value) => to_lua(lua, value),
            None => to_lua(lua, world.get(entity, component, &field.to_str()?).map_err(world_error)?),
        }
    })?;
    globals.raw_set("get", get)?;

    // An entity that is gone has nothing: `has` answers false for it, as `despawn` does.
    let ctx = Rc::clone(context);
    let has = lua.create_function(move |_, (entity, component): (f64, LuaString)| {
        let ctx = ctx.borrow();
        let component = ctx.component(&component)?;
        Ok(ctx.entity(entity).is_ok_and(|entity| ctx.world().is_ok_and(|world| world.has(entity, component))))
    })?;
    globals.raw_set("has", has)?;

    let ctx = Rc::clone(context);
    let spawn = lua.create_function(move |lua, parts: Variadic<LuaValue>| {
        let _timed = timed(lua, "spawn");
        let mut ctx = ctx.borrow_mut();
        ctx.sign(lua);
        // Read everything first, so a mistake spawns nothing. A table's components and
        // fields are taken in the order of their names: the same on every machine.
        let mut made: Vec<(ComponentId, Vec<(String, LuaValue)>)> = Vec::new();
        let mut called: Option<String> = None;
        for part in parts.iter() {
            match part {
                LuaValue::String(name) => made.push((ctx.component(name)?, Vec::new())),
                LuaValue::Table(values) => {
                    let mut components = Vec::new();
                    for pair in values.pairs::<LuaString, LuaValue>() {
                        match pair.map_err(|_| spawn_shape())? {
                            // `name` with a text is the entity's name, not a component.
                            (key, LuaValue::String(name)) if key.as_bytes() == b"name" => {
                                called = Some(name.to_str()?.to_owned());
                            }
                            (key, LuaValue::Table(fields)) => components.push((key, fields)),
                            _ => return Err(spawn_shape()),
                        }
                    }
                    components.sort_by_cached_key(|(name, _)| name.as_bytes().to_vec());
                    for (name, fields) in components {
                        let mut fields = fields
                            .pairs::<String, LuaValue>()
                            .collect::<Result<Vec<_>>>()
                            .map_err(|_| spawn_shape())?;
                        fields.sort_by(|a, b| a.0.cmp(&b.0));
                        made.push((ctx.component(&name)?, fields));
                    }
                }
                _ => return Err(spawn_shape()),
            }
        }
        let world = ctx.world_mut()?;
        let entity = world.spawn();
        let named = called.map_or(Ok(()), |name| world.name(entity, &name).map_err(world_error));
        let filled = named.and_then(|()| {
            made.iter().try_for_each(|(component, fields)| {
                world.insert(entity, *component).map_err(world_error)?;
                // A preset is written first, so what is written beside it changes it.
                let schema = world.schema(*component);
                let preset = schema.preset_field().map(|at| schema.fields()[at].name.clone());
                let is_preset = |field: &String| Some(field) == preset.as_ref();
                let given = fields.iter().filter(|(field, _)| is_preset(field));
                given
                    .chain(fields.iter().filter(|(field, _)| !is_preset(field)))
                    .try_for_each(|(field, written)| write(world, entity, *component, field, written))
            })
        });
        if let Err(error) = filled {
            world.despawn(entity);
            return Err(error);
        }
        ctx.number(entity)
    })?;
    globals.raw_set("spawn", spawn)?;

    let ctx = Rc::clone(context);
    let despawn = lua.create_function(move |lua, entity: f64| {
        let _timed = timed(lua, "despawn");
        let mut ctx = ctx.borrow_mut();
        let entity = ctx.entity(entity);
        // Who let it go is kept, for `blame.gone`.
        ctx.sign(lua);
        let world = ctx.world_mut()?;
        Ok(entity.is_ok_and(|entity| world.despawn_with_nodes(entity)))
    })?;
    globals.raw_set("despawn", despawn)?;

    let ctx = Rc::clone(context);
    let find = lua.create_function(move |lua, name: LuaString| {
        let _timed = timed(lua, "find");
        let mut ctx = ctx.borrow_mut();
        let named = ctx.world()?.named(&name.to_str()?);
        match named {
            Some(entity) => ctx.number(entity).map(Some),
            None => Ok(None),
        }
    })?;
    globals.raw_set("find", find)?;

    // `keeps_things { "bits.*.e" }`: which numbers the script keeps in `state` are things.
    let ctx = Rc::clone(context);
    let keeps_things = lua.create_function(move |_, paths: LuaValue| {
        let mut ctx = ctx.borrow_mut();
        let refused = |why: &str| mlua::Error::runtime(format!("keeps_things {why}"));
        let Some(keeps) = ctx.keeps.as_mut() else {
            return Err(refused("is called at a script's top level, as it loads: it says what the script keeps, once"));
        };
        let LuaValue::Table(paths) = paths else {
            return Err(refused("takes a list of paths of state: keeps_things { \"hero\", \"bits.*.e\" }"));
        };
        for path in paths.sequence_values::<LuaValue>() {
            let path = match path? {
                LuaValue::String(path) => path.to_str()?.to_owned(),
                _ => return Err(refused("takes a list of paths of state, each a text: keeps_things { \"hero\", \"bits.*.e\" }")),
            };
            let plain = |part: &str| part == "*" || (!part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
            if !path.split('.').all(plain) {
                return Err(refused(&format!("was given \"{path}\": a path is keys of state with a dot between, `*` for any key, as \"bits.*.e\"")));
            }
            if !keeps.contains(&path) {
                keeps.push(path);
            }
        }
        Ok(())
    })?;
    globals.raw_set("keeps_things", keeps_things)?;

    // The base library's `print` writes to standard output, which belongs to the program
    // (`frost serve` speaks its protocol there). Scripts print to standard error instead.
    let tostring: mlua::Function = globals.raw_get("tostring")?;
    let ctx = Rc::clone(context);
    let print = lua.create_function(move |lua, values: Variadic<LuaValue>| {
        let words = values.iter().map(|value| tostring.call::<String>(value)).collect::<Result<Vec<_>>>()?;
        let line = words.join("\t");
        let ctx = &mut *ctx.borrow_mut();
        if let Some(printed) = &mut ctx.printed {
            // The Luau function that called `print`: the nearest one up the stack, past
            // a `pcall` or the like that `print` was handed to.
            let place = (1..8).find_map(|level| {
                lua.inspect_stack(level, |caller| {
                    let at = caller.current_line().and_then(|line| u32::try_from(line).ok())?;
                    Some((caller.source().short_src.map(|file| file.into_owned()), Some(at)))
                })?
            });
            let (file, at) = place.unwrap_or_default();
            if ctx.looks && printed.len() == crate::Pilot::PRINTED {
                printed.remove(0);
            }
            printed.push(crate::prints::Printed { file, line: at, text: line.clone() });
        }
        crate::prints::print_line(&line);
        Ok(())
    })?;
    globals.raw_set("print", print)?;

    // `scene.load` only notes the name: the world is changed after the step, by whoever
    // owns the scenes, so a script never sees a world that is half one scene.
    let ctx = Rc::clone(context);
    let load = lua.create_function(move |lua, name: LuaString| {
        let mut ctx = ctx.borrow_mut();
        ctx.sign(lua);
        let world = ctx.world()?;
        let by = world.tracking().then(|| world.writer());
        ctx.scene = Some(name.to_str()?.to_owned());
        ctx.scene_by = by;
        Ok(())
    })?;
    let ctx = Rc::clone(context);
    let name = lua.create_function(move |lua, ()| lua.create_string(&ctx.borrow().current))?;
    let scene = lua.create_table()?;
    scene.raw_set("load", load)?;
    scene.raw_set("name", name)?;
    globals.raw_set("scene", scene)?;

    install_events(lua, globals, context)?;
    crate::input::install(lua, globals, context)?;
    install_random(lua, globals, context)
}

/// Adds `world.checksum()`: the whole game's last completed checksum, supplied at the
/// simulation boundary (`checksum.rs` says when it is kept).
pub(crate) fn install_checksum(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let world = lua.create_table()?;
    let context = Rc::clone(context);
    world.set(
        "checksum",
        lua.create_function(move |_, ()| {
            let context = context.borrow();
            context.world()?;
            let sum = context.checksum.ok_or_else(|| mlua::Error::runtime(crate::checksum::UNKEPT))?;
            Ok(format!("{sum:016x}"))
        })?,
    )?;
    globals.set("world", world)
}

/// `send(name, entity?, value?)` and `events(name)`: the world's event queue.
fn install_events(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let ctx = Rc::clone(context);
    let send = lua.create_function(move |_, (name, entity, value): (LuaString, Option<f64>, LuaValue)| {
        let mut ctx = ctx.borrow_mut();
        let entity = entity.map(|entity| ctx.entity(entity)).transpose()?;
        let value = match &value {
            LuaValue::Nil => None,
            LuaValue::Boolean(x) => Some(Value::Bool(*x)),
            LuaValue::String(x) => Some(Value::Str(x.to_str()?.to_owned())),
            other => Some(number(other).map(|x| Value::F32(x as f32)).ok_or_else(|| {
                mlua::Error::runtime(format!(
                    "an event carries a number, true or false, a string or nothing, but was given a {}.",
                    type_name(other)
                ))
            })?),
        };
        let world = ctx.world_mut()?;
        let id = world.declare_event(&name.to_str()?);
        world.send(id, entity, value);
        Ok(())
    })?;
    globals.raw_set("send", send)?;

    let ctx = Rc::clone(context);
    let events = lua.create_function(move |lua, name: LuaString| {
        let _timed = timed(lua, "events");
        let mut ctx = ctx.borrow_mut();
        let name = name.to_str()?;
        let name = match crate::rules::event(&name) {
            Some(new) => {
                crate::renamed::said(
                    lua,
                    &mut ctx,
                    &format!("events(\"{}\")", &*name),
                    &format!("events(\"{new}\")"),
                );
                new.to_owned()
            }
            None => name.to_owned(),
        };
        let world = ctx.world()?;
        let queued: Vec<_> =
            world.events().iter().filter(|e| world.event_name(e.id) == name).cloned().collect();
        let list = lua.create_table()?;
        for event in queued {
            let row = lua.create_table()?;
            if let Some(entity) = event.entity {
                row.raw_set("entity", ctx.number(entity)?)?;
            }
            if let Some(other) = event.other {
                row.raw_set("other", ctx.number(other)?)?;
            }
            if let Some(value) = event.value {
                row.raw_set("value", to_lua(lua, value)?)?;
            }
            list.raw_push(row)?;
        }
        Ok(list)
    })?;
    globals.raw_set("events", events)
}

/// Replaces `math.random` with the world's seeded source and removes `math.randomseed`,
/// so a script cannot draw a number the replay does not reproduce.
fn install_random(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    let ctx = Rc::clone(context);
    let random = lua.create_function(move |lua, (first, second): (Option<f64>, Option<f64>)| {
        let mut ctx = ctx.borrow_mut();
        // While the world keeps its writers, the line that draws is kept as one (`drawing`).
        ctx.sign(lua);
        crate::math::drawn(ctx.world_mut()?.drawing(), first, second)
    })?;
    let math: Table = globals.raw_get("math")?;
    math.raw_set("random", random)?;
    math.raw_set("randomseed", LuaValue::Nil)
}

#[cfg(test)]
mod tests {
    use super::library_path;

    #[test]
    fn a_library_name_with_dots_is_from_the_folder_of_the_file_that_takes_it_in() {
        assert_eq!(library_path("./num.luau", Some("rush/sim.luau")), "rush/num.luau");
        assert_eq!(library_path("../kit.luau", Some("rush/sim/more.luau")), "rush/kit.luau");
        assert_eq!(library_path("./maths/num.luau", Some("../shared/kit.luau")), "../shared/maths/num.luau");
        assert_eq!(library_path("./kit.luau", Some("main.luau")), "kit.luau");
        // Any other name is as the project writes it, `.` and `..` worked out.
        assert_eq!(library_path("rush/num.luau", Some("x/y.luau")), "rush/num.luau");
        assert_eq!(library_path("rush/./sim/../num.luau", None), "rush/num.luau");
        assert_eq!(library_path("../lib/kit.luau", None), "../lib/kit.luau");
    }
}
