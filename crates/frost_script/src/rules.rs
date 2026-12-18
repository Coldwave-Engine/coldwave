//! What an engine call means in either script language: the rules and the sentences that
//! Luau's binding (`sound.rs`, `helpers.rs`, `mesh.rs`, `nav.rs`, `net.rs`, `renamed.rs`)
//! and the C# host (`csharp/calls.rs`) share, so a call does the same and says the same in
//! both. Nothing here knows Luau: a player whose scripts are all C# links this and not the
//! Luau binding (the crate's `luau` feature).

use std::rc::Rc;

use frost_core::{Entity, NetPhase, NetRequest, NetState, Value, World};

// Sound: `sound.*` and `Sound.*`.

/// How many times a loop with `times` is heard through: a whole number, 1 or more. Luau's
/// `sound.loop` and C#'s `Sound.Loop` both ask it.
pub(crate) fn times_of(call: &str, given: Option<f64>) -> std::result::Result<u32, String> {
    match given {
        Some(times) if times.fract() == 0.0 && (1.0..=1_000_000.0).contains(&times) => Ok(times as u32),
        Some(times) => Err(format!(
            "`{call}` was given `times` of {times}, but it is how many times the sound is heard: a whole number from 1 to 1000000. Leave it out for a loop that goes on until it is stopped."
        )),
        None => Err(format!("`{call}` needs `times` to be a whole number from 1 to 1000000.")),
    }
}

/// A loop's cut-off in Hz: 0 is no filter, and no rate carries a sound over 24,000.
pub(crate) const CUTOFF: (f64, f64) = (0.0, 24_000.0);

/// How far a sound is heard: the game's (`[sound]`, else [`frost_core::HEARING`]) under a
/// play's own `near` and `far`, held to `far` past `near`.
pub(crate) fn heard(
    game: Option<(f32, f32)>,
    own: (Option<f32>, Option<f32>),
) -> std::result::Result<(f32, f32), String> {
    let (near, far) = game.unwrap_or(frost_core::HEARING);
    let (near, far) = (own.0.unwrap_or(near), own.1.unwrap_or(far));
    match far > near {
        true => Ok((near, far)),
        false => Err(format!(
            "a sound would be heard whole within {near} metres and fade to nothing at {far}: `far` must be the larger."
        )),
    }
}

/// Where a sound is heard from and how loud: a world `x`, or the place of the thing `at`,
/// against the camera of `world`. Luau's `sound.play` and C#'s `Sound.Play` both ask it,
/// so a sound is put in the same place by either.
///
/// In a 2D game (and for an `x`, or a thing on the `Screen`) it is panned by its x against
/// the camera's x on a frame `width` wide and heard whole. In a 3D game a thing is heard
/// from where it is against the camera that sees, as that camera stands now (a `Follow`
/// placed it at the end of the step before): panned by how far it is along the camera's
/// own right, as a share of how far it is (so behind and to the left is on the left), and
/// whole within `hearing`'s first distance, nothing past its second, evenly between. Worked
/// in 64 bits with `frost_core::quat` (libm): the same on every machine and in a browser.
pub(crate) fn placed_in(
    world: &World,
    width: f32,
    hearing: (f32, f32),
    at: Option<frost_core::Entity>,
    x: Option<f32>,
) -> std::result::Result<(f32, f32), String> {
    let three = world.component("Transform").and_then(|transform| world.field(transform, "qw")).is_some();
    let on_screen = |entity| world.component("Screen").is_some_and(|screen| world.has(entity, screen));
    if let (true, None, Some(entity)) = (three, x, at) {
        if !on_screen(entity) {
            let thing = world.place(entity).ok_or_else(|| {
                "`sound.play` was given an entity with no `Transform` for `at`. Give it a `Transform`."
                    .to_owned()
            })?;
            let Some(ear) = camera(world).and_then(|(eye, _)| world.place(eye)) else {
                return Ok((0.0, 1.0));
            };
            let way = [0, 1, 2].map(|axis| thing.at[axis] - ear.at[axis]);
            let far = f64::sqrt(way.iter().map(|n| n * n).sum());
            let right = frost_core::quat::rotate(ear.turn, [1.0, 0.0, 0.0]);
            let pan = if far > 1e-9 {
                (way.iter().zip(right).map(|(a, b)| a * b).sum::<f64>() / far).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let (near, gone) = (f64::from(hearing.0), f64::from(hearing.1));
            let gain = if far <= near {
                1.0
            } else if far >= gone {
                0.0
            } else {
                (gone - far) / (gone - near)
            };
            return Ok((pan as f32, gain as f32));
        }
    }
    pan_of(world, width, at, x).map(|pan| (pan, 1.0))
}

/// The 2D rule: a world `x`, or the place of the thing `at`, against the camera's x on a
/// frame `width` wide, -1 at the frame's left edge to 1 at its right.
fn pan_of(
    world: &World,
    width: f32,
    at: Option<frost_core::Entity>,
    x: Option<f32>,
) -> std::result::Result<f32, String> {
    // Where a thing is in the world: under a placed parent, where the parents put it.
    let read = |entity| world.place(entity).map(|place| place.at[0] as f32);
    let (x, on_screen) = match (x, at) {
        (Some(x), _) => (x, false),
        (None, None) => return Ok(0.0),
        (None, Some(entity)) => {
            let x = read(entity).ok_or_else(|| {
                "`sound.play` was given an entity with no `Transform` for `at`. Give it a `Transform`, or write `x`.".to_owned()
            })?;
            (x, world.component("Screen").is_some_and(|screen| world.has(entity, screen)))
        }
    };
    // With no camera the world and the frame are the same, as for an entity on the screen.
    let (mut middle, mut zoom) = (width / 2.0, 1.0);
    if let Some((eye, component)) = camera(world).filter(|_| !on_screen) {
        middle = read(eye).unwrap_or(middle);
        zoom = match world.get(eye, component, "zoom") {
            Ok(Value::F32(zoom)) if zoom > 0.0 => zoom,
            _ => 1.0,
        };
    }
    let half = width / 2.0 / zoom;
    Ok(if half > 0.0 { ((x - middle) / half).clamp(-1.0, 1.0) } else { 0.0 })
}

/// The camera, by the renderer's rule: the entity in the lowest slot that has a
/// `Camera` and a `Transform`.
fn camera(world: &World) -> Option<(frost_core::Entity, frost_core::ComponentId)> {
    let (camera, transform) = world.component("Camera").zip(world.component("Transform"))?;
    let seen = world.entities(camera).filter(|entity| world.has(*entity, transform));
    seen.min_by_key(|entity| entity.index()).map(|entity| (entity, camera))
}

// `timer`, `play` and `tagged`, and C#'s `Timer`, `Play` and `Tagged`.

/// Whether a `Tags` list (words apart by commas or spaces) holds `tag` as a whole word.
pub(crate) fn tagged(list: &str, tag: &str) -> bool {
    list.split(|c: char| c == ',' || c.is_whitespace()).any(|word| word == tag)
}

/// The things whose `Tags` list holds `tag`, in the order the world keeps them.
pub(crate) fn tagged_things(world: &World, tag: &str) -> Vec<Entity> {
    let Some(tags) = world.component("Tags") else { return Vec::new() };
    let lists = world.column_str(tags, "list").unwrap_or_default();
    world.entities(tags).zip(lists).filter(|(_, list)| tagged(list, tag)).map(|(thing, _)| thing).collect()
}

/// What `play` writes, in the order it writes it: the field and its value. Nothing when the
/// thing plays that clip already, so a script may call it every step.
pub(crate) fn play_writes(
    world: &World,
    thing: Entity,
    clip: &str,
    fade: Option<f32>,
) -> std::result::Result<Vec<(&'static str, &'static str, Value)>, String> {
    let playing = |part: &str, field: &str| {
        let kind = world.component(part).filter(|kind| world.has(thing, *kind))?;
        match world.get(thing, kind, field) {
            Ok(Value::Str(name)) => Some(name),
            _ => None,
        }
    };
    if let Some(now) = playing("Pose", "clip") {
        let mut writes = Vec::new();
        if let Some(fade) = fade {
            writes.push(("Pose", "fade", Value::F32(fade)));
        }
        if now != clip {
            writes.push(("Pose", "clip", Value::Str(clip.to_owned())));
            writes.push(("Pose", "time", Value::F32(0.0)));
        }
        return Ok(writes);
    }
    if let Some(now) = playing("Clip", "name") {
        if now == clip {
            return Ok(Vec::new());
        }
        return Ok(vec![("Clip", "name", Value::Str(clip.to_owned())), ("Clip", "time", Value::F32(0.0))]);
    }
    Err(format!(
        "the thing has no `Clip` (2D: frames of a picture, the project's `[clips]`) and no `Pose` (3D: a model's clips), so it has nothing to play \"{clip}\" with. Give it one in the scene: `Clip = {{ name = \"{clip}\" }}` or `Pose = {{ clip = \"{clip}\" }}`"
    ))
}

/// A timer's `Tween` fields, in the order of `names::TWEEN`: no component and no field,
/// the thing it is about (slot -1 for none), its time, whether it goes round and its event.
pub(crate) fn timer_values(about: Option<Entity>, seconds: f32, looped: &str, event: &str) -> [Value; 10] {
    let (slot, generation) = about.map_or((-1, 0), |thing| (thing.index() as i32, thing.generation() as i32));
    [
        Value::I32(slot),
        Value::I32(generation),
        Value::Str(String::new()),
        Value::Str(String::new()),
        Value::F32(0.0),
        Value::F32(0.0),
        Value::F32(seconds),
        Value::Str("linear".to_owned()),
        Value::Str(looped.to_owned()),
        Value::Str(event.to_owned()),
    ]
}

/// The fields of a `Tween` that `tween` writes, in the order it writes them.
pub(crate) const TWEEN: [&str; 10] =
    ["slot", "generation", "component", "field", "from", "to", "seconds", "ease", "loop", "done"];

// Meshes and paths.

/// What a 2D game is told, after the call's name between backticks: by Luau and by C#.
pub(crate) const FLAT: &str = "` builds a mesh for a 3D game (`space = \"3d\"`), and this game is 2D";

/// Whether the game is 3D: its `Transform` has a `z`.
pub(crate) fn spatial(world: &frost_core::World) -> bool {
    world.component("Transform").and_then(|transform| world.field(transform, "z")).is_some()
}

/// What a 3D game without a navigation mesh is told, after the call's name between
/// backticks: by Luau's `nav.request` and by C#'s `Nav.Request`.
pub(crate) const NO_MESH: &str = "` finds paths in a 3D game that has a `[navigation]` table in its project file (an empty one will do), played by a program built with 3D navigation, which `frost export` builds into a game with that table: this game has no mesh to find them on";

// The network.

/// The most requests kept between two collections: a menu asks once, when pressed.
const MOST: usize = 16;

/// Why a call is refused while the game plays with peers, in the words a script's error
/// gives.
pub(crate) fn playing(call: &str) -> String {
    format!(
        "E0544: `{call}` is refused while the game plays with other players: every peer plays the same steps and would be told something different. Ask it in the game's menu, before everyone is in."
    )
}

/// Takes in a request, or refuses it.
pub(crate) fn ask(
    asked: &mut Vec<NetRequest>,
    state: &NetState,
    call: &str,
    request: NetRequest,
) -> std::result::Result<(), String> {
    if state.phase == NetPhase::Playing {
        return Err(playing(call));
    }
    if asked.len() >= MOST {
        return Err(format!(
            "more than {MOST} requests of the network were made in one step. Ask when a button is pressed, not on every step."
        ));
    }
    asked.push(request);
    Ok(())
}

// Renamed events.

/// The events the physics sends under their new names, and what they were called.
pub(crate) const EVENTS: [(&str, &str); 2] = [("contact", "contact_enter"), ("contact_end", "contact_exit")];

/// The event a name read stands for now: an old name is read as its new one.
pub(crate) fn event(name: &str) -> Option<&'static str> {
    EVENTS.iter().find(|(old, _)| *old == name).map(|(_, new)| *new)
}

// Counters of a script's work.

/// The counter of one C# script's work, `csharp_work NAME`: its engine calls and queued
/// writes in a step (`csharp.rs`), the same on every machine.
#[cfg_attr(not(feature = "csharp"), allow(dead_code))]
pub(crate) fn csharp_work_counter(script: &str) -> &'static str {
    named_counter("csharp_work ", script)
}

pub(crate) fn named_counter(prefix: &str, script: &str) -> &'static str {
    static NAMES: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut names = NAMES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(name) = names.iter().find(|name| name.strip_prefix(prefix) == Some(script)) {
        return name;
    }
    let name: &'static str = Box::leak(format!("{prefix}{script}").into_boxed_str());
    names.push(name);
    name
}

// Who wrote: a Luau script's lines (`ScriptHost::written_by`) or a C# one's.

/// One function on the way to a write: `ScriptHost::written_by` (Luau's) or the C# host's.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    /// The chunk: a script or a library, by the name it was loaded under.
    pub chunk: String,
    /// The line it was at.
    pub line: u32,
    /// The line its function starts on, 0 for the chunk's own top level.
    pub defined: u32,
    /// The chunk's code as it was loaded for the run that wrote, when the host saw it
    /// load: not the file as it is now, which may have changed since.
    pub code: Option<Rc<str>>,
}

impl Written {
    /// The text of the line it was at, trimmed, at most 200 bytes (cut where a character
    /// ends): what wrote, as it read when it ran.
    pub fn text(&self) -> Option<String> {
        let line = self.code.as_deref()?.lines().nth((self.line as usize).checked_sub(1)?)?.trim();
        let mut end = line.len().min(200);
        while !line.is_char_boundary(end) {
            end -= 1;
        }
        Some(line[..end].to_owned())
    }
}
