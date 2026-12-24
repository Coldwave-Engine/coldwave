//! The command catalogue: every protocol command, declared once, in [`CATALOGUE`].
//!
//! A declaration carries the name, the description, the parameters, the result shape, the
//! trust class, the read-only flag and the function that does the work. Everything a
//! client sees is derived from it: the JSON-RPC dispatch ([`call`]), the MCP tool list and
//! its JSON Schemas (`mcp.rs`), the command-line listing and `protocol.snap`
//! ([`listing`], [`describe`]).
//!
//! The declarations are in the files of `catalogue/`, one file a family of commands;
//! this file has what they are made of and the one list that orders them. To add a
//! command, declare it in its family's file, name it in [`CATALOGUE`] where a listing
//! should show it, write its function in `commands.rs`, then regenerate `protocol.snap`.

mod assets;
mod blame;
mod copy;
#[cfg(feature = "debug")]
mod debug;
mod doctor;
#[cfg(feature = "render")]
mod film;
mod game;
mod net;
mod profile;
mod project;
mod reference;
mod save;
mod script;
mod search;
mod session;
mod sim;
mod skills;
mod view;
mod world;

use std::fmt::Write as _;

use serde_json::{json, Map, Value};

use crate::commands as run;
use crate::edit;
use crate::edits::Made;
use crate::error::RemoteError;
use crate::query;
use crate::session::Session;

/// What a command is allowed to touch. A connection is granted one class and may run the
/// commands of that class and of the classes before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Trust {
    /// Looks at the game. Changes nothing in it.
    Read,
    /// Changes the running game: its world, its input, its clock.
    Write,
    /// Runs code the client supplies. Only for a project the user trusts.
    Trusted,
}

impl Trust {
    /// The class as the listing writes it.
    pub fn name(self) -> &'static str {
        match self {
            Trust::Read => "read",
            Trust::Write => "write",
            Trust::Trusted => "trusted-project-only",
        }
    }
}

/// The type of one parameter or one result field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A string.
    Text,
    /// A whole number, zero or more.
    Integer,
    /// A number.
    Number,
    /// A field value: a number, `true`, `false` or a string.
    Scalar,
    /// A list of strings.
    Texts,
    /// A list of whole numbers, each zero or more.
    Integers,
    /// A list of numbers.
    Numbers,
    /// An object.
    Record,
    /// A list of objects.
    Records,
    /// A PNG file as base64 text. Over MCP it travels as an image block instead.
    Png,
}

impl Kind {
    /// The type as the listing writes it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Integer => "integer",
            Kind::Number => "number",
            Kind::Scalar => "value",
            Kind::Texts => "[text]",
            Kind::Integers => "[integer]",
            Kind::Numbers => "[number]",
            Kind::Record => "record",
            Kind::Records => "[record]",
            Kind::Png => "png",
        }
    }

    /// The type as a JSON Schema.
    pub(crate) fn schema(self) -> Value {
        match self {
            Kind::Text => json!({"type": "string"}),
            Kind::Integer => json!({"type": "integer", "minimum": 0}),
            Kind::Number => json!({"type": "number"}),
            Kind::Scalar => json!({"type": ["number", "boolean", "string"]}),
            Kind::Texts => json!({"type": "array", "items": {"type": "string"}}),
            Kind::Integers => {
                json!({"type": "array", "items": {"type": "integer", "minimum": 0}})
            }
            Kind::Numbers => json!({"type": "array", "items": {"type": "number"}}),
            Kind::Record => json!({"type": "object"}),
            Kind::Records => json!({"type": "array", "items": {"type": "object"}}),
            Kind::Png => {
                json!({"type": "string", "contentEncoding": "base64", "contentMediaType": "image/png"})
            }
        }
    }

    fn accepts(self, value: &Value) -> bool {
        match self {
            Kind::Text | Kind::Png => value.is_string(),
            Kind::Integer => value.is_u64(),
            Kind::Number => value.is_number(),
            Kind::Scalar => value.is_number() || value.is_boolean() || value.is_string(),
            Kind::Texts => value.as_array().is_some_and(|items| items.iter().all(Value::is_string)),
            Kind::Integers => value.as_array().is_some_and(|items| items.iter().all(Value::is_u64)),
            Kind::Numbers => value.as_array().is_some_and(|items| items.iter().all(Value::is_number)),
            Kind::Record => value.is_object(),
            Kind::Records => value.as_array().is_some_and(|items| items.iter().all(Value::is_object)),
        }
    }
}

/// One named, typed, described value: a parameter of a command or a field of its result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    /// The name, as the JSON key.
    pub name: &'static str,
    /// The type.
    pub kind: Kind,
    /// Whether a parameter may be left out. Result fields are always present.
    pub optional: bool,
    /// One sentence saying what it is.
    pub about: &'static str,
    /// Concise parameter help for MCP; the full contract stays in `about`.
    pub hint: &'static str,
}

impl Field {
    const fn compact(mut self, hint: &'static str) -> Self {
        self.hint = hint;
        self
    }
}

pub(crate) const fn field(name: &'static str, kind: Kind, about: &'static str) -> Field {
    Field { name, kind, optional: false, about, hint: about }
}

const fn optional(name: &'static str, kind: Kind, about: &'static str) -> Field {
    Field { name, kind, optional: true, about, hint: about }
}

/// A command's parameters, already checked against its declaration.
pub(crate) struct Args<'a>(&'a Map<String, Value>);

impl<'a> Args<'a> {
    /// Parameters one command hands another it carries out (`copy.flush` landing one copy).
    pub(crate) fn of(params: &'a Map<String, Value>) -> Self {
        Args(params)
    }

    /// A text parameter; empty when an optional one was left out.
    pub(crate) fn text(&self, name: &str) -> &'a str {
        self.0.get(name).and_then(Value::as_str).unwrap_or_default()
    }

    /// A parameter as sent, when it was sent.
    pub(crate) fn get(&self, name: &str) -> Option<&'a Value> {
        self.0.get(name)
    }

    /// Every parameter as sent: what one command passes on to another with some changed.
    pub(crate) fn map(&self) -> &'a Map<String, Value> {
        self.0
    }
}

/// One protocol command.
pub struct Command {
    /// The name, namespaced by what it acts on: `game.step`.
    pub name: &'static str,
    /// One line saying what it does.
    pub about: &'static str,
    /// One or two short sentences for tool selection; details stay in `about`.
    pub summary: &'static str,
    /// The trust class a connection needs to run it.
    pub trust: Trust,
    /// Whether it leaves the game exactly as it was.
    pub read_only: bool,
    /// The parameters, sent as one JSON object.
    pub params: &'static [Field],
    /// The fields of the result object.
    pub result: &'static [Field],
    run: fn(&mut Session, &Args) -> Result<Value, RemoteError>,
}

const ENTITY: &str = "The entity's scene name, or its id as world.entities gives it, like \"e3.0\".";
const COMPONENT: &str = "A component name, as world.components lists them.";
const STEP: Field = field("step", Kind::Integer, "How many fixed steps have run.");
const STOPPED: Field = field(
    "stopped",
    Kind::Record,
    "null while the game can step. While a debugger holds a script stopped part way through a step: {file, line, reason}, where it stands and why, as debug.state says them. game.step, game.seek and scene.load are refused with E0441 until a debugger's client lets it go on (debug.continue); everything that reads is answered.",
);
const HITS: Field = field(
    "hits",
    Kind::Records,
    "One {entity, name, kind, tile, node, layer, alpha, coverage, added, fills, box, turned, pass, material} per entity that draws at the pixel, the one in front first; none where only the background shows. kind is the component it draws there with: \"Rect\", \"Sprite\", \"Text\", \"Tilemap\" or \"Shape\"; an entity that draws with two is there twice. A sprite counts only where its picture is not clear, a text where a letter has ink. tile is null, or for a Tilemap {column, row, terrain} of the tile there: column 0 is the left one and row 0 the first line of `rows`; terrain is the cell's character when the set of the map's picture ([terrains], game.info's terrains) draws it as a terrain, else null. node is true for an interface node (an entity with a Node; ui.tree says what it is). layer is the layer it is drawn in. alpha is how much it covers of what is behind it at the pixel, 1 to 255: its colour, its Opacity and its picture there; nothing that covers 0 is listed. coverage is its picture's own alpha at the pixel, 1 to 255, and 255 for what draws with no picture: a client that wants to pass through nearly clear pixels compares this. added is true when it is added to what is behind and hides nothing. fills is the share of the frame, 0 to 1, that the box around everything the entity draws with that component covers: a backdrop is near 1. box is that box, {x, y, w, h} in the frame's pixels with x and y its top-left corner, counted as the pixel asked is: it stands upright around a thing that is turned, is not cut at the frame's edges (x and y may be below 0), need not be whole numbers, and for a Tilemap is around the tiles that touch the frame. turned is for a thing that is turned (a Rotation): {x, y, w, h, angle}, the box around the same, measured along its own sides as it would stand unturned about its own middle and counted as box is, and the turn about that middle in degrees, anticlockwise as the picture shows it, above -180 and up to 180, to three places. Turned so, it is where the thing is drawn, its Scale and Pivot in it: an editor draws it as the thing's outline. turned is null for what is not turned (a whole turn is none), for a Text and a Tilemap, and where what the entity draws with that component is not all turned alike: then box is its outline. pass is the frame graph's pass that draws its layer (render.passes lists them), null when none does; material is what it is drawn with: \"sprite\", the built-in material every quad has. In a 3D game the things themselves come after what the layers draw over the meshes, the nearest first: each thing the ray through the pixel's middle meets between the camera's near plane and its far one, by its Collider as physics.read gives it (kind \"Collider\"), else by the box around its Mesh's model where its parents put it (kind \"Mesh\"); a thing with neither is not met, nor one the ray starts inside. Such a hit has projected true, point, [x, y, z] where the ray meets it in the world, and distance, from the camera to there; its box is around what frame.view's view_projection makes of the box about it, cut at the near plane and the far one only, so a thing that passes the camera has a very large one; layer is 0, alpha and coverage 255, tile and turned null, pass the meshes' pass for a thing with a Mesh and else null, material its Mesh's or null; box, fills, point and distance are to three places. It also has part: for kind \"Mesh\", {index, mesh, primitive, material, point, distance}, the first triangle of the model the same ray meets, whichever way it faces, as the model stands in its file (nothing moves its corners): index the part among the model's parts as they are drawn (its primitives of one material are one part), mesh the name of the mesh the triangle came from (its node's name in the glTF file, else its mesh's, else \"mesh N\"), primitive that primitive's place in the mesh, material its material's name in the file (\"material N\" where the file names none, null for a primitive with no material), point and distance where the triangle is met, at or behind where the box is; null when the ray is in the box and meets no triangle, so nothing of the model is drawn at the pixel, and null for kind \"Collider\".",
);
const CHECKSUM: Field = field(
    "checksum",
    Kind::Text,
    "The world's checksum at this step, 16 hex digits: what frost run prints as `world checksum`. Equal checksums mean equal worlds, on any machine. A project's `replay` holds another number, the checksum of a whole run (`run checksum`), which sums the world at every step.",
);

/// Every command, in the order every listing shows them. Each is declared in the file
/// of its family, under `catalogue/`.
pub static CATALOGUE: &[Command] = &[
    reference::READ,
    reference::SEARCH,
    skills::SEARCH,
    skills::GET,
    reference::TOOLS_MORE,
    game::GAME_INFO,
    game::GAME_CHECK,
    game::GAME_PLAYTEST,
    game::GAME_WARM,
    doctor::DOCTOR,
    game::GAME_STEP,
    game::GAME_SEEK,
    game::GAME_TIME,
    game::GAME_RESET,
    search::SNAPSHOT,
    search::RESTORE,
    search::FORGET,
    search::TRY,
    search::TUNING_SET,
    game::INPUT_SET,
    game::INPUT_CAPTURE,
    game::INPUT_PAGE,
    game::INPUT_KEYS,
    game::INPUT_HISTORY,
    world::STREAM_READ,
    world::STREAM_AWAIT,
    world::WORLD_ENTITIES,
    world::WORLD_REVISION,
    world::WORLD_GET,
    world::WORLD_BONE,
    world::WORLD_SERIES,
    world::WORLD_QUERY,
    world::WORLD_SET,
    world::WORLD_SPAWN,
    world::WORLD_MOVE,
    world::WORLD_DESPAWN,
    world::WORLD_INSERT,
    world::WORLD_REMOVE,
    world::WORLD_APPLY,
    world::WORLD_COMPONENTS,
    search::WORLD_CHECKSUM,
    game::CHANGE_TEST,
    game::CHANGE_PROVE,
    copy::COPY_MAKE,
    copy::COPY_LIST,
    copy::COPY_DROP,
    copy::COPY_LAND,
    copy::COPY_REBASE,
    copy::COPY_LANDED,
    copy::COPY_QUEUE,
    copy::COPY_FLUSH,
    copy::COPY_EVENTS,
    copy::COPY_STAGE,
    copy::COPY_CLAIM,
    copy::COPY_DIFF,
    copy::COPY_PARK,
    copy::COPY_GIVE,
    sim::SIM_START,
    sim::SIM_STEP,
    sim::SIM_READ,
    sim::SIM_DROP,
    #[cfg(feature = "render")]
    film::FILM_CHECK,
    #[cfg(feature = "render")]
    film::FILM_STILL,
    game::SCENE_LOAD,
    script::SCRIPT_RELOAD,
    script::SCRIPT_STATE,
    save::SAVE_LIST,
    save::SAVE_SET,
    project::PROJECT_ADD,
    project::PROJECT_REMOVE,
    #[cfg(feature = "script")]
    project::PROJECT_REFS,
    #[cfg(feature = "script")]
    project::PROJECT_RENAME,
    #[cfg(feature = "script")]
    project::PROJECT_UNDO,
    #[cfg(feature = "script")]
    project::PROJECT_REDO,
    view::FRAME_CAPTURE,
    #[cfg(feature = "show")]
    view::FRAME_SHOW,
    view::FRAME_AT,
    view::FRAME_IN,
    view::FRAME_VIEW,
    view::RENDER_PASSES,
    view::RENDER_REFLECTIONS,
    view::EVENTS_READ,
    search::EVENTS_SINCE,
    view::PHYSICS_READ,
    view::GROUND_AT,
    view::UI_TREE,
    view::UI_FOCUS,
    blame::BLAME_ON,
    blame::BLAME_VALUE,
    blame::BLAME_ENTITY,
    blame::BLAME_GONE,
    blame::BLAME_PIXEL,
    blame::BLAME_INPUT,
    view::AUDIO_REQUESTS,
    assets::ASSETS_FROM,
    assets::ASSETS_SOURCES,
    assets::ASSETS_COOKED,
    #[cfg(feature = "render")]
    assets::ASSETS_PICTURES,
    assets::ASSETS_PICTURE,
    script::SCRIPT_RELOADS,
    #[cfg(feature = "debug")]
    debug::DEBUG_ATTACH,
    #[cfg(feature = "debug")]
    debug::DEBUG_DETACH,
    #[cfg(feature = "debug")]
    debug::DEBUG_BREAKPOINTS,
    #[cfg(feature = "debug")]
    debug::DEBUG_PAUSE,
    #[cfg(feature = "debug")]
    debug::DEBUG_CONTINUE,
    #[cfg(feature = "debug")]
    debug::DEBUG_STEP,
    #[cfg(feature = "debug")]
    debug::DEBUG_STATE,
    #[cfg(feature = "debug")]
    debug::DEBUG_STACK,
    #[cfg(feature = "debug")]
    debug::DEBUG_SCOPE,
    #[cfg(feature = "debug")]
    debug::DEBUG_EXPAND,
    #[cfg(feature = "debug")]
    debug::DEBUG_EVALUATE,
    #[cfg(feature = "script")]
    script::LOG_SINCE,
    #[cfg(feature = "script")]
    script::GRAPH_USES,
    #[cfg(feature = "script")]
    script::SCRIPT_COMPLETE,
    profile::PROFILE_FRAME,
    profile::PROFILE_FRAMES,
    profile::PROFILE_STEPS,
    profile::PROFILE_SUMMARY,
    profile::PROFILE_SPIKES,
    profile::PROFILE_WATCH,
    profile::PROFILE_FLAME,
    profile::PROFILE_AB,
    profile::OPTIMIZE_LEVERS,
    profile::OPTIMIZE_TRY,
    profile::FUSION_INSPECT,
    session::SESSION_HELLO,
    session::SESSION_HANDS,
    session::SESSION_WRITES,
    session::SESSION_MODE,
    session::SESSION_TOKEN,
    net::NET_HOST,
    net::NET_JOIN,
    net::NET_RUN,
    net::NET_CONDITION,
    net::NET_STATUS,
    net::NET_DESYNC,
    net::NET_LEAVE,
];

impl Command {
    /// Runs the command inside another (`world.apply`): its parameters checked as a
    /// client's are, with no trust asked again and no entry of its own in session.hands.
    pub(crate) fn within(
        &self,
        session: &mut Session,
        params: &Map<String, Value>,
    ) -> Result<Value, RemoteError> {
        self.check(params)?;
        (self.run)(session, &Args(params))
    }

    /// Checks a parameter object against the declaration.
    pub(crate) fn check(&self, params: &Map<String, Value>) -> Result<(), RemoteError> {
        let bad = |problem: String| RemoteError::BadParams { command: self.name.to_owned(), problem };
        for (name, value) in params {
            let Some(param) = self.params.iter().find(|param| param.name == name) else {
                let meant = frost_core::meant::did_you_mean(name, self.params.iter().map(|param| param.name));
                return Err(bad(format!(
                    "it has no parameter \"{name}\".{meant} It takes {}.",
                    self.shape(self.params)
                )));
            };
            if !param.kind.accepts(value) {
                return Err(bad(format!(
                    "\"{name}\" must be {}: {}",
                    match param.kind {
                        Kind::Text => "a string",
                        Kind::Integer => "a whole number, zero or more",
                        Kind::Number => "a number",
                        Kind::Scalar => "a number, true, false or a string",
                        Kind::Texts => "a list of strings",
                        Kind::Integers => "a list of whole numbers, each zero or more",
                        Kind::Numbers => "a list of numbers",
                        Kind::Record => "an object",
                        Kind::Records => "a list of objects",
                        Kind::Png => "base64 text",
                    },
                    param.about
                )));
            }
        }
        match self.params.iter().find(|param| !param.optional && !params.contains_key(param.name)) {
            Some(missing) => Err(bad(format!("\"{}\" is missing: {}", missing.name, missing.about))),
            None => Ok(()),
        }
    }

    /// Fields written as `{name: type, name?: type}`.
    fn shape(&self, fields: &[Field]) -> String {
        let fields: Vec<String> = fields
            .iter()
            .map(|field| {
                format!("{}{}: {}", field.name, if field.optional { "?" } else { "" }, field.kind.name())
            })
            .collect();
        format!("{{{}}}", fields.join(", "))
    }

    /// The command's line in the listing and in `protocol.snap`.
    fn line(&self) -> String {
        format!(
            "{} {} -> {} [{}{}] {}",
            self.name,
            self.shape(self.params),
            self.shape(self.result),
            self.trust.name(),
            if self.read_only { ", read-only" } else { "" },
            self.about
        )
    }
}

/// Looks a command up by name.
pub fn find(name: &str) -> Option<&'static Command> {
    CATALOGUE.iter().find(|command| command.name == name)
}

/// The parameters a refused command is told by, in this order, when it was given them:
/// what it was asked to do, for a person to read (`E0447`).
pub(crate) const TRIED: [&str; 13] = [
    "step",
    "steps",
    "entity",
    "component",
    "field",
    "value",
    "name",
    "scene",
    "slot",
    "path",
    "file",
    "from",
    "to",
];

/// A planning hand reads: what it may not do is refused before anything is done, here
/// and in a copy alike (`copies.rs`).
pub(crate) fn planned(
    session: &Session,
    command: &Command,
    params: &Map<String, Value>,
) -> Option<RemoteError> {
    if command.read_only || !session.hands.planning() {
        return None;
    }
    let tried = TRIED.iter().filter_map(|key| Some((*key, params.get(*key)?.clone()))).collect();
    Some(RemoteError::Planning { command: command.name.to_owned(), tried })
}

/// Runs one command for a connection that was granted `granted`.
///
/// This is the one way into a session for every transport: the name is looked up, the
/// trust class is checked, the parameters are checked against the declaration, and only
/// then does the command run.
pub fn call(
    session: &mut Session,
    granted: Trust,
    name: &str,
    params: &Map<String, Value>,
) -> Result<Value, RemoteError> {
    let command = find(name).ok_or_else(|| RemoteError::UnknownCommand { name: name.to_owned() })?;
    if command.trust > granted {
        return Err(RemoteError::NotAllowed { command: name.to_owned(), needs: command.trust });
    }
    command.check(params)?;
    if let Some(refused) = planned(session, command, params) {
        return Err(refused);
    }
    // What the command writes outside a step is this client's, for a world that keeps
    // its writers: the hand its connection said it is.
    session.game.world.writing(crate::blame::client(granted, session.hands.current()));
    // The code a reload replaces, to tell the first line it changes.
    let before = match command.name {
        "script.reload" => {
            params.get("name").and_then(Value::as_str).and_then(|name| crate::hands::running(session, name))
        }
        _ => None,
    };
    let edits = session.game.edits.len();
    let result = crate::next::added(command.name, params, (command.run)(session, &Args(params))?);
    let result = if matches!(command.name, "change.test" | "change.prove") {
        let mut paging = params.clone();
        if command.name == "change.prove" && paging.remove("edits").is_some() {
            let folder = session.folder().join(".frost/prove/edits");
            paging.insert("folder".into(), json!(frost_platform::slashed(&folder)));
        }
        crate::change_page::page(command.name, &paging, result)?
    } else {
        result
    };
    // The changes it made are its, to be made again (`game.restore {again}`).
    let hand = session.hands.current();
    let made =
        || Made { command: command.name, params: params.clone(), result: result.clone(), granted, hand };
    crate::edits::mark(session, edits, made);
    if command.name == "script.reload" {
        crate::hands::kept(session, params);
    }
    let (step, done) =
        (session.steps(), crate::hands::done(session, command.name, params, Some(&result), before));
    session.hands.did(command.name, !command.read_only, params, &result, step, done);
    Ok(result)
}

/// The whole protocol surface as text, one line per command. `protocol.snap` at the top of
/// the repository is exactly this text; a test fails when they differ.
pub fn listing() -> String {
    CATALOGUE.iter().fold(String::new(), |text, command| text + &command.line() + "\n")
}

/// One command in full, for `frost protocol NAME`: its line, then each parameter and result
/// field with its description.
pub fn describe(command: &Command) -> String {
    let mut text = command.line() + "\n";
    for (title, fields) in [("Parameters", command.params), ("Result", command.result)] {
        if !fields.is_empty() {
            let _ = writeln!(text, "\n{title}:");
        }
        for field in fields {
            let name = format!("{}{}", field.name, if field.optional { "?" } else { "" });
            let _ = writeln!(text, "  {name:<10} {:<9} {}", field.kind.name(), field.about);
        }
    }
    text
}
