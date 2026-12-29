//! Fixed page order and semantic ownership. New calls change only their owner's index line.

pub(super) const PAGES: &[(&str, &str)] = &[
    ("scripts", "Use when writing Luau gameplay, spawning or finding entities, reading or changing fields, sharing libraries, loading data or switching scenes."),
    ("drawing", "Use when drawing 2D sprites, rectangles or tilemaps, moving a camera, changing colour, layers, rotation or scale."),
    ("tilemaps", "Use when drawing a level from text with tilemaps, their tile kinds, turned or animated tiles and terrains."),
    ("3d", "Use when building a 3D scene, placing meshes, adding a point light or sun, setting sky or a following camera."),
    ("shapes", "Use when sculpting a 3D model as text, a .shape.toml file of solids joined, cut, painted and bound to bones."),
    ("ground", "Use when shaping 3D land, a height-field ground and its painted layers, asking its height, or scattering rocks, bushes and trees over it."),
    ("physics", "Use when making a player jump, move or collide, adding bodies or sensors, casting rays or pushing objects in 2D or 3D."),
    ("navigation", "Use when finding a path round walls and obstacles in 2D or 3D, walking it, or setting how large an agent is."),
    ("joints", "Use when connecting bodies with joints, building wheels, vehicles, ropes, hinges or 3D constraints."),
    ("animation", "Use when animating sprites or models, playing clips and poses, tweening fields or handling animation events."),
    ("hair", "Use when giving an animal fur, or hair, ears, a tail or a cape that swings."),
    ("skeletons", "Use when building a 2D skeleton, its bones moved by clips of keys, slots, skins, two-bone reach (IK), or a 3D hand, gaze or face."),
    ("particles", "Use when emitting particles such as sparks, smoke, fire or trails, from a preset or a script, leaving a ribbon behind a blade or a bolt, or laying a mark on the ground."),
    ("sound", "Use when playing a sound on hit, adding music, setting volume, fading or positioning audio, or buzzing a phone (haptics)."),
    ("input", "Use when binding keyboard, mouse, touch or gamepad, reading actions or for multiplayer."),
    ("ui", "Use when building menus, buttons, sliders or HUD layout, or changing focus."),
    ("text", "Use when displaying text, loading fonts, wrapping, outlining or shadowing words."),
    ("looks", "Use when giving a box rounded corners, a border, a shadow, a ring, a gradient or glass."),
    ("state", "Use when saving progress, keeping script state, recording a playthrough, restoring snapshots or checking replay determinism."),
    ("event-flow", "Use when sending or reading gameplay events, handling contacts, sensors or the order events reach scripts."),
    ("ecs", "Use when deciding where game data lives, walking many entities, or asking when a write or an event lands and what the checksum covers."),
    ("project", "Use when editing game.toml or scene files, declaring custom components, loading assets or sharing scene content."),
    ("render", "Use when configuring bloom, materials, outlines, see-through meshes, frame graphs, effects or quality tiers."),
    ("csharp", "Use when writing gameplay in C#, checking Luau API parity or preparing the .NET tools and platform build."),
    ("csharp-flow", "Use when a C# write must land before a read, a C# script waits across steps (yield return, Wait.Seconds, StartCoroutine, async, await, Task) or runs a loop on threads (Parallel.For)."),
    ("kit", "Use when porting C# from another engine."),
    ("export", "Use when shipping a game to desktop or browser, choosing export settings or customising the web loader."),
    ("words", "Use when a word of the engine is unclear, such as entity or thing, component or part, recording, run, replay, test, accept, or the two meanings of player."),
    ("protocol", "Use when inspecting or driving a running game through MCP or JSON-RPC, debugging a dark pixel, profiling, or testing agent edits."),
    ("playtest", "Use when asking whether a game can still be won, or writing the pilot that plays it."),
    ("optimize", "Use when making a game faster or lighter on graphics memory (KTX2 pictures), profiling it, or keeping only the changes proved the same game and faster."),
];

/// The calls only a pilot has, which are in no table of what a script calls: the page
/// `playtest` says them.
pub(super) const PILOT: [&str; 2] = ["input.hold", "script.state"];

pub(super) fn owner(section: &str, title: &str, names: &[String], text: &str) -> &'static str {
    let first = names.first().map(String::as_str).unwrap_or("");
    let part = first.split('.').next().unwrap_or("");
    match part {
        "stream" => return "project",
        "input" => return "input",
        "sound" | "music" | "haptic" => return "sound",
        "save" | "state" | "world" | "keeps_things" | "on_restore" => return "state",
        "events" | "send" | "page" | "AtOnce" => return "event-flow",
        "tween" | "bone" => return "animation",
        "screen" => return "3d",
        "Parent" if first == "Parent.joint" => return "animation",
        "quat" | "place" | "Follow" => return "3d",
        "ground" => return "ground",
        "Shake" => return "drawing",
        "Reach" | "Skin" | "Hand" | "Gaze" => return "skeletons",
        "Tilemap" => return "tilemaps",
        "frame" if first == "frame.fps" || first == "frame.scale" || first == "frame.tier" => {
            return "render"
        }
        "mesh" => return "render",
        "placed" | "frame" => return "drawing",
        "net" | "For" | "MouseLook" => return "input",
        "ui" => return "ui",
        "nav" => return "navigation",
        "physics" => {
            return if matches!(first, "physics.wheels" | "physics.joint") { "joints" } else { "physics" }
        }
        "Joint" | "Vehicle" => return "joints",
        "Emitter" | "Burst" | "Ribbon" | "Decal" | "emit" => return "particles",
        "Pose" | "Gait" | "Foot" | "Acts" | "Layer" | "Rig" | "Bone" | "Clip" | "Tween" | "Spin" => {
            return "animation"
        }
        "Swing" => return "hair",
        "Text" | "Font" | "Wrap" | "Shadow" | "Outline" => return "text",
        "Corners" | "Border" | "Halo" | "Gradient" | "Backdrop" => return "looks",
        _ => (),
    }
    match section {
        "scripts" => match title {
            "input" => "input",
            "state" | "saves" => "state",
            "sound" | "haptics" => "sound",
            // 3D physics, in paragraphs: the first says the table, the rest begin "In 3D, ".
            "3d" if text.starts_with("With a `[physics]`")
                || text.starts_with("In 3D, ")
                || text.starts_with("A `Mover`") =>
            {
                "physics"
            }
            "3d" => "3d",
            _ => "scripts",
        },
        "drawing" => match title {
            "meshes"
                if text.starts_with("- **See-through")
                    || text.starts_with("- **Outlines")
                    || text.starts_with("- **The lens")
                    || text.starts_with("- **Materials")
                    || text.starts_with("- **Masked leaves")
                    || text.starts_with("- Two surfaces at one depth")
                    || text.starts_with("- With `[render] msaa")
                    || text.starts_with("- On Apple's cards a masked part")
                    || text.starts_with("  | `Mesh.blend`")
                    || text.starts_with("- **Meshes a script") =>
            {
                "render"
            }
            "meshes"
                if text.starts_with("- `Ground")
                    || text.starts_with("- `Scatter")
                    || text.starts_with("- **Far pictures")
                    || text.starts_with("- `Grass")
                    || text.starts_with("- `Flowers")
                    || text.starts_with("- Ground cover")
                    || text.starts_with("- `Blades")
                    || text.starts_with("- `Wind") =>
            {
                "ground"
            }
            "meshes" if text.starts_with("- `Fur") || text.starts_with("- `Swing") => "hair",
            "meshes" => "3d",
            "text" => "ui",
            "tilemaps" => "tilemaps",
            _ if text.starts_with("- **Skins") => "skeletons",
            _ if text.starts_with("- **Pose")
                || text.starts_with("- **Gait")
                || text.starts_with("- **Rig") =>
            {
                "animation"
            }
            _ => "drawing",
        },
        "physics" if text.starts_with("- **Joints") || text.starts_with("- **A car") => "joints",
        "physics" if text.starts_with("- **Order.") => "event-flow",
        "physics" if text.starts_with("- **Navigation") => "navigation",
        "physics" => "physics",
        "animation"
            if text.starts_with("- **Bones")
                || text.starts_with("- **Reach")
                || text.starts_with("- **Slots")
                || text.starts_with("- **Faces") =>
        {
            "skeletons"
        }
        "animation" => "animation",
        "ui" => "ui",
        "project" => project(text),
        _ => "scripts",
    }
}

fn project(text: &str) -> &'static str {
    // The project example is split at blank lines; comments stay with the keys they explain.
    if text.contains("[playtest]") {
        "playtest"
    } else if text.contains("[input.keys]") {
        "input"
    } else if text.contains("recording =") || text.contains("replay =") || text.contains("shots =") {
        "state"
    } else if text.contains("[input]") {
        "input"
    } else if text.contains("[fonts]") || text.contains("[ui]") || text.contains("[ui.theme]") {
        "ui"
    } else if text.contains("[clips]")
        || text.contains("[poses]")
        || text.contains("[acts.")
        || text.contains("[rigs]")
    {
        "animation"
    } else if text.contains("[window]") {
        "drawing"
    } else if text.contains("[web]") && text.contains("loader =") || text.contains("[export]") {
        "export"
    } else if text.contains("[navigation]") {
        "navigation"
    } else if text.contains("[physics]") {
        "physics"
    } else if text.contains("[sound]") {
        "sound"
    } else if text.contains("[net]") {
        "input"
    } else if text.contains("[render]") {
        "render"
    } else {
        "project"
    }
}
