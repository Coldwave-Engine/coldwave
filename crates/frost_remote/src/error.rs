//! Everything a session can refuse, as one error type. Each error has a stable code;
//! errors raised by a lower crate keep the code that crate gave them.

use std::path::{Path, PathBuf};

use frost_core::WorldError;
use frost_gfx::GfxError;
use frost_platform::{slashed, PlatformError};
use frost_scene::SceneError;
#[cfg(feature = "script")]
use frost_script::ScriptError;

#[cfg(feature = "protocol")]
use crate::catalogue::Trust;
use crate::project::ProjectError;

mod atlas;
mod said;

/// The code of its own a picture's or a model's `reason` has: a JPEG refused (`E0534`), a
/// packed buffer view (`E0537`), a KTX2 picture (`E0538`) or a KTX2 picture where the game
/// asks for a plain one (`E0539`), a model's rig file (`E0609`), or a shape file (`E0610` to `E0612`). Only a program that reads one
/// says so: in a player with none of them this is never any and none of it is built.
#[cfg(feature = "basis")]
fn coded(reason: &str) -> Option<&'static str> {
    Some(frost_assets::refusal_code(reason)).filter(|code| {
        ["E0534", "E0537", "E0538", "E0539", "E0609", "E0610", "E0611", "E0612"].contains(code)
    })
}
#[cfg(not(feature = "basis"))]
const fn coded(_: &str) -> Option<&'static str> {
    None
}
pub use atlas::AtlasError;

/// Why a session could not be loaded, or a command could not be carried out.
#[derive(Clone, Debug, PartialEq)]
pub enum RemoteError {
    /// A file the game names could not be read.
    Read {
        /// The file.
        path: PathBuf,
        /// What the operating system reported.
        reason: String,
    },
    /// The project file was read but is not a valid project.
    Project {
        /// The project file.
        path: PathBuf,
        /// What is wrong with it.
        error: ProjectError,
    },
    /// The scene file was read but is not a valid scene.
    Scene {
        /// The scene file.
        path: PathBuf,
        /// What is wrong with it.
        error: Box<SceneError>,
    },
    /// A scene puts an entity under itself, in a loop, too deep, or a body under a
    /// parent that places it.
    Parent {
        /// The scene file.
        path: PathBuf,
        /// What is wrong, naming the entities.
        problem: String,
    },
    /// A `Vehicle` that cannot be a car: in a 2D game (`E0459`), on a body that is not a
    /// dynamic one (`E0460`), on a thing with no `Collider` (`E0461`), or made of what a
    /// car cannot be (`E0462`).
    Vehicle {
        /// Which of the four.
        code: &'static str,
        /// The scene file and the line, when a scene's text is what is refused.
        at: Option<(PathBuf, Option<usize>)>,
        /// What is wrong, naming the entity, and what to do instead.
        problem: String,
    },
    /// A component the project declares was refused by the world.
    Declare {
        /// The project file.
        path: PathBuf,
        /// Why the world refused.
        error: WorldError,
    },
    /// The project declares a component of a name the engine owns (one it took after the
    /// game was written, say): E0528.
    EngineOwns {
        /// The project file.
        path: PathBuf,
        /// The name.
        name: String,
        /// The line of the project file it is declared on.
        line: usize,
        /// The revision of CHANGES.md whose entry took the name, when one did.
        since: Option<usize>,
    },
    /// A script did not load, or failed while it ran.
    #[cfg(feature = "script")]
    Script(ScriptError),
    /// An animation could not be stepped.
    #[cfg(feature = "anim")]
    Anim(frost_anim::AnimError),
    /// An emitter's `rate` let go a burst [`frost_core::emit`] refused (`E0560` to
    /// `E0563`): the message, which starts with its code.
    Emit(String),
    /// A clip's `frames` name no frame of its atlas, or more than its events say (E0453).
    ClipFrames {
        /// The project file.
        path: PathBuf,
        /// The line the clip is written on.
        line: Option<usize>,
        /// The clip's name.
        clip: String,
        /// What is wrong, as the end of a sentence about the clip's `frames`.
        problem: String,
    },
    /// The project declares clips, and this program was built without animation.
    NoAnim {
        /// The project file.
        path: PathBuf,
    },
    /// The game is 3D (`space = "3d"`, or a frame graph of meshes, a sky or ambient occlusion), and
    /// this program was built without 3D (a 2D game's player).
    #[cfg(not(feature = "3d"))]
    NoThree {
        /// The project file.
        path: PathBuf,
    },
    /// The game has specks (a text of it names `Emitter` or `Burst`), and this program was
    /// built without them (the player of a game with none).
    #[cfg(not(feature = "specks"))]
    NoSpecks {
        /// The project file.
        path: PathBuf,
    },
    /// The game has fur (a text of it names `Fur`), and this program was built without it
    /// (the player of a game with none).
    #[cfg(not(feature = "fur"))]
    NoFur {
        /// The project file.
        path: PathBuf,
    },
    /// A collider, a body or a mover cannot be simulated as it is written.
    #[cfg(any(feature = "physics", feature = "physics3d"))]
    Physics(frost_physics::PhysicsError),
    /// The interface could not be laid out or stepped.
    #[cfg(feature = "ui")]
    Ui(frost_ui::UiError),
    /// The project has a `[ui]` table, and this program was built without the interface.
    NoUi {
        /// The project file.
        path: PathBuf,
    },
    /// A text style of the project cannot be used.
    #[cfg(feature = "fonts")]
    Font {
        /// The project file.
        path: PathBuf,
        /// What is wrong with it.
        error: frost_render::FontError,
    },
    /// The project declares text styles, and this program was built without fonts.
    NoFonts {
        /// The project file.
        path: PathBuf,
    },
    /// A `Font` in the world asks for a text style the project does not have.
    NoStyle {
        /// Its entity, as an id.
        entity: String,
        /// The name in its `style` field.
        style: String,
        /// The styles the project has.
        styles: Vec<String>,
    },
    /// The project names a script, and this program was built without the script host.
    NoScripts {
        /// The script, as the project wrote it.
        script: String,
    },
    /// The project names a C# script, and this program cannot run C#: it was built
    /// without the `dotnet` feature, or (`export`) the game is being exported, and no
    /// player runs C#.
    NoCsharp {
        /// The script, as the project wrote it.
        script: String,
        /// Whether it is an export that cannot take it.
        export: bool,
    },
    /// The project binds an input action to something that is not a key.
    Key {
        /// The project file.
        path: PathBuf,
        /// The 1-based line of the binding.
        line: Option<usize>,
        /// Why the name is not a key.
        error: PlatformError,
    },
    /// A picture the game names was read but is not a PNG the engine can show (`E0409`),
    /// or, in a tool, is a JPEG it cannot read (`E0534`).
    Image {
        /// The picture's file.
        path: PathBuf,
        /// What is wrong with it.
        reason: String,
    },
    /// A model a `Mesh` names was read but cannot be drawn: not a glTF file the cook reads
    /// (`E0436`), one with a JPEG picture the cook cannot read (`E0534`), or one whose rig
    /// file is wrong (`E0609`).
    Model {
        /// The model's file.
        path: PathBuf,
        /// What is wrong with it.
        reason: String,
    },
    /// The game's light cannot be baked (`E0484`): no still mesh, a grid too large, or a
    /// grid shipped beside the scene that does not read.
    #[cfg(feature = "baked")]
    Baked {
        /// The scene whose light it is.
        path: PathBuf,
        /// What is wrong.
        reason: String,
    },
    /// A ground a `Ground` names cannot be read (`E0490`): not a `.ground.toml` the cook
    /// takes, or its heights not a grey picture it can use.
    Ground {
        /// The ground's file.
        path: PathBuf,
        /// What is wrong with it.
        reason: String,
    },
    /// A budget of the view ring is smaller than what is always on the device (`E0597`):
    /// the floors of the game's pictures, and those always whole.
    Budget {
        /// The project file.
        path: PathBuf,
        /// The bytes always there.
        floors: u64,
        /// The budget's bytes.
        budget: u64,
        /// The largest of them: the picture, and its bytes.
        largest: (String, u64),
    },
    /// The view was not settled in the time `stream.await` was given (`E0598`).
    Awaited {
        /// How many pictures were still to come.
        pending: usize,
        /// One of them.
        first: String,
        /// The milliseconds waited.
        ms: u64,
    },
    /// A scatter a `Scatter` names cannot be read (`E0590`): not a `.scatter.toml` the cook
    /// takes, or its ground or a kind's layer not one it can place on.
    Scatter {
        /// The scatter's file.
        path: PathBuf,
        /// What is wrong with it.
        reason: String,
    },
    /// Things name materials (`E0437`) or passes (`E0449`) the project does not declare,
    /// or two give one its numbers; or a game's own effect or material does not compile
    /// (`E0456`, at its file and line in naga's words); or
    /// a clip of the project's `[poses]` is not as long as the
    /// model's clip of its name (`E0486`); or a `Skin` draws a skin the project has not, or
    /// one bent by a bone no thing is (`E0608`).
    Material {
        /// Which of them.
        code: &'static str,
        /// The project file.
        path: PathBuf,
        /// What is wrong, naming the things.
        reason: String,
    },
    /// A `Mesh` names a model that was not loaded with the game.
    NoModel {
        /// Its entity, as an id.
        entity: String,
        /// The name in its `file` field.
        model: String,
        /// The models that were loaded.
        loaded: Vec<String>,
    },
    /// A `Tints.list` that cannot tint its thing's model: not tints, or a material its
    /// model's parts are not painted with.
    BadTints {
        /// Its entity, as an id.
        entity: String,
        /// The text of its `list` field.
        tints: String,
        /// Why, in words.
        why: String,
    },
    /// A `Tilemap`'s `clips` has an entry that is not a character, `=` and a clip of the
    /// game (`E0589`).
    TileClip {
        /// Its entity, as an id.
        entity: String,
        /// The clip it names, or the entry as written when it names none.
        entry: String,
        /// Whether the entry was written as one, and names a clip the game does not have.
        named: bool,
        /// The game's clips.
        known: Vec<String>,
    },
    /// A `Tilemap` plays a clip of atlas frames one of which its atlas keeps turned or
    /// trimmed, which a tile cannot draw (`E0589`).
    TileFrame {
        /// Its entity, as an id.
        entity: String,
        /// The clip.
        clip: String,
        /// The frame its atlas keeps turned or trimmed.
        frame: String,
    },
    /// A script names a model the game does not load (`frost check`).
    UnlistedModel {
        /// The script.
        script: PathBuf,
        /// The model it names.
        model: String,
        /// The models that are loaded.
        loaded: Vec<String>,
    },
    /// An atlas, or a sprite's frame on one, is wrong: see [`AtlasError`].
    Atlas(Box<AtlasError>),
    /// A sprite or a tilemap names a picture that was not loaded with the game.
    NoImage {
        /// Which of the two names it: "sprite" or "tilemap".
        what: &'static str,
        /// Its entity, as an id.
        entity: String,
        /// The name in its `image` field.
        image: String,
        /// The pictures that were loaded.
        loaded: Vec<String>,
    },
    /// A sound the game lists was read but cannot be played.
    Sound {
        /// The sound's file.
        path: PathBuf,
        /// The sound system's code for what is wrong.
        code: &'static str,
        /// What is wrong and what to do, as the end of a sentence about the file.
        about: String,
    },
    /// A script asked for a sound that was not loaded with the game.
    NoSound {
        /// The name the script gave.
        sound: String,
        /// The sounds that were loaded.
        loaded: Vec<String>,
    },
    /// A script asked `sound.play` for a sound that is decoded as it plays.
    Streamed {
        /// The name the script gave.
        sound: String,
        /// How long the sound is, in whole seconds.
        seconds: u32,
    },
    /// A script asked for a scene that is not one of the game's.
    NoScene {
        /// The name the script gave.
        scene: String,
        /// The scenes the game has.
        loaded: Vec<String>,
    },
    /// A screen (UI 2) that does not compile: its file, the line and column, the code
    /// (`E0492` syntax, `E0493` not in the subset, `E0494` a class, `E0495` a type,
    /// `E0496` the theme, `E0497` a name of the game; `E0498`, a game with no Luau, is
    /// retired: the engine runs every game's screens) and
    /// what is wrong, with the nearest form that works.
    Screen {
        /// The screen's file.
        path: PathBuf,
        /// Its 1-based line.
        line: usize,
        /// Its 1-based column, in characters.
        column: usize,
        /// The stable code.
        code: &'static str,
        /// What is wrong, and what to write instead.
        said: String,
    },
    /// A scene that another includes has an `include` of its own.
    Nested {
        /// The included scene.
        path: PathBuf,
        /// The scene that includes it.
        by: PathBuf,
    },
    /// The project lists a sound, and this program was built without sound.
    NoAudio {
        /// The sound, as the project wrote it.
        sound: String,
    },
    /// The world refused a read or a write.
    World(WorldError),
    /// The graphics device refused.
    Gfx(GfxError),
    /// The local port could not be opened.
    Listen {
        /// The port asked for.
        port: u16,
        /// What the operating system reported.
        reason: String,
    },
    /// A TCP client's first line was not `auth` with the listener's token.
    Token,
    /// A TCP client's first line was `auth` with a hand's token this session never gave.
    HandToken,
    /// A line sent to the server is longer than a server reads.
    TooLong {
        /// The most bytes a line may have.
        limit: usize,
    },
    /// A line sent to the server is not JSON.
    NotJson {
        /// The JSON parser's message.
        reason: String,
    },
    /// A line is JSON but not a JSON-RPC 2.0 request.
    NotARequest {
        /// What is missing or wrong.
        problem: String,
    },
    /// No command or method has this name.
    UnknownCommand {
        /// The name asked for.
        name: String,
    },
    /// A scene or a script was not added to the project (`project.add`, `frost add`): the
    /// name is taken, is not a plain path, or is outside the project.
    Add {
        /// What is wrong and what to do, as whole sentences.
        problem: String,
    },
    /// A scene or a script was not taken back (`project.remove`, `frost remove`): it is not
    /// named, is the starting scene, has changed since it was added, or something names it.
    Remove {
        /// What is wrong and what to do, as whole sentences.
        problem: String,
    },
    /// A file of the game was not renamed (`project.rename`), or a change of the project's
    /// files was not undone or made again (`project.undo`, `project.redo`): the name is
    /// taken (`E0463`), there is no such file (`E0464`), a path is outside the game or not
    /// plain (`E0465`), the ending would change (`E0466`), a place that names the file
    /// cannot be written over (`E0467`), it is a project file that stays where it is
    /// (`E0468`), the game has no files (`E0469`), or there is nothing to undo or a file
    /// has changed since (`E0470`).
    Rename {
        /// The code of the refusal.
        code: &'static str,
        /// What is wrong and what to do, as whole sentences.
        problem: String,
    },
    /// A save was refused: the slot's name, its size, or what was to be kept in it.
    Save {
        /// What is wrong and what to do, as whole sentences.
        problem: String,
    },
    /// A save that was kept could not be read when the game started, so the game
    /// started without it. Reported by `Session::save_problems`; nothing fails for it.
    Unread {
        /// The slot.
        slot: String,
        /// Where the saves are kept, in words.
        place: String,
        /// What is wrong with it, as whole sentences.
        problem: String,
    },
    /// A command's parameters do not match its declaration.
    BadParams {
        /// The command.
        command: String,
        /// What is missing or wrong, and what to send.
        problem: String,
    },
    /// No snapshot is kept under this id.
    NoSnapshot {
        /// The id asked for.
        id: u64,
        /// How many are kept.
        kept: usize,
    },
    /// A tuning value was set to what its entry in the project does not allow.
    Tuning {
        /// The value's name.
        name: String,
        /// What it was to be.
        value: f64,
        /// What it may be, in words.
        range: String,
    },
    /// One more snapshot would be more than the server keeps.
    SnapshotsFull {
        /// How many are kept, and the most that may be.
        kept: (usize, usize),
        /// How many bytes they take with the new one, and the most they may.
        bytes: (usize, usize),
    },
    /// A question about who wrote what, while the world keeps no writers.
    BlameOff,
    /// No living entity has this id or scene name.
    UnknownEntity {
        /// The id or name as given.
        entity: String,
        /// The scene the game is in and the step it is at: an entity of another scene
        /// is not there yet, or no longer.
        scene: String,
        /// The step the game is at.
        step: u64,
    },
    /// A component, input action, player or script is not part of the game.
    UnknownName {
        /// What kind of thing was named: "component", "input action" and so on.
        what: &'static str,
        /// The name as given.
        name: String,
        /// The names that exist.
        known: Vec<String>,
    },
    /// A value does not fit the field it was written to.
    WrongValue {
        /// The field, as `Component.field`.
        field: String,
        /// What the field holds.
        expected: &'static str,
        /// What was given.
        found: String,
    },
    /// The connection was not granted the trust class the command needs.
    #[cfg(feature = "protocol")]
    NotAllowed {
        /// The command.
        command: String,
        /// The class it needs.
        needs: Trust,
    },
    /// A `debug.` command was sent with no debugger attached.
    #[cfg(feature = "debug")]
    NoDebugger {
        /// The command.
        command: &'static str,
    },
    /// The debugger holds a script stopped part way through a step, and something that
    /// needs the step finished was asked for.
    #[cfg(feature = "debug")]
    Stopped {
        /// What was asked for, as a command names it.
        what: &'static str,
        /// The file the script is stopped in.
        file: String,
        /// The line it is stopped on.
        line: u32,
    },
    /// A `debug.` command that reads or moves a stopped script was sent while none is
    /// stopped.
    #[cfg(feature = "debug")]
    NotStopped {
        /// The command.
        command: &'static str,
    },
    /// The stopped script has no such stack frame, or handed out no such reference.
    #[cfg(feature = "debug")]
    NoSuch {
        /// "frame" or "reference".
        what: &'static str,
        /// The number asked for.
        asked: u64,
        /// What to ask instead.
        hint: String,
    },
    /// Text evaluated in a script that was compiled without the names of its locals
    /// failed: most likely it named a local, which is not there to be found.
    #[cfg(feature = "debug")]
    Unnamed {
        /// What the text failed with.
        error: String,
    },
    /// `world.remove` was refused: something else needs the component, and the world
    /// without it would be refused as a scene would. The code is the one that says why.
    #[cfg(feature = "protocol")]
    Needed {
        /// The entity, as a sentence names it.
        entity: String,
        /// The component it keeps.
        component: String,
        /// What the world would be without it.
        because: Box<RemoteError>,
    },
    /// A write of a `world.apply` was refused, and none of them was made.
    #[cfg(feature = "protocol")]
    Applied {
        /// The refused write's place in the list, from 0.
        at: usize,
        /// Why it was refused.
        because: Box<RemoteError>,
    },
    /// A copy of the game could not be named, made or reached (`copies.rs`): there is no
    /// copy of that name (`E0473`), this hand may not name or make that copy (`E0474`),
    /// the command is not one a copy answers (`E0475`), no copy could be made (`E0476`),
    /// lines a copy changed were changed in the game too since its base (`E0477`), a
    /// landing had nothing to land or could not be written (`E0478`), the copies kept are
    /// at their limit (`E0479`), a copy given on is no longer the hand's or cannot be given
    /// to it (`E0480`), or a copy cannot be woken, parked, landed or rebased as it stands
    /// (`E0481`: found with no record, busy, or not loading), or a landing queue asked by a
    /// hand that may not (`E0550`), or a copy queued twice; or what the Stage does not take
    /// (`E0615`).
    #[cfg(feature = "protocol")]
    Copy {
        /// The code of the refusal.
        code: &'static str,
        /// What is wrong and what to do, as whole sentences.
        problem: String,
    },
    /// Many worlds at once refused (`sim.rs`): a batch that cannot be made as asked or a
    /// world of it that does not load (`E0484`), a game in C# (`E0485`), or a command for a
    /// batch when none is started (`E0487`).
    #[cfg(feature = "protocol")]
    Sim {
        /// The code of the refusal.
        code: &'static str,
        /// What is wrong and what to do, as whole sentences.
        problem: String,
    },
    /// A film refused (`crate::film`): a camera file that is wrong at a place (`E0596`), or
    /// that does not fit the run (`E0591`), or a run that is not the recorded one (`E0593`).
    #[cfg(all(feature = "protocol", feature = "render"))]
    Film {
        /// The code of the refusal.
        code: &'static str,
        /// What is wrong and what to do, as whole sentences, after the file, line and
        /// column where it has them.
        problem: String,
    },
    /// What a project's `[playtest]` says does not hold for its game (`playtest.rs`): a
    /// `win` or a `lose` that holds before the first step (`E0613`), a player that cannot
    /// play or that failed (`E0614`), or something it names that the game has not, with
    /// the code that has everywhere.
    #[cfg(feature = "protocol")]
    Playtest {
        /// The code of the refusal.
        code: &'static str,
        /// The project file, or the pilot when it is the pilot's mistake.
        path: PathBuf,
        /// The 1-based line it is on, when it is on one.
        line: Option<usize>,
        /// What is wrong and what to do, as whole sentences.
        problem: String,
    },
    /// A file the project's `[web]` names for the game's page that cannot go there: its loading
    /// page (`E0615`; `loading.rs`), or its script and what that imports (`E0616`;
    /// `page_script.rs`), is not there, is outside the project or is a whole page.
    #[cfg(feature = "protocol")]
    PageFile {
        /// The code of the refusal.
        code: &'static str,
        /// The file that names it: the project file, or the script that imports it.
        path: PathBuf,
        /// The 1-based line it is named on.
        line: Option<usize>,
        /// What is wrong and what to do, as whole sentences.
        problem: String,
    },
    /// Multiplayer refused: a game that cannot be played over a network yet (`E0540` its
    /// put-back is not exact, `E0543` it is in C#, `E0545` it has one player, `E0546` a
    /// late join), settings out of range or no session (`E0544`), another game's files
    /// (`E0541`), worlds that differ (`E0542`), an input that cannot be taken (`E0547`),
    /// an address or a socket (`E0548`), a peer that does not answer (`E0549`), or a
    /// game's menu asking the network of a game with no `[net]` table (`E0565`), a moment
    /// as bytes that does not fit the game (`E0566`) or is not one this engine reads
    /// (`E0567`), a late join to a game whose moment is past a megabyte (`E0568`), or to
    /// a seat whose player left without that seat's token (`E0569`), or a program that
    /// speaks another version of multiplayer's wire (`E0570`).
    /// `E0565` to `E0570` are multiplayer's second range. A relay's (`frost relay`, the
    /// `relay` feature): settings it refuses (`E0583`), a room it refuses (`E0584`) and a
    /// connect token it refuses (`E0585`), a game of more input actions than a relay
    /// carries (`E0588`).
    #[cfg(feature = "net")]
    Net {
        /// The code of the refusal.
        code: &'static str,
        /// What is wrong and what to do, as whole sentences.
        problem: String,
    },
    /// What a copy changed was changed in the game too since its base, in two ways
    /// (`E0477`): the sentence, and each clash as the answer's `data.clashes` gives it
    /// (`{path, thing, part, field, base, ours, theirs, lines, by}`, `copies/land.rs`).
    #[cfg(feature = "protocol")]
    Clashed {
        /// What clashed and what to do, as whole sentences.
        problem: String,
        /// Each clash, as `data.clashes` gives it.
        clashes: Vec<serde_json::Value>,
    },
    /// `change.test` was asked of a program that has not the engine's own test of a
    /// change to hand: a game in a browser, or a program built on this crate alone.
    NoChangeTest,
    /// The test of a change, which the program serving the game carries out, refused:
    /// its stable code and its whole sentence. Also `change.test`'s own refusal of folders
    /// it cannot test (`E0472`): one that is no folder, a `before` with no project file,
    /// folders with a commit, or a game handed to the program (`change.rs`).
    Tool {
        /// The code, as the sentence begins with it.
        code: &'static str,
        /// The sentence.
        message: String,
    },
    /// A change `game.restore {again}` was to make again was refused, and the game is as
    /// it was before the restore.
    #[cfg(feature = "protocol")]
    NotAgain {
        /// The step it was first made at.
        step: u64,
        /// The command that made it.
        command: String,
        /// Why it was refused now.
        because: Box<RemoteError>,
    },
    /// A hand in "plan" asked for a command that is not read-only.
    #[cfg(feature = "protocol")]
    Planning {
        /// The command refused.
        command: String,
        /// What it was asked to do, by the parameters that say it (`step`, `entity`, a
        /// `path`, ...), in the order of the catalogue's `TRIED` list.
        tried: Vec<(&'static str, serde_json::Value)>,
    },
    /// A connection that is not the editor's asked to change a hand's mode: by
    /// `session.mode`, or by a hello asking a planning hand for another mode.
    #[cfg(feature = "protocol")]
    ModeHeld {
        /// The command refused.
        asked: String,
    },
    /// A `view` asked of a 3D game, or an `eye` of a 2D one: each has its own.
    #[cfg(feature = "protocol")]
    NoEye,
    /// Cell validation or residency failed.
    Streaming {
        /// The project or cell file.
        path: PathBuf,
        /// The refusal, starting with its stable code.
        problem: String,
    },
    /// A command panicked. The server caught it and keeps running.
    Internal {
        /// The panic's message.
        reason: String,
    },
    /// An MCP request asked for a protocol revision this server does not speak.
    Version {
        /// The revision asked for.
        requested: String,
        /// The revisions this server speaks.
        supported: Vec<String>,
    },
}

impl RemoteError {
    /// The stable code: `E04xx` for this crate's own errors, otherwise the code of the
    /// crate that raised the error.
    pub fn code(&self) -> &'static str {
        match self {
            RemoteError::Streaming { problem, .. } => match problem.get(..5) {
                Some("E0577") => "E0577",
                Some("E0578") => "E0578",
                Some("E0579") => "E0579",
                _ => "E0576",
            },
            RemoteError::Read { .. } => "E0401",
            RemoteError::Parent { .. } => "E0455",
            RemoteError::Vehicle { code, .. } | RemoteError::Rename { code, .. } => code,
            RemoteError::Project { error, .. } => error.code(),
            RemoteError::Scene { error, .. } => error.code(),
            RemoteError::Declare { error, .. } | RemoteError::World(error) => error.code(),
            #[cfg(feature = "script")]
            RemoteError::Script(error) => error.code(),
            #[cfg(feature = "anim")]
            RemoteError::Anim(error) => error.code(),
            RemoteError::Emit(message) => ["E0560", "E0561", "E0562"]
                .into_iter()
                .find(|code| message.starts_with(code))
                .unwrap_or("E0563"),
            RemoteError::NoAnim { .. } => "E0427",
            #[cfg(not(feature = "3d"))]
            RemoteError::NoThree { .. } => "E0605",
            #[cfg(not(feature = "specks"))]
            RemoteError::NoSpecks { .. } => "E0607",
            #[cfg(not(feature = "fur"))]
            RemoteError::NoFur { .. } => "E0615",
            RemoteError::ClipFrames { .. } => "E0453",
            RemoteError::EngineOwns { .. } => "E0528",
            #[cfg(any(feature = "physics", feature = "physics3d"))]
            RemoteError::Physics(error) => error.code(),
            #[cfg(feature = "ui")]
            RemoteError::Ui(error) => error.code(),
            RemoteError::NoUi { .. } => "E0431",
            #[cfg(feature = "fonts")]
            RemoteError::Font { error, .. } => error.code(),
            RemoteError::NoFonts { .. } => "E0428",
            RemoteError::NoStyle { .. } => "E0429",
            RemoteError::Streamed { .. } => "E0430",
            RemoteError::NoScripts { .. } => "E0407",
            RemoteError::NoCsharp { .. } => "E0482",
            RemoteError::Key { error, .. } => error.code(),
            RemoteError::Gfx(error) => error.code(),
            RemoteError::Listen { .. } => "E0406",
            RemoteError::Image { reason, .. } => coded(reason).unwrap_or("E0409"),
            RemoteError::Model { reason, .. } => coded(reason).unwrap_or("E0436"),
            RemoteError::Ground { .. } => "E0490",
            RemoteError::Scatter { .. } => "E0590",
            RemoteError::Budget { .. } => "E0597",
            RemoteError::Awaited { .. } => "E0598",
            #[cfg(feature = "baked")]
            RemoteError::Baked { .. } => "E0484",
            RemoteError::Material { code, .. } => code,
            RemoteError::Atlas(error) => error.code(),
            RemoteError::NoImage { .. } => "E0420",
            RemoteError::NoModel { .. } => "E0438",
            RemoteError::BadTints { .. } => "E0483",
            RemoteError::TileClip { .. } | RemoteError::TileFrame { .. } => "E0589",
            RemoteError::UnlistedModel { .. } => "E0439",
            RemoteError::Sound { code, .. } => code,
            RemoteError::NoSound { .. } => "E0421",
            RemoteError::NoAudio { .. } => "E0422",
            RemoteError::NoScene { .. } => "E0423",
            RemoteError::Token => "E0424",
            RemoteError::HandToken => "E0458",
            RemoteError::Nested { .. } => "E0426",
            RemoteError::Screen { code, .. } => code,
            RemoteError::TooLong { .. } => "E0425",
            RemoteError::NotJson { .. } => "E0410",
            RemoteError::NotARequest { .. } => "E0411",
            RemoteError::UnknownCommand { .. } => "E0412",
            RemoteError::Add { .. } | RemoteError::Remove { .. } => "E0446",
            RemoteError::Save { .. } => "E0450",
            RemoteError::Unread { .. } => "E0451",
            RemoteError::NoChangeTest => "E0452",
            RemoteError::Tool { code, .. } => code,
            #[cfg(feature = "protocol")]
            RemoteError::Copy { code, .. } => code,
            #[cfg(feature = "protocol")]
            RemoteError::Sim { code, .. } => code,
            #[cfg(all(feature = "protocol", feature = "render"))]
            RemoteError::Film { code, .. } => code,
            #[cfg(feature = "protocol")]
            RemoteError::Playtest { code, .. } | RemoteError::PageFile { code, .. } => code,
            #[cfg(feature = "net")]
            RemoteError::Net { code, .. } => code,
            #[cfg(feature = "protocol")]
            RemoteError::Clashed { .. } => "E0477",
            RemoteError::BadParams { .. } => "E0413",
            RemoteError::UnknownEntity { .. } => "E0414",
            RemoteError::BlameOff => "E0432",
            RemoteError::UnknownName { .. } => "E0415",
            RemoteError::WrongValue { .. } => "E0416",
            #[cfg(feature = "protocol")]
            RemoteError::NotAllowed { .. } => "E0417",
            RemoteError::Version { .. } => "E0418",
            RemoteError::NoSnapshot { .. } => "E0433",
            RemoteError::SnapshotsFull { .. } => "E0434",
            RemoteError::Tuning { .. } => "E0435",
            RemoteError::Internal { .. } => "E0419",
            #[cfg(feature = "protocol")]
            RemoteError::NoEye => "E0449",
            #[cfg(feature = "protocol")]
            RemoteError::Planning { .. } => "E0447",
            #[cfg(feature = "protocol")]
            RemoteError::ModeHeld { .. } => "E0448",
            #[cfg(feature = "protocol")]
            RemoteError::Needed { because, .. }
            | RemoteError::Applied { because, .. }
            | RemoteError::NotAgain { because, .. } => because.code(),
            #[cfg(feature = "debug")]
            RemoteError::NoDebugger { .. } => "E0440",
            #[cfg(feature = "debug")]
            RemoteError::Stopped { .. } => "E0441",
            #[cfg(feature = "debug")]
            RemoteError::NotStopped { .. } => "E0442",
            #[cfg(feature = "debug")]
            RemoteError::NoSuch { .. } => "E0443",
            #[cfg(feature = "debug")]
            RemoteError::Unnamed { .. } => "E0444",
        }
    }

    /// The file the error is about, when there is one. For a script it is the script's
    /// name as the project wrote it.
    pub fn file(&self) -> Option<&Path> {
        match self {
            RemoteError::Streaming { path, .. } => Some(path),
            RemoteError::Read { path, .. }
            | RemoteError::Project { path, .. }
            | RemoteError::Scene { path, .. }
            | RemoteError::Parent { path, .. }
            | RemoteError::Declare { path, .. }
            | RemoteError::EngineOwns { path, .. }
            | RemoteError::NoAnim { path }
            | RemoteError::ClipFrames { path, .. }
            | RemoteError::NoUi { path }
            | RemoteError::NoFonts { path }
            | RemoteError::Image { path, .. }
            | RemoteError::Model { path, .. }
            | RemoteError::Ground { path, .. }
            | RemoteError::Scatter { path, .. }
            | RemoteError::Material { path, .. }
            | RemoteError::UnlistedModel { script: path, .. }
            | RemoteError::Sound { path, .. }
            | RemoteError::Nested { path, .. }
            | RemoteError::Screen { path, .. }
            | RemoteError::Key { path, .. } => Some(path),
            #[cfg(not(feature = "3d"))]
            RemoteError::NoThree { path } => Some(path),
            #[cfg(not(feature = "specks"))]
            RemoteError::NoSpecks { path } => Some(path),
            #[cfg(not(feature = "fur"))]
            RemoteError::NoFur { path } => Some(path),
            RemoteError::Vehicle { at, .. } => at.as_ref().map(|(path, _)| path.as_path()),
            #[cfg(feature = "protocol")]
            RemoteError::Playtest { path, .. } | RemoteError::PageFile { path, .. } => Some(path),
            #[cfg(feature = "fonts")]
            RemoteError::Font { path, .. } => Some(path),
            #[cfg(feature = "script")]
            RemoteError::Script(error) => Some(Path::new(error.file())),
            RemoteError::NoScripts { script } | RemoteError::NoCsharp { script, .. } => {
                Some(Path::new(script))
            }
            RemoteError::NoAudio { sound } => Some(Path::new(sound)),
            RemoteError::Atlas(error) => error.file(),
            _ => None,
        }
    }

    /// The file the error is about as the project names it: its path from `folder`, the
    /// project file's folder, with `/` between its parts on every system. This is what the
    /// protocol reports, so a client sees one name for a file wherever the game was
    /// started from. A file outside the folder keeps its whole path.
    pub fn file_in(&self, folder: &Path) -> Option<String> {
        let file = self.file()?;
        // A script and a sound are already named as the project wrote them.
        let named = match self {
            #[cfg(feature = "script")]
            RemoteError::Script(_) => true,
            RemoteError::NoScripts { .. } | RemoteError::NoCsharp { .. } | RemoteError::NoAudio { .. } => {
                true
            }
            _ => false,
        };
        Some(slashed(if named { file } else { file.strip_prefix(folder).unwrap_or(file) }))
    }

    /// The 1-based line the error points at, when known.
    pub fn line(&self) -> Option<usize> {
        match self {
            RemoteError::Project { error, .. } => error.line(),
            RemoteError::Scene { error, .. } => error.line(),
            #[cfg(feature = "script")]
            RemoteError::Script(error) => error.line(),
            RemoteError::Key { line, .. } => *line,
            RemoteError::EngineOwns { line, .. } => Some(*line),
            RemoteError::Screen { line, .. } => Some(*line),
            RemoteError::ClipFrames { line, .. } => *line,
            RemoteError::Vehicle { at, .. } => at.as_ref().and_then(|(_, line)| *line),
            #[cfg(feature = "protocol")]
            RemoteError::Playtest { line, .. } | RemoteError::PageFile { line, .. } => *line,
            _ => None,
        }
    }

    /// The JSON-RPC 2.0 error number this error travels under.
    #[cfg(feature = "protocol")]
    pub(crate) fn rpc_code(&self) -> i64 {
        match self {
            RemoteError::NotJson { .. } => -32700,
            RemoteError::NotARequest { .. } | RemoteError::TooLong { .. } => -32600,
            RemoteError::UnknownCommand { .. } => -32601,
            RemoteError::BadParams { .. } => -32602,
            RemoteError::Version { .. } => -32022,
            RemoteError::Internal { .. } => -32603,
            // The request was well formed and the engine refused it: one number, outside
            // the range JSON-RPC reserves. The stable code in `data.code` says why.
            _ => 1,
        }
    }
}

impl std::error::Error for RemoteError {}

#[cfg(test)]
mod tests;
