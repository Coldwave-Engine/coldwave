//! The project file: everything about a game that is not a scene or a script, as TOML.
//! The reference for the format is `reference.md` beside this crate's manifest: this
//! module's documentation includes it and `frost reference` prints it.
#![doc = include_str!("../reference.md")]

use frost_core::{Range, Schema, Value};
use frost_gfx::Filter;
use toml::de::{DeTable, DeValue};
use toml::Spanned;

/// A parsed project file.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Project {
    /// The scene's path, as written.
    pub(crate) scene: String,
    pub(crate) stream: Option<stream::Spec>,
    /// The view ring's keys of `[stream]`: None when it gives none, and everything drawn
    /// is whole.
    pub(crate) view: Option<stream::View>,
    /// The scripts' paths, as written, in step order.
    pub(crate) scripts: Vec<String>,
    /// The other scenes scripts may load, as written.
    pub(crate) scenes: Vec<String>,
    /// `fatal`: the scene a shipped player shows when a script's step fails; one of `scenes`.
    pub(crate) fatal: Option<String>,
    /// The libraries scripts take in, as written.
    pub(crate) libraries: Vec<String>,
    /// The data files scripts read, as written.
    pub(crate) data: Vec<String>,
    /// What the game is called, when it says.
    pub(crate) title: Option<String>,
    /// Pictures to load besides those the scene names, as written.
    pub(crate) images: Vec<String>,
    /// Models to load besides those the scene's meshes name, as written.
    pub(crate) models: Vec<String>,
    /// The text styles, in name order.
    pub(crate) fonts: Vec<FontSpec>,
    /// The terrain sets, each for a tileset picture (`[terrains]`).
    #[cfg(feature = "terrain")]
    pub(crate) terrains: Vec<TerrainSpec>,
    /// The numbers the game is tuned by, in name order.
    pub(crate) tuning: Vec<Tunable>,
    /// The names of the drawing layers (`[layers]`), each with its number, lowest first.
    pub(crate) layers: Vec<(String, i32)>,
    /// The interface's actions and colours, when the project has a `[ui]` table.
    pub(crate) ui: Option<UiSpec>,
    /// The sounds scripts play, as written.
    pub(crate) sounds: Vec<String>,
    /// The game's components, in name order.
    pub(crate) components: Vec<Schema>,
    /// What a model's clips send as they play (`[poses]`), in name order.
    pub(crate) poses: Vec<frost_core::PoseEvents>,
    /// The blends of `[poses]` and the acts of `[acts]`.
    pub(crate) acting: Acting,
    /// Below what parts of the picture's height a model's levels 1 and 2 are drawn, the far
    /// cut in metres (0 none), the band either way of a size, and whether a shadow map
    /// draws a scatter's models by their size in it (`[lods]`).
    pub(crate) lods: ([f32; 2], f32, f32, bool),
    /// Which picture is used where there are two of one (`[pictures]`).
    pub(crate) pictures: Pictures,
    /// The animation clips, in name order.
    #[cfg(feature = "anim")]
    pub(crate) clips: Vec<ClipSpec>,
    /// The project has clips, which this program cannot play.
    #[cfg(not(feature = "anim"))]
    pub(crate) unread_clips: bool,
    /// The 2D skins, in name order (`project/skins.rs`).
    pub(crate) skins: Vec<skins::SkinSpec>,
    /// The line of the project file each of `components` is declared on.
    pub(crate) declared: Vec<usize>,
    /// Whether the game is 2D or 3D (`space`), which decides `Transform`'s fields.
    pub(crate) space: frost_core::Space,
    /// The seed of the random source.
    pub(crate) seed: u64,
    /// The frame's width and height in pixels.
    pub(crate) size: (u32, u32),
    /// What the game asks of the display: `[window] fps` (left out or 0: as many pictures
    /// as the display shows) and `[render] scale` (left out: 1).
    pub(crate) display: frost_core::Display,
    /// `[window] vsync`: whether a picture waits its turn for the display (left out: true).
    pub(crate) vsync: bool,
    /// The colour behind everything, as 0xRRGGBB.
    pub(crate) background: u32,
    /// How pictures are sampled.
    pub(crate) filter: Filter,
    /// In a 3D game, how far a sound played at a thing is heard: whole within the first,
    /// in metres from the camera, nothing past the second (`[sound]`).
    pub(crate) hearing: (f32, f32),
    /// What the sum heard is held under, of full scale (`[sound] limit`); 0: cut off.
    #[cfg(feature = "audio")]
    pub(crate) limit: f32,
    /// What a web export's page shows.
    pub(crate) web: Web,
    /// Whether the project file has a `[web]` table: the game is meant for a browser.
    pub(crate) for_web: bool,
    /// Whether an export carries the source notes and terms beside the files they
    /// describe: `[export] credits = "full"`. Otherwise it writes only `credits.txt`.
    pub(crate) credits_full: bool,
    /// How an export compiles the game's C#: the `[csharp]` table (`project/csharp.rs`).
    pub(crate) csharp: csharp::Csharp,
    /// How the game is played over a network: the `[net]` table.
    pub(crate) net: net::Netted,
    /// The picture a phone shows the app by: `[export] icon`, its path from the project.
    pub(crate) icon: Option<String>,
    /// What the stores are told of the app (`project/export.rs`).
    pub(crate) stores: Stores,
    /// The frame takes the screen's shape (`[window] fit = "fill"`): its height kept, its
    /// width grown (a tall frame: its width kept). Left out: bars beside it.
    pub(crate) fill: bool,
    /// Pixel-perfect 2D (`[window] pixel`): fitted by whole numbers, drawn at its pixels.
    #[cfg(feature = "pixel")]
    pub(crate) pixel: bool,
    /// The frame a recording was made in, when not `[window] size`: `[input] frame`.
    pub(crate) recorded_frame: Option<(u32, u32)>,
    /// The insets a recording was made with (`[input] safe`): left, right, top, bottom.
    pub(crate) recorded_safe: Option<[f32; 4]>,
    /// How far in from the frame's left, right, top and bottom its safe part begins, in its
    /// units, for this run: what `frame.safe()` answers and the interface's anchors keep
    /// clear of. All 0 unless a run is given some (a phone's player, `frost run --safe`, a
    /// recording's `[input] safe`).
    pub(crate) safe: [f32; 4],
    /// `[window] safe = "under"`: the frame is the whole screen, under a phone's notch and
    /// home bar, and `safe` says where they are. `None` when not written (the profile's).
    pub(crate) under: Option<bool>,
    /// Which way up a phone holds the game: `[window] orientation`, `Some(true)` for
    /// "landscape", `Some(false)` for "portrait"; left out, the frame's shape says.
    pub(crate) landscape: Option<bool>,
    /// `[window] orientation = "any"`: a phone holds the game whichever way it is turned.
    pub(crate) any_way: bool,
    /// `[window] splash`: an exported player shows "Made with Coldwave" first. Left out, true.
    pub(crate) splash: bool,
    /// Whether the project has a `[net]` table: it is played over a network.
    pub(crate) netted: bool,
    /// The scene every peer starts in, once every player is in: `[net] start`, or `scene`.
    pub(crate) net_start: Option<String>,
    /// Where the game's own menu hosts and joins when it names no address: `[net] address`.
    pub(crate) net_address: Option<String>,
    /// How many players a game its menu hosts begins with, the others' seats open to late
    /// joiners: `[net] begin_with`, or every player.
    pub(crate) net_begin_with: Option<u8>,
    /// The input action names, in the order written.
    pub(crate) actions: Vec<String>,
    /// How many players have input.
    pub(crate) players: u8,
    /// The recorded input, in the order written.
    pub(crate) recording: Vec<Stretch>,
    /// Window activity at the steps that read it, beside recorded actions.
    pub(crate) activity: crate::activity::Changes,
    /// Script reloads at the steps they were made after, beside recorded actions.
    pub(crate) reloads: Vec<crate::reloaded::Reload>,
    /// The file that holds the recording instead, as the project wrote it.
    pub(crate) recording_file: Option<String>,
    /// The saves the recording starts from, and the game's id.
    pub(crate) saves: crate::saves::Slots,
    pub(crate) id: Option<String>,
    /// What the recorded game comes to: a step, and the world's checksum after it.
    pub(crate) replay: Option<Replay>,
    /// What a play of the game is, for `game.playtest`: the `[playtest]` table.
    #[cfg(feature = "protocol")]
    pub(crate) playtest: Option<playtest::Playtest>,
    /// The keys that drive actions in a window, in action name order.
    pub(crate) keys: Vec<KeyBinding>,
    /// The actions that are told where the pointer is.
    pub(crate) pointer: Option<PointerBinding>,
    /// The finger slots, in the order a finger looks for a free one.
    pub(crate) fingers: Vec<FingerSlot>,
    /// Whether `[input] fingers` is written; else the slots are made from the actions.
    pub(crate) fingers_written: bool,
    /// The actions `[input.keys]` left unbound that were given keys by their names.
    pub(crate) named_keys: Vec<String>,
    /// `[input.touch]`: where a made control goes, by action, as written.
    pub(crate) touch: Vec<(String, touch::Place)>,
    /// How the shown finger slots look: `[input] controls`.
    pub(crate) controls: ControlsLook,
    /// Where the game is played (`profile`), which fills in what the file leaves out, and
    /// whether the file says.
    pub(crate) profile: Profile,
    pub(crate) profile_written: bool,
    /// The named frames the game is judged by, in step order.
    pub(crate) shots: Vec<Shot>,
    /// The `[physics]` table, and whether the file has one.
    pub(crate) physics: Physical,
    pub(crate) physical: bool,
    /// The frame graph the `[render]` table declares; `None` for the implicit one.
    pub(crate) render: Option<frost_gfx::graph::Graph>,
    /// `[render] bloom`: its threshold and strength, added to the graph the engine makes.
    pub(crate) bloom: Option<(f32, f32)>,
    /// `[render] ao`: ambient occlusion's radius in metres and its strength, added to the
    /// graph the engine makes or the game's own.
    pub(crate) ao: Option<(f32, f32)>,
    /// `[render.baked]`: how the game's light is baked; None: it is not. Only in a program
    /// with baked light.
    #[cfg(feature = "baked")]
    pub(crate) baked: Option<baked::Baking>,
    /// `[render] taa`: temporal anti-aliasing's strength, added to the graph the engine
    /// makes or the game's own, after its ambient occlusion and mirror.
    pub(crate) taa: Option<f32>,
    /// `[render] mirror`: a flat mirror's height, materials and target's size.
    #[cfg(feature = "mirror")]
    pub(crate) mirror: Option<(f32, Vec<String>, frost_gfx::graph::Size)>,
    /// `[tiers]`: the game's quality tiers, in the order of their names.
    pub(crate) tiers: Vec<tiers::Tier>,
    /// `[tiers] adapt`: the tiers a live player steps down through, as `Display::tier`
    /// counts them, best first; empty when the game does not ask.
    #[cfg(feature = "adapt")]
    pub(crate) adapt: Vec<u8>,
}

/// One named frame a game is judged by: the picture after `step` steps of the project's
/// recorded input. Its picture is kept as `shots/NAME.png` beside the project file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shot {
    /// What the shot is called, and its picture's file name without `.png`.
    pub name: String,
    /// How many fixed steps have run when it is taken.
    pub step: u64,
    /// Whether the physics is drawn over it (`overlay = "physics"`): every collider,
    /// joint and contact.
    pub overlay: bool,
}

impl Default for Project {
    /// What a bare scene runs with, and what every key left out of a project means.
    fn default() -> Self {
        Self {
            scene: String::new(),
            stream: None,
            view: None,
            scripts: Vec::new(),
            scenes: Vec::new(),
            fatal: None,
            libraries: Vec::new(),
            data: Vec::new(),
            title: None,
            images: Vec::new(),
            models: Vec::new(),
            sounds: Vec::new(),
            components: Vec::new(),
            fonts: Vec::new(),
            #[cfg(feature = "terrain")]
            terrains: Vec::new(),
            tuning: Vec::new(),
            layers: Vec::new(),
            ui: None,
            #[cfg(feature = "anim")]
            clips: Vec::new(),
            poses: Vec::new(),
            acting: Acting::default(),
            lods: ([0.25, 0.08], 0.0, 0.10, false),
            pictures: Pictures { nearest: true, ..Pictures::default() },
            #[cfg(not(feature = "anim"))]
            unread_clips: false,
            skins: Vec::new(),
            declared: Vec::new(),
            seed: 0,
            size: (960, 540),
            display: frost_core::Display::default(),
            vsync: true,
            background: 0x15171c,
            filter: Filter::Nearest,
            hearing: hearing::HEARING,
            #[cfg(feature = "audio")]
            limit: 0.0,
            web: Web::default(),
            for_web: false,
            credits_full: false,
            csharp: csharp::Csharp::default(),
            net: net::Netted::default(),
            icon: None,
            stores: Stores::default(),
            fill: false,
            #[cfg(feature = "pixel")]
            pixel: false,
            recorded_frame: None,
            recorded_safe: None,
            safe: [0.0; 4],
            under: None,
            landscape: None,
            any_way: false,
            splash: true,
            netted: false,
            net_start: None,
            net_address: None,
            net_begin_with: None,
            actions: Vec::new(),
            players: 1,
            recording: Vec::new(),
            activity: Vec::new(),
            reloads: Vec::new(),
            recording_file: None,
            saves: Vec::new(),
            id: None,
            replay: None,
            #[cfg(feature = "protocol")]
            playtest: None,
            keys: Vec::new(),
            pointer: None,
            fingers: Vec::new(),
            fingers_written: false,
            named_keys: Vec::new(),
            touch: Vec::new(),
            controls: ControlsLook::default(),
            profile: Profile::Desktop,
            profile_written: false,
            shots: Vec::new(),
            physics: Physical::PLANE,
            physical: false,
            space: frost_core::Space::Two,
            render: None,
            bloom: None,
            ao: None,
            #[cfg(feature = "baked")]
            baked: None,
            taa: None,
            #[cfg(feature = "mirror")]
            mirror: None,
            tiers: Vec::new(),
            #[cfg(feature = "adapt")]
            adapt: Vec::new(),
        }
    }
}

impl Project {
    /// What is probably a mistake in where the game's name is written: a warning that
    /// starts with its code, or `None`. `title` under `[web]` names only a browser's
    /// tab and loader; the `title` at the top names those too, and the window and the
    /// exported program.
    pub(crate) fn doubled_title(&self) -> Option<String> {
        match (&self.title, &self.web.title) {
            (None, Some(web)) => Some(format!(
                "W0439 the project gives its name only as `title = \"{web}\"` under `[web]`, which names the browser tab and the loader and nothing else: the window and the exported program are named by the folder. Move the line to the top of the file, above the first table; the page is named by it there too."
            )),
            (Some(top), Some(web)) if top == web => Some(format!(
                "W0439 `title = \"{web}\"` is written twice, at the top and under `[web]`. The one at the top names the page too: take the `[web]` line out."
            )),
            _ => None,
        }
    }
}

/// One stretch of recorded input.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stretch {
    /// Last-used device for input labels; false is keyboard/pointer.
    pub(crate) pad: bool,
    /// The device held the player's pointer captured (`player = { .., captured = true }`).
    pub(crate) captured: bool,
    /// The player whose input it is.
    pub(crate) player: u8,
    /// How many fixed steps it lasts.
    pub(crate) steps: u32,
    /// The actions held, each by its position in the project's actions, with its value.
    pub(crate) held: Vec<(usize, f32)>,
}

type Table<'a, 'i> = &'a DeTable<'i>;
pub use replay::{recording_replay, with_replay, Replay, RunSum};

type Item<'a, 'i> = &'a Spanned<DeValue<'i>>;

/// Reads a project file. `Ok(None)` means the text is a bare scene, not a project.
/// What a project file is at a glance, read without the rest of it: its `space` ("2d"
/// when it names none) and how many scenes it lists (`scene` and `scenes`). `None` for a
/// text that is no project file, its `scene` not a string: a scene, a stray file, a text
/// that is not TOML. A project file with a mistake elsewhere is still one.
pub fn outline(text: &str) -> Option<(String, usize)> {
    let root = DeTable::parse(text).ok()?;
    let root = root.get_ref();
    let field =
        |name: &str| root.iter().find(|(key, _)| key.get_ref() == name).map(|(_, value)| value.get_ref());
    field("scene")?.as_str()?;
    let space = field("space").and_then(|space| space.as_str()).unwrap_or("2d").to_owned();
    let scenes = 1 + field("scenes").and_then(|scenes| scenes.as_array()).map_or(0, |scenes| scenes.len());
    Some((space, scenes))
}

/// What a project file asks of the display, read without loading its game: the cap and
/// the scale (`[window] fps`, `[render] scale`), and whether a picture waits for the
/// display (`[window] vsync`). `None` for a text that is no project file or has a mistake.
pub fn display_asked(text: &str) -> Option<(frost_core::Display, bool)> {
    let project = parse(text).ok()??;
    Some((project.display, project.vsync))
}

/// The project file a saved test is a test of, as its `test_of` names it from the folder
/// (`test_of = "game.toml"`): what an editor files the test under. `None` when the key is
/// left out (then the folder's game.toml, as before there was a key) or the text is no
/// project file. It plays nothing differently.
pub fn test_of(text: &str) -> Option<String> {
    let root = DeTable::parse(text).ok()?;
    let root = root.get_ref();
    let field =
        |name: &str| root.iter().find(|(key, _)| key.get_ref() == name).map(|(_, value)| value.get_ref());
    field("scene")?.as_str()?;
    field("test_of")?.as_str().map(str::to_owned)
}

/// Whether a project file has a recorded run (a `replay` table), read without the rest of
/// it: a project file with a mistake elsewhere still says so. False for a text that is no
/// project file.
pub fn recorded(text: &str) -> bool {
    let Ok(root) = DeTable::parse(text) else { return false };
    let root = root.get_ref();
    let field =
        |name: &str| root.iter().find(|(key, _)| key.get_ref() == name).map(|(_, value)| value.get_ref());
    field("scene").is_some_and(|scene| scene.as_str().is_some())
        && field("replay").is_some_and(|replay| replay.is_table())
}

pub(crate) fn parse(text: &str) -> Result<Option<Project>, ProjectError> {
    let root = DeTable::parse(text).map_err(|error| ProjectError::Syntax {
        message: error.message().to_owned(),
        line: error.span().map(|span| line_at(text, span.start)),
    })?;
    let root = root.get_ref();
    if !root.iter().any(|(key, value)| key.get_ref() == "scene" && !value.get_ref().is_table()) {
        return Ok(None);
    }
    let reader = Reader { text };
    reader.only(root, "", &keys::names(keys::ROOT))?;

    let mut project = Project {
        scene: reader.string("scene", find(root, "scene").expect("checked above"))?,
        ..Project::default()
    };
    if let Some(item) = find(root, "stream") {
        reader.stream(item, &mut project)?;
    }
    if let Some(item) = find(root, "profile") {
        project.profile = reader.profile(item)?;
        project.profile_written = true;
    }
    if let Some(item) = find(root, "space") {
        let name = reader.string("space", item)?;
        project.space = frost_core::Space::named(&name).ok_or_else(|| ProjectError::BadValue {
            path: "space".to_owned(),
            problem: format!("is \"{name}\". A game is \"2d\" (the same as leaving it out) or \"3d\"."),
            line: reader.line(item.span().start),
        })?;
    }
    if let Some(item) = find(root, "scripts") {
        project.scripts = reader.strings("scripts", item)?;
    }
    if let Some(item) = find(root, "scenes") {
        project.scenes = reader.strings("scenes", item)?;
    }
    reader.fatal(find(root, "fatal"), &mut project)?;
    if let Some(item) = find(root, "shots") {
        project.shots = reader.shots(item)?;
    }
    match (find(root, "replay"), find(root, "checkpoints").or(find(root, "work"))) {
        (Some(item), _) => {
            project.replay = Some(reader.replay(item, find(root, "checkpoints"), find(root, "work"))?)
        }
        (None, Some(item)) => {
            let key = if find(root, "checkpoints").is_some() { "checkpoints" } else { "work" };
            return Err(ProjectError::BadValue {
                path: key.to_owned(),
                problem: format!("is here with no `replay` beside it. It is of steps of a replay: write `replay = {{ steps = 600, checksum = \"0000000000000000\" }}` and run `frost test --write`, or take `{key}` out."),
                line: reader.line(item.span().start),
            });
        }
        (None, None) => {}
    }
    #[cfg(feature = "protocol")]
    {
        project.playtest = find(root, "playtest").map(|item| reader.playtest(item)).transpose()?;
    }
    if let Some(item) = find(root, "libraries") {
        project.libraries = reader.strings("libraries", item)?;
    }
    if let Some(item) = find(root, "data") {
        project.data = reader.strings("data", item)?;
    }
    project.title = find(root, "title").map(|item| reader.string("title", item)).transpose()?;
    if let Some(item) = find(root, "seed") {
        project.seed = reader.whole("seed", item, 0, u64::from(u32::MAX), "a seed")?;
    }
    if let Some(item) = find(root, "images") {
        project.images = reader.strings("images", item)?;
    }
    if let Some(item) = find(root, "models") {
        project.models = reader.strings("models", item)?;
    }
    if let Some(item) = find(root, "sounds") {
        project.sounds = reader.strings("sounds", item)?;
    }
    if let Some(item) = find(root, "components") {
        (project.components, project.declared) = reader.components(item)?;
    }
    // A program built without animation does not carry the reader of clips: it only
    // notes that the project has some, and loading then says what to do (E0427).
    #[cfg(not(feature = "anim"))]
    {
        project.unread_clips = find(root, "clips").is_some();
    }
    #[cfg(feature = "anim")]
    if let Some(item) = find(root, "clips") {
        project.clips = reader.clips(item)?;
        // A clip's picture is loaded with the game, like one the project lists.
        for clip in &project.clips {
            if !clip.image.is_empty() && !project.images.contains(&clip.image) {
                project.images.push(clip.image.clone());
            }
        }
    }
    if let Some(item) = find(root, "skins") {
        project.skins = reader.skins(item)?;
        // A skin's picture is loaded with the game, as a clip's is.
        for skin in &project.skins {
            if !project.images.contains(&skin.image) {
                project.images.push(skin.image.clone());
            }
        }
    }
    // A 2D game's acts play its sprites' clips, each of which knows its own length.
    #[cfg(feature = "anim")]
    let sprites: Vec<&str> = project.clips.iter().map(|clip| clip.name.as_str()).collect();
    #[cfg(not(feature = "anim"))]
    let sprites: Vec<&str> = Vec::new();
    (project.poses, project.acting) = reader.poses(root, &sprites)?;
    if let Some(item) = find(root, "lods") {
        project.lods = reader.lods(item)?;
    }
    if let Some(item) = find(root, "pictures") {
        project.pictures = reader.pictures(item)?;
    }
    if let Some(item) = find(root, "fonts") {
        project.fonts = reader.fonts(item)?;
    }
    #[cfg(feature = "terrain")]
    if let Some(item) = find(root, "terrains") {
        project.terrains = reader.terrains(item)?;
    }
    if let Some(item) = find(root, "window") {
        reader.window(item, &mut project)?;
    }
    // Pictures in blocks are judged by how they are seen: magnified pixel by pixel, or blended.
    project.pictures.nearest = project.filter == Filter::Nearest;
    project.web.background = project.background;
    if let Some(item) = find(root, "web") {
        reader.web(item, &mut project)?;
    }
    reader.export(root, &mut project)?;
    if let Some(item) = find(root, "csharp") {
        project.csharp = reader.csharp(item)?;
    }
    if let Some(item) = find(root, "net") {
        reader.net(item, &mut project)?;
    }
    if let Some(item) = find(root, "physics") {
        reader.physics(item, &mut project)?;
    }
    if let Some(item) = find(root, "navigation") {
        reader.navigation(item, &mut project)?;
    }
    if let Some(item) = find(root, "sound") {
        reader.hearing(item, &mut project)?;
    }
    if let Some(item) = find(root, "input") {
        reader.input(item, &mut project)?;
    }
    if let Some(item) = find(root, "render") {
        let (graph, [bloom, ao]) = reader.render(item)?;
        #[cfg(feature = "mirror")]
        {
            project.mirror = reader.mirror_of(item, project.space, &graph)?;
        }
        project.taa = reader.taa_of(item, project.space, &graph)?;
        #[cfg(feature = "mirror")]
        let graph = {
            let mut graph = graph;
            graph.raster.ssr = reader.ssr_of(item, project.taa)?;
            graph
        };
        (project.render, project.bloom, project.ao) = (Some(graph), bloom, ao);
        #[cfg(feature = "baked")]
        {
            project.baked = reader.baked_of(item, project.space)?;
        }
        if let Some(scale) = reader.table("render", item).ok().and_then(|table| find(table, "scale")) {
            let asked = f64::from(reader.number("render.scale", scale)?);
            project.display.scale = frost_core::Display::scale_of("it", asked).map_err(|said| {
                let problem = format!("is {asked}, but {said}");
                ProjectError::BadValue {
                    path: "render.scale".to_owned(),
                    problem,
                    line: reader.line(scale.span().start),
                }
            })?;
        }
        let drawn = project.render.as_ref().is_some_and(|graph| !graph.passes.is_empty());
        if ao.is_some() && project.space == frost_core::Space::Two && !drawn {
            return Err(ProjectError::BadValue {
                path: "render.ao".to_owned(),
                problem: "shades the light of a 3D game's meshes, and this game is 2D (`space = \"3d\"` makes one 3D).".to_owned(),
                line: reader.line(item.span().start),
            });
        }
    }
    project.tiers = find(root, "tiers").map(|item| reader.tiers(item)).transpose()?.unwrap_or_default();
    #[cfg(feature = "adapt")]
    {
        project.adapt = find(root, "tiers")
            .map(|item| reader.adapt(item, &project.tiers))
            .transpose()?
            .unwrap_or_default();
    }
    if let Some(item) = find(root, "tuning") {
        project.tuning = reader.tuning(item)?;
    }
    project.layers = find(root, "layers").map(|item| reader.layers(item)).transpose()?.unwrap_or_default();
    if let Some(item) = find(root, "ui") {
        project.ui = Some(reader.ui(item, &project.actions)?);
    }
    project.id = find(root, "id").map(|item| reader.id(item)).transpose()?;
    profile::apply(&mut project, root);
    Ok(Some(project))
}

fn find<'a, 'i>(table: Table<'a, 'i>, key: &str) -> Option<Item<'a, 'i>> {
    table.iter().find(|(k, _)| k.get_ref() == key).map(|(_, value)| value)
}

pub(crate) fn line_at(text: &str, byte: usize) -> usize {
    text[..byte.min(text.len())].bytes().filter(|b| *b == b'\n').count() + 1
}

/// Reads values out of the parsed file, turning what is wrong into an error with a line.
struct Reader<'t> {
    text: &'t str,
}

impl Reader<'_> {
    fn line(&self, byte: usize) -> Option<usize> {
        Some(line_at(self.text, byte))
    }

    fn wrong(&self, path: &str, expected: &'static str, item: Item<'_, '_>) -> ProjectError {
        ProjectError::WrongType {
            path: path.to_owned(),
            expected,
            found: item.get_ref().type_str(),
            line: self.line(item.span().start),
        }
    }

    /// Refuses any key of `table` that is not in `allowed`.
    fn only(&self, table: Table<'_, '_>, prefix: &str, allowed: &[&str]) -> Result<(), ProjectError> {
        match table.iter().find(|(key, _)| !allowed.contains(&&**key.get_ref())) {
            Some((key, _)) => Err(ProjectError::UnknownKey {
                path: format!("{prefix}{}", key.get_ref()),
                allowed: allowed.iter().map(|name| (*name).to_owned()).collect(),
                line: self.line(key.span().start),
            }),
            None => Ok(()),
        }
    }

    /// A whole number from `low` to `high`. `what` names the thing for the message.
    fn whole(
        &self,
        path: &str,
        item: Item<'_, '_>,
        low: u64,
        high: u64,
        what: &str,
    ) -> Result<u64, ProjectError> {
        let written = item.get_ref().as_integer().ok_or_else(|| self.wrong(path, "a whole number", item))?;
        let number = i128::from_str_radix(written.as_str(), written.radix()).ok();
        match number.filter(|number| (i128::from(low)..=i128::from(high)).contains(number)) {
            Some(number) => Ok(number as u64),
            None => Err(ProjectError::BadValue {
                path: path.to_owned(),
                problem: format!(
                    "is {}, but {what} is a whole number from {low} to {high}.",
                    number.map_or_else(|| written.as_str().to_owned(), |number| number.to_string())
                ),
                line: self.line(item.span().start),
            }),
        }
    }

    /// A number, whole or not, that is not infinite.
    fn number(&self, path: &str, item: Item<'_, '_>) -> Result<f32, ProjectError> {
        let number = match item.get_ref() {
            DeValue::Float(x) => x.as_str().parse::<f32>().ok(),
            DeValue::Integer(x) => i64::from_str_radix(x.as_str(), x.radix()).ok().map(|x| x as f32),
            _ => None,
        };
        number.filter(|number| number.is_finite()).ok_or_else(|| self.wrong(path, "a number", item))
    }

    /// Whose input a binding or a recorded stretch is: `player` in `table`, or player 0.
    fn player(&self, path: &str, table: Table<'_, '_>, players: u8) -> Result<u8, ProjectError> {
        let Some(item) = find(table, "player") else { return Ok(0) };
        let path = format!("{path}.player");
        let player = self.whole(&path, item, 0, 255, "a player")?;
        if player >= u64::from(players) {
            return Err(ProjectError::BadValue {
                path,
                problem: format!(
                    "is {player}, but the game has {players} player{}, counted from 0. Set `players` under `[input]` to how many it has.",
                    if players == 1 { "" } else { "s" }
                ),
                line: self.line(item.span().start),
            });
        }
        Ok(player as u8)
    }

    fn string(&self, path: &str, item: Item<'_, '_>) -> Result<String, ProjectError> {
        item.get_ref().as_str().map(str::to_owned).ok_or_else(|| self.wrong(path, "a string in quotes", item))
    }

    fn strings(&self, path: &str, item: Item<'_, '_>) -> Result<Vec<String>, ProjectError> {
        let list = item.get_ref().as_array().ok_or_else(|| self.wrong(path, "a list of strings", item))?;
        list.iter().enumerate().map(|(at, item)| self.string(&format!("{path}[{at}]"), item)).collect()
    }

    fn table<'a, 'i>(&self, path: &str, item: Item<'a, 'i>) -> Result<Table<'a, 'i>, ProjectError> {
        item.get_ref().as_table().ok_or_else(|| self.wrong(path, "a table", item))
    }

    /// The components, and the line each is declared on.
    fn components(&self, item: Item<'_, '_>) -> Result<(Vec<Schema>, Vec<usize>), ProjectError> {
        const EXPECTED: &str = "{ f64 = 0.0 }, { u32 = 0 }, a number, a whole number that fits 32 bits, true or false, a string, { color = 0xRRGGBB }, { entity = \"\" } or { value = 0.0, min = 0, max = 1 }";
        const PARTS: &str = "a table with `f64`, `u32`, `color`, `entity`, or with `value`, `min` and `max`";
        let plain = |written: &DeValue<'_>| match written {
            DeValue::Float(x) => x.as_str().parse().ok().map(Value::F32),
            DeValue::Integer(x) => i32::from_str_radix(x.as_str(), x.radix()).ok().map(Value::I32),
            DeValue::Table(table) if table.len() == 1 => {
                if let Some(value) = find(table, "f64") {
                    match value.get_ref() {
                        DeValue::Float(x) => x.as_str().parse().ok().map(Value::F64),
                        DeValue::Integer(x) => {
                            i64::from_str_radix(x.as_str(), x.radix()).ok().map(|x| Value::F64(x as f64))
                        }
                        _ => None,
                    }
                } else if let Some(value) = find(table, "u32") {
                    value
                        .get_ref()
                        .as_integer()
                        .and_then(|x| i64::from_str_radix(x.as_str(), x.radix()).ok())
                        .and_then(|x| u32::try_from(x).ok())
                        .map(Value::U32)
                } else {
                    None
                }
            }
            DeValue::Boolean(x) => Some(Value::Bool(*x)),
            DeValue::String(x) => Some(Value::Str(x.to_string())),
            _ => None,
        };
        let (mut schemas, mut lines) = (Vec::new(), Vec::new());
        for (name, fields) in self.table("components", item)? {
            let path = format!("components.{}", name.get_ref());
            let mut schema = Schema::new(&**name.get_ref());
            for (field, default) in self.table(&path, fields)? {
                let (field, field_path) = (&**field.get_ref(), format!("{path}.{}", field.get_ref()));
                let DeValue::Table(marked) = default.get_ref() else {
                    let value =
                        plain(default.get_ref()).ok_or_else(|| self.wrong(&field_path, EXPECTED, default))?;
                    schema = schema.field(field, value);
                    continue;
                };
                if find(marked, "f64").is_some() || find(marked, "u32").is_some() {
                    let value = plain(default.get_ref()).ok_or_else(|| {
                        self.wrong(
                            &field_path,
                            "{ f64 = number } or { u32 = whole number from 0 to 4294967295 }",
                            default,
                        )
                    })?;
                    schema = schema.field(field, value);
                    continue;
                }
                if let Some(colour) = find(marked, "color") {
                    self.only(marked, &format!("{field_path}."), &["color"])?;
                    let rgb = self.whole(
                        &format!("{field_path}.color"),
                        colour,
                        0,
                        0xff_ffff,
                        "a colour (0xRRGGBB)",
                    )?;
                    schema = schema.color(field, rgb as i32);
                    continue;
                }
                // A text that names an entity.
                if let Some(named) = find(marked, "entity") {
                    self.only(marked, &format!("{field_path}."), &["entity"])?;
                    schema = schema.entity(field, &self.string(&format!("{field_path}.entity"), named)?);
                    continue;
                }
                // A number with the range it is meant to stay in.
                self.only(marked, &format!("{field_path}."), &keys::names(keys::MARKED))?;
                let part = |key: &str| {
                    let written = find(marked, key).ok_or_else(|| self.wrong(&field_path, PARTS, default))?;
                    match plain(written.get_ref()) {
                        Some(Value::F32(x)) => Ok((Value::F32(x), x)),
                        Some(Value::I32(x)) => Ok((Value::I32(x), x as f32)),
                        Some(Value::F64(x)) => Ok((Value::F64(x), x as f32)),
                        Some(Value::U32(x)) => Ok((Value::U32(x), x as f32)),
                        _ => Err(self.wrong(&format!("{field_path}.{key}"), "a number", written)),
                    }
                };
                let (value, min, max) = (part("value")?.0, part("min")?.1, part("max")?.1);
                let step = find(marked, "step").map(|_| part("step")).transpose()?.map(|step| step.1);
                if min > max || step.is_some_and(|step| step <= 0.0) {
                    return Err(ProjectError::BadValue {
                        path: field_path,
                        problem: "has a range that holds nothing: `min` must not be above `max`, and a `step` is more than 0.".to_owned(),
                        line: self.line(default.span().start),
                    });
                }
                schema = schema.field(field, value).range(field, Range { min, max, step });
            }
            schemas.push(schema);
            lines.push(line_at(self.text, name.span().start));
        }
        Ok((schemas, lines))
    }

    /// `free` says which actions take any value (bound to the pointer's motion); every
    /// other is from -1 to 1.
    fn recording(
        &self,
        item: Item<'_, '_>,
        actions: &[String],
        players: u8,
        free: &[bool],
    ) -> Result<Vec<Stretch>, ProjectError> {
        let path = "input.recording";
        let list = item.get_ref().as_array().ok_or_else(|| self.wrong(path, "a list of tables", item))?;
        let mut stretches = Vec::new();
        for (at, item) in list.iter().enumerate() {
            let path = format!("{path}[{at}]");
            let (mut steps, mut held) = (None, Vec::new());
            let stretch = self.table(&path, item)?;
            let (player, pad, captured) =
                match find(stretch, "player").filter(|item| item.get_ref().as_table().is_some()) {
                    Some(item) => {
                        let hint = self.table(&format!("{path}.player"), item)?;
                        self.only(hint, &format!("{path}.player."), &keys::names(keys::HINT))?;
                        let id = find(hint, "id").ok_or_else(|| self.wrong(&path, "a player id", item))?;
                        let player = self.whole(
                            &format!("{path}.player.id"),
                            id,
                            0,
                            u64::from(players - 1),
                            "a player in this game",
                        )? as u8;
                        let device =
                            find(hint, "device").ok_or_else(|| self.wrong(&path, "a device name", item))?;
                        let pad = match self.string(&format!("{path}.player.device"), device)?.as_str() {
                            "keys" => false,
                            "pad" => true,
                            _ => return Err(self.wrong(&path, "device \"keys\" or \"pad\"", device)),
                        };
                        let captured = match find(hint, "captured") {
                            Some(item) => item.get_ref().as_bool().ok_or_else(|| {
                                self.wrong(&format!("{path}.player.captured"), "true or false", item)
                            })?,
                            None => false,
                        };
                        (player, pad, captured)
                    }
                    None => (self.player(&path, stretch, players)?, false, false),
                };
            for (key, value) in stretch.iter().filter(|(key, _)| key.get_ref() != "player") {
                let key_path = format!("{path}.{}", key.get_ref());
                if key.get_ref() == "steps" {
                    let whole = value
                        .get_ref()
                        .as_integer()
                        .and_then(|x| u32::from_str_radix(x.as_str(), x.radix()).ok());
                    steps =
                        Some(whole.ok_or_else(|| {
                            self.wrong(&key_path, "a whole number of steps, 0 or more", value)
                        })?);
                    continue;
                }
                let Some(action) = actions.iter().position(|name| name == &**key.get_ref()) else {
                    return Err(ProjectError::UnknownKey {
                        path: key_path,
                        allowed: ["steps", "player"]
                            .iter()
                            .map(|key| (*key).to_owned())
                            .chain(actions.iter().cloned())
                            .collect(),
                        line: self.line(key.span().start),
                    });
                };
                let number = match value.get_ref() {
                    DeValue::Float(x) => x.as_str().parse::<f32>().ok(),
                    DeValue::Integer(x) => i64::from_str_radix(x.as_str(), x.radix()).ok().map(|x| x as f32),
                    _ => None,
                };
                let number = number.ok_or_else(|| self.wrong(&key_path, "a number", value))?;
                if !(-1.0..=1.0).contains(&number) && !(free.get(action) == Some(&true) && number.is_finite())
                {
                    return Err(ProjectError::BadValue {
                        path: key_path,
                        problem: format!("is {number}, but an input value is from -1 to 1: an axis, or 1 for a held button."),
                        line: self.line(value.span().start),
                    });
                }
                held.push((action, number));
            }
            let steps =
                steps.ok_or_else(|| ProjectError::NoSteps { path, line: self.line(item.span().start) })?;
            stretches.push(Stretch { player, steps, held, pad, captured });
        }
        Ok(stretches)
    }
}

mod activity;
#[cfg(feature = "baked")]
pub(crate) mod baked;
#[cfg(feature = "anim")]
mod clips;
mod csharp;
mod error;
mod export;
mod fonts;
mod hearing;
mod input;
pub mod keys;
pub(crate) mod layers;
mod lods;
mod net;
mod physics;
mod pictures;
#[cfg(feature = "protocol")]
pub(crate) mod playtest;
mod poses;
mod profile;
mod recording;
mod reloads;
mod render;
mod replay;
mod saves;
mod shots;
mod skins;
#[cfg(feature = "terrain")]
mod terrains;
mod tiers;
mod tuning;
pub(crate) use tuning::Tunable;
#[cfg(test)]
mod tests;
mod touch;
mod ui;
mod web;
mod window;

#[cfg(feature = "anim")]
pub(crate) use clips::{frames_named, ClipSpec};
pub(crate) use csharp::Csharp;
pub use error::ProjectError;
pub(crate) use export::Stores;
pub(crate) use fonts::FontSpec;
pub(crate) use input::unbounded;
pub use input::{ControlsLook, FingerSlot, KeyBinding, PointerBinding};
pub(crate) use net::Netted;
pub(crate) use physics::Physical;
#[cfg(feature = "protocol")]
pub(crate) use pictures::SMALL;
pub use pictures::{pictures_in, pictures_of, Pictures};
pub(crate) use poses::Acting;
pub use profile::{profile_report, Profile};
pub(crate) use recording::recording_text;
pub(crate) use saves::parse_recording;
#[cfg(feature = "terrain")]
pub(crate) use terrains::TerrainSpec;
pub(crate) use ui::UiSpec;
pub use web::Web;

pub(crate) mod stream;
