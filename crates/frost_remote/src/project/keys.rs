//! Every key a project file may have, once: the reader refuses a key that is not here
//! (`Reader::only` is given these lists), and `frost schema --kind project` prints these
//! as JSON Schema, so an editor completes what the reader takes and no other key.
//!
//! A key's [`Kind`] is what an editor is told to expect. It is never tighter than the
//! reader: where the reader takes several forms it says each, and where it is unsure it
//! says [`Kind::Any`]. The reader is what refuses a value; `schema/tests.rs` holds
//! every fixture's project file, and the reference's own example, to what is said here.

/// A key and what is written at it.
pub struct Key {
    /// The key.
    pub name: &'static str,
    /// What is written at it: what `frost schema` says, which a build without the protocol
    /// (a shipped player) has no use for and does not hold.
    #[cfg(feature = "protocol")]
    pub kind: Kind,
}

/// What is written at a key.
#[cfg(feature = "protocol")]
pub enum Kind {
    /// A string.
    Text,
    /// A whole number.
    Whole,
    /// A number, whole or not.
    Number,
    /// True or false.
    Flag,
    /// A whole number that is a colour, `0xRRGGBB`.
    Colour,
    /// A string that is one of these.
    Words(&'static [&'static str]),
    /// A string that is one of the game's `actions` under `[input]`.
    Action,
    /// A string that names a key, a pad's button or stick, or a motion of the pointer:
    /// what `[input.keys]` binds ([`crate::bindable`]).
    Bound,
    /// A list of these.
    List(&'static Kind),
    /// A table of these keys and no other.
    Table(&'static [Key]),
    /// A table of any keys (names the game gives), each holding this.
    Map(&'static Kind),
    /// A table of these keys and, beside them, any of the game's actions, each holding this.
    Actions(&'static [Key], &'static Kind),
    /// Any one of these.
    Either(&'static [Kind]),
    /// Anything: what is here is not said.
    Any,
}

#[cfg(feature = "protocol")]
use Kind::{Action, Actions, Any, Bound, Colour, Either, Flag, List, Map, Number, Table, Text, Whole, Words};

/// A key and its kind. The kind is not so much as built where nothing reads it.
macro_rules! key {
    ($name:expr, $kind:expr) => {
        Key {
            name: $name,
            #[cfg(feature = "protocol")]
            kind: $kind,
        }
    };
}

/// The names of `keys`, as `Reader::only` takes them.
pub(super) fn names(keys: &[Key]) -> Vec<&'static str> {
    keys.iter().map(|key| key.name).collect()
}

#[cfg(feature = "protocol")]
const TEXTS: Kind = List(&Text);
#[cfg(feature = "protocol")]
const WHOLES: Kind = List(&Whole);
#[cfg(feature = "protocol")]
const NUMBERS: Kind = List(&Number);

pub(super) const SHOT: &[Key] =
    &[key!("name", Text), key!("step", Whole), key!("overlay", Words(&["physics"])), key!("player", Whole)];
pub(super) const REPLAY: &[Key] = &[key!("steps", Whole), key!("checksum", Text), key!("engine", Text)];
/// `[playtest]` (`project/playtest.rs`), which only a program with the protocol reads.
#[cfg(feature = "protocol")]
pub(super) const PLAYTEST: &[Key] = &[
    key!("win", Table(GOAL)),
    key!("lose", Table(GOAL)),
    key!("progress", List(&Table(READ))),
    key!("stuck", Whole),
    key!("steps", Whole),
    key!("pilot", Text),
];
/// A goal, as `goal.rs` reads one out of any command.
#[cfg(feature = "protocol")]
pub(super) const GOAL: &[Key] = &[
    key!("scene", Text),
    key!("event", Text),
    key!("field", Text),
    key!("state", Text),
    key!("op", Words(&crate::query::OPS)),
    key!("value", Either(&[Number, Flag, Text])),
    key!("entity", Text),
    key!("script", Text),
];
/// A goal on a value with nothing to compare it with.
#[cfg(feature = "protocol")]
pub(super) const READ: &[Key] =
    &[key!("field", Text), key!("state", Text), key!("entity", Text), key!("script", Text)];
/// What a component's field may be written as in place of a plain default.
pub(super) const MARKED: &[Key] = &[
    key!("color", Colour),
    key!("entity", Text),
    key!("value", Number),
    key!("min", Number),
    key!("max", Number),
    key!("step", Number),
    key!("f64", Number),
    key!("u32", Whole),
];
#[cfg(feature = "protocol")]
const FIELD: Kind = Either(&[Number, Flag, Text, Table(MARKED)]);
#[cfg(any(feature = "anim", feature = "protocol"))]
pub(super) const CLIP_EVENT: &[Key] = &[key!("frame", Whole), key!("name", Text)];
#[cfg(any(feature = "anim", feature = "protocol"))]
pub(super) const CLIP_KEYS: &[Key] =
    &[key!("bone", Text), key!("field", Text), key!("at", NUMBERS), key!("to", Either(&[NUMBERS, TEXTS]))];
#[cfg(any(feature = "anim", feature = "protocol"))]
pub(super) const CLIP: &[Key] = &[
    key!("image", Text),
    key!("frame", WHOLES),
    key!("at", WHOLES),
    key!("count", Whole),
    key!("fps", Number),
    key!("loop", Flag),
    key!("events", List(&Table(CLIP_EVENT))),
    key!("end", Text),
    key!("frames", Either(&[Text, TEXTS])),
    key!("order", Words(&["forward", "reverse", "pingpong"])),
    key!("keys", List(&Table(CLIP_KEYS))),
];
pub(super) const SKIN_BONE: &[Key] =
    &[key!("bone", Text), key!("x", Number), key!("y", Number), key!("weight", Number)];
pub(super) const SKIN_POINT: &[Key] = &[key!("at", NUMBERS), key!("bones", List(&Table(SKIN_BONE)))];
pub(super) const SKIN: &[Key] =
    &[key!("image", Text), key!("points", List(&Table(SKIN_POINT))), key!("triangles", WHOLES)];
pub(super) const POSE_EVENT: &[Key] = &[key!("at", Number), key!("name", Text)];
pub(super) const POSE: &[Key] = &[
    key!("seconds", Number),
    key!("loop", Flag),
    key!("events", List(&Table(POSE_EVENT))),
    key!("by", Either(&[Text, TEXTS])),
    key!("clips", Map(&Either(&[Number, NUMBERS]))),
    key!("from", Text),
    key!("speed", Number),
    key!("phase_by", Text),
    key!("root", Text),
];
pub(super) const GO: &[Key] = &[key!("to", Text), key!("when", Either(&[Text, TEXTS])), key!("fade", Number)];
pub(super) const STATE: &[Key] =
    &[key!("clip", Text), key!("speed", Number), key!("send", Text), key!("go", List(&Table(GO)))];
pub(super) const ACTS: &[Key] =
    &[key!("start", Text), key!("any", List(&Table(GO))), key!("states", Map(&Table(STATE)))];
pub(super) const LODS: &[Key] = &[
    key!("sizes", NUMBERS),
    key!("far", Number),
    key!("band", Number),
    key!("shadows", Flag),
    key!("impostor", Number),
    key!("ground", Number),
];
pub(super) const FONT: &[Key] = &[
    key!("files", TEXTS),
    key!("size", Whole),
    key!("field", Whole),
    key!("slant", Number),
    key!("spacing", Number),
    key!("line", Number),
];
#[cfg(feature = "terrain")]
pub(super) const TERRAIN: &[Key] =
    &[key!("image", Text), key!("match", Words(&["corners", "sides", "both"])), key!("keys", Text)];
pub(super) const THEME: &[Key] = &[
    key!("normal", Colour),
    key!("focus", Colour),
    key!("pressed", Colour),
    key!("off", Colour),
    key!("locked", Colour),
];
pub(super) const UI: &[Key] = &[
    key!("x", Action),
    key!("y", Action),
    key!("accept", Action),
    key!("back", Action),
    key!("press", Action),
    key!("start", Text),
    key!("theme", Table(THEME)),
    key!("fit", Whole),
];
pub(super) const WINDOW: &[Key] = &[
    key!("fps", Whole),
    key!("vsync", Flag),
    key!("size", WHOLES),
    key!("background", Colour),
    key!("filter", Words(&["nearest", "linear"])),
    key!("orientation", Words(&["landscape", "portrait", "any"])),
    key!("fit", Words(&["letterbox", "fill"])),
    key!("safe", Words(&["inside", "under"])),
    key!("pixel", Flag),
    key!("splash", Flag),
];
pub(super) const WEB: &[Key] = &[
    key!("loader", Either(&[Words(&["default", "none"]), Text])),
    key!("title", Text),
    key!("background", Colour),
    key!("accent", Colour),
    key!("pause", Words(&["page", "game"])),
    key!("controls", Words(&["stack", "bar", "none"])),
    key!("script", Text),
];
pub(super) const PICTURES: &[Key] = &[
    key!("use", Words(&["ktx2", "plain"])),
    key!("sprites", Words(&["plain", "blocks"])),
    key!("models", Words(&["plain", "blocks", "small"])),
    key!("plain", TEXTS),
    key!("ktx2", TEXTS),
];
pub(super) const CSHARP: &[Key] =
    &[key!("fusion", Words(&["dotnet", "native"])), key!("web", Words(&["ahead", "simd", "interpreted"]))];
pub(super) const EXPORT: &[Key] = &[
    key!("credits", Words(&["file", "full"])),
    key!("files", Words(&["pack", "loose"])),
    key!("icon", Text),
    key!("icon_background", Colour),
    key!("version", Text),
    key!("build", Whole),
    key!("backup", Flag),
    #[cfg(feature = "timings")]
    key!("timings", Either(&[Flag, Text])),
];
pub(super) const IOS: &[Key] = &[key!("local_network", Text), key!("icon", Text)];
pub(super) const ANDROID: &[Key] = &[key!("keystore", Text), key!("key", Text)];
pub(super) const NET: &[Key] = &[
    key!("delay", Whole),
    key!("window", Whole),
    key!("sync_every", Whole),
    key!("start", Text),
    key!("address", Text),
    key!("relay", Text),
    key!("relay_key", Text),
    key!("begin_with", Whole),
    key!("wait_ms", Whole),
    key!("late_ms", Whole),
];
pub(super) const SOUND: &[Key] = &[key!("near", Number), key!("far", Number), key!("limit", Number)];
/// A 3D game's `[physics]`: a 2D game's is these less the last ([`physics`]).
pub(super) const PHYSICS: &[Key] =
    &[key!("gravity", NUMBERS), key!("unit", Number), key!("substeps", Whole), key!("threads", Whole)];
pub(super) const NAVIGATION: &[Key] = &[
    key!("cell", Number),
    key!("radius", Number),
    key!("budget", Whole),
    key!("height", Number),
    key!("climb", Number),
    key!("slope", Number),
];
pub(super) const TUNED: &[Key] = &[
    key!("value", Number),
    key!("min", Number),
    key!("max", Number),
    key!("step", Number),
    key!("about", Text),
];
pub(super) const TARGET: &[Key] =
    &[key!("format", Words(&["rgba8", "rgba16f", "depth"])), key!("size", Either(&[Text, Whole]))];
pub(super) const MATERIAL: &[Key] = &[
    key!("vertex", Text),
    key!("fragment", Text),
    key!("light", Text),
    key!("on", TEXTS),
    key!("pictures", TEXTS),
    key!("reach", Number),
];
pub(super) const EFFECT: &[Key] = &[key!("file", Text), key!("reads", Whole), key!("pictures", TEXTS)];
pub(super) const BLOOM: &[Key] = &[key!("threshold", Number), key!("strength", Number)];
pub(super) const AO: &[Key] = &[key!("radius", Number), key!("strength", Number)];
pub(super) const TAA: &[Key] = &[key!("strength", Number)];
#[cfg(feature = "mirror")]
pub(super) const MIRROR: &[Key] =
    &[key!("y", Number), key!("materials", TEXTS), key!("size", Either(&[Text, Whole]))];
#[cfg(feature = "mirror")]
pub(super) const SSR: &[Key] = &[];
pub(super) const SKY: &[Key] = &[key!("size", Whole)];
pub(super) const PASS: &[Key] = &[
    key!("name", Text),
    key!("draw", Words(&["layers", "outline", "meshes", "sky"])),
    key!("from", Whole),
    key!("to", Whole),
    key!("effect", Text),
    key!("read", TEXTS),
    key!("into", Text),
    key!("threshold", Number),
    key!("strength", Number),
    key!("depth", Text),
    key!("ink", Colour),
    key!("rim", Colour),
    key!("widths", NUMBERS),
];
/// `[render.baked]` (`project/baked.rs`), in a program with baked light.
#[cfg(feature = "baked")]
pub(super) const BAKED: &[Key] = &[
    key!("spacing", Number),
    key!("rays", Whole),
    key!("glows", Whole),
    key!("bounces", Whole),
    key!("from", NUMBERS),
    key!("to", NUMBERS),
    key!("boxes", List(&Table(BAKED_BOX))),
    key!("moving", TEXTS),
    key!("reflections", Either(&[Words(&["auto"]), List(&Table(BAKED_REFLECTION))])),
    key!("live", Table(BAKED_LIVE)),
    key!("visibility", Flag),
];
#[cfg(feature = "baked")]
pub(super) const BAKED_LIVE: &[Key] = &[key!("probes", Whole), key!("rays", Whole)];
#[cfg(feature = "baked")]
pub(super) const BAKED_REFLECTION: &[Key] =
    &[key!("at", NUMBERS), key!("from", NUMBERS), key!("to", NUMBERS)];
#[cfg(feature = "baked")]
pub(super) const BAKED_BOX: &[Key] = &[key!("from", NUMBERS), key!("to", NUMBERS), key!("spacing", Number)];
pub(super) const RENDER: &[Key] = &[
    key!("targets", Map(&Table(TARGET))),
    key!("passes", List(&Table(PASS))),
    key!("materials", Map(&Table(MATERIAL))),
    key!("effects", Map(&Table(EFFECT))),
    key!("bloom", Table(BLOOM)),
    key!("ao", Table(AO)),
    key!("taa", Table(TAA)),
    #[cfg(feature = "mirror")]
    key!("mirror", Table(MIRROR)),
    #[cfg(feature = "mirror")]
    key!("ssr", Table(SSR)),
    key!("sky", Table(SKY)),
    #[cfg(feature = "baked")]
    key!("baked", Table(BAKED)),
    key!("msaa", Whole),
    key!("cull", Flag),
    key!("samplers", Flag),
    key!("scale", Number),
    key!("shadows", Flag),
    key!("cascades", Whole),
    #[cfg(feature = "3d")]
    key!("lights", Whole),
];
pub(super) const TIER: &[Key] = &[
    key!("fps", Whole),
    key!("scale", Number),
    key!("msaa", Whole),
    key!("bloom", Flag),
    key!("ao", Flag),
    key!("shadows", Flag),
    key!("cascades", Whole),
    #[cfg(feature = "3d")]
    key!("lights", Whole),
];
pub(super) const STREAM: &[Key] = &[
    key!("folder", Text),
    key!("cells", TEXTS),
    key!("size", Number),
    key!("load", Whole),
    key!("drop", Whole),
    key!("followers", TEXTS),
    key!("budget", Whole),
    key!("reach", Either(&[Number, Text])),
    key!("keep", Number),
    key!("ahead", Number),
    key!("memory", Either(&[Whole, Text])),
    key!("device", Either(&[Whole, Text])),
    key!("first", Words(&["floor", "whole"])),
];
pub(super) const HINT: &[Key] = &[
    key!("id", Whole),
    key!("device", Words(&["keys", "pad"])),
    key!("captured", Flag),
    key!("person", Flag),
];
/// A recorded stretch's own keys; every other key of it is an action and its value.
#[cfg(feature = "protocol")]
pub(super) const STRETCH: &[Key] = &[key!("steps", Whole), key!("player", Either(&[Whole, Table(HINT)]))];
pub(super) const BOUND: &[Key] =
    &[key!("player", Whole), key!("key", Bound), key!("negative", Bound), key!("positive", Bound)];
#[cfg(feature = "protocol")]
const BINDING: Kind = Either(&[Bound, Table(BOUND), List(&Either(&[Bound, Table(BOUND)]))]);
pub(super) const POINTER: &[Key] = &[key!("x", Action), key!("y", Action), key!("player", Whole)];
pub(super) const REGION: &[Key] =
    &[key!("x", Number), key!("y", Number), key!("w", Number), key!("h", Number)];
pub(super) const FINGER: &[Key] = &[
    key!("region", Table(REGION)),
    key!("x", Action),
    key!("y", Action),
    key!("press", Action),
    key!("player", Whole),
    key!("stick", Number),
    key!("look", Flag),
    key!("shown", Flag),
    key!("label", Text),
    key!("while_shown", Text),
    key!("while_hidden", Text),
];
pub(super) const CONTROLS: &[Key] = &[key!("color", Colour), key!("alpha", Number), key!("size", Whole)];
/// One focus or visibility transition.
pub(super) const ACTIVITY: &[Key] = &[
    key!("step", Whole),
    key!("event", Words(&["away", "back", "reshaped", "memory", "pad_came", "pad_gone", "page"])),
    key!("safe", NUMBERS),
    key!("player", Whole),
    key!("name", Text),
    key!("said", Any),
];
pub(super) const RELOADS: &[Key] = &[key!("step", Whole), key!("script", Text), key!("source", Text)];
/// What a recording's own file holds, and `[input]` beside its other keys; a recording's
/// own file may also say what its run comes to (`frost test GAME.toml --recordings DIR`).
pub(super) const RECORDED: &[Key] = &[
    key!("replay", Table(REPLAY)),
    key!("checkpoints", List(&Any)),
    key!("activity", List(&Table(ACTIVITY))),
    key!("reloads", List(&Table(RELOADS))),
    key!("recording", Either(&[Text, List(&Actions(STRETCH, &Number))])),
    key!("saves", Map(&Any)),
    key!("frame", WHOLES),
    key!("safe", NUMBERS),
];
pub(super) const INPUT: &[Key] = &[
    key!("activity", List(&Table(ACTIVITY))),
    key!("reloads", List(&Table(RELOADS))),
    key!("actions", TEXTS),
    key!("players", Whole),
    key!("recording", Either(&[Text, List(&Actions(STRETCH, &Number))])),
    key!("saves", Map(&Any)),
    key!("frame", WHOLES),
    key!("safe", NUMBERS),
    key!("keys", Actions(&[], &BINDING)),
    key!("pointer", Table(POINTER)),
    key!("fingers", List(&Table(FINGER))),
    key!("controls", Table(CONTROLS)),
    key!("touch", Actions(&[key!("tint", Text)], &Words(&["left", "right", "corner", "none"]))),
];

/// The keys of a project file, at its top.
pub const ROOT: &[Key] = &[
    key!("scene", Text),
    key!("space", Words(&["2d", "3d"])),
    key!("profile", Words(&["desktop", "phone", "web", "handheld"])),
    key!("test_of", Text),
    key!("id", Text),
    key!("made_from", Text),
    key!("scripts", TEXTS),
    key!("scenes", TEXTS),
    key!("fatal", Text),
    key!("shots", List(&Table(SHOT))),
    key!("replay", Table(REPLAY)),
    key!("checkpoints", List(&Any)),
    key!("work", List(&Any)),
    key!("playtest", Table(PLAYTEST)),
    key!("libraries", TEXTS),
    key!("data", TEXTS),
    key!("title", Text),
    key!("seed", Whole),
    key!("images", TEXTS),
    key!("models", TEXTS),
    key!("sounds", TEXTS),
    key!("components", Map(&Map(&FIELD))),
    key!("clips", Map(&Table(CLIP))),
    key!("poses", Map(&Table(POSE))),
    key!("acts", Map(&Table(ACTS))),
    key!("skins", Map(&Table(SKIN))),
    key!("rigs", Map(&Map(&Text))),
    key!("lods", Table(LODS)),
    key!("pictures", Table(PICTURES)),
    key!("fonts", Map(&Table(FONT))),
    #[cfg(feature = "terrain")]
    key!("terrains", Map(&Table(TERRAIN))),
    key!("ui", Table(UI)),
    key!("window", Table(WINDOW)),
    key!("web", Table(WEB)),
    key!("export", Table(EXPORT)),
    key!("ios", Table(IOS)),
    key!("android", Table(ANDROID)),
    key!("csharp", Table(CSHARP)),
    key!("net", Table(NET)),
    key!("sound", Table(SOUND)),
    key!("physics", Table(PHYSICS)),
    key!("navigation", Table(NAVIGATION)),
    key!("input", Table(INPUT)),
    key!("tuning", Map(&Either(&[Number, Table(TUNED)]))),
    key!("layers", Map(&Whole)),
    key!("render", Table(RENDER)),
    // A tier's table, or `adapt`: the names of the tiers a live player steps down through.
    key!("tiers", Map(&Either(&[Table(TIER), TEXTS]))),
    key!("stream", Table(STREAM)),
];
/// The keys of `[navigation]`: only a 3D game's says how tall its agent is, what it climbs, how steep.
pub(crate) fn navigation(three: bool) -> &'static [Key] {
    &NAVIGATION[..if three { 6 } else { 3 }]
}

/// The keys of `[physics]`: only a 3D game's says `threads`.
pub(crate) fn physics(three: bool) -> &'static [Key] {
    &PHYSICS[..if three { 4 } else { 3 }]
}
