//! What each error says: the sentence a person reads, its code first. Moved here from
//! `error.rs`, unchanged.

use std::fmt;

use super::*;

/// ` Did you mean "X"?` for the one of `known` that `name` most likely meant, or nothing.
fn meant(name: &str, known: &[String]) -> String {
    frost_core::meant::did_you_mean(name, known.iter().map(String::as_str))
}

/// ` Did you mean "X"?` for the protocol command `name` most likely meant, or nothing.
fn command_meant(name: &str) -> String {
    #[cfg(feature = "protocol")]
    return frost_core::meant::did_you_mean(name, crate::CATALOGUE.iter().map(|command| command.name));
    #[cfg(not(feature = "protocol"))]
    {
        let _ = name;
        String::new()
    }
}

impl fmt::Display for RemoteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let list = |known: &[String]| match known {
            [] => "none".to_owned(),
            known => known.join(", "),
        };
        match self {
            RemoteError::Streaming { path, problem } => write!(f, "{}: {problem}", frost_platform::slashed(path)),
            RemoteError::Read { path, reason } => write!(
                f,
                "E0401: cannot read {} ({reason}). Check the path: on the command line it is relative to the current folder; inside a project file or a scene, to the project file's folder, or to the scene's own folder when the scene is run with no project.",
                slashed(path)
            ),
            RemoteError::Project { path, error } => write!(f, "{}: {error}", slashed(path)),
            RemoteError::Scene { path, error } => write!(f, "{}: {error}", slashed(path)),
            RemoteError::Parent { path, problem } => write!(f, "E0455: {}: {problem}", slashed(path)),
            RemoteError::Vehicle { code, at: None, problem } => write!(f, "{code}: {problem}"),
            RemoteError::Vehicle { code, at: Some((path, None)), problem } => {
                write!(f, "{code}: {}: {problem}", slashed(path))
            }
            RemoteError::Vehicle { code, at: Some((path, Some(line))), problem } => {
                write!(f, "{code}: {} line {line}: {problem}", slashed(path))
            }
            #[cfg(feature = "protocol")]
            RemoteError::Playtest { code, path, line, problem }
            | RemoteError::PageFile { code, path, line, problem } => match line {
                Some(line) => write!(f, "{code}: {} line {line}: {problem}", slashed(path)),
                None => write!(f, "{code}: {}: {problem}", slashed(path)),
            },
            RemoteError::Declare { path, error } => write!(f, "{}: {error}", slashed(path)),
            RemoteError::EngineOwns { path, name, line, since } => {
                let taken = match since {
                    Some(since) => format!(" (taken in r{since}: `frost changes {}` says so)", since - 1),
                    None => String::new(),
                };
                write!(
                    f,
                    "E0528: {} line {line}: `{name}` is the engine's own component{taken}, so the game's [components] cannot declare one of that name. Rename yours, here and in every scene, script and recording that names it.",
                    slashed(path)
                )
            }
            #[cfg(feature = "script")]
            RemoteError::Script(error) => write!(f, "{error}"),
            #[cfg(feature = "anim")]
            RemoteError::Anim(error) => write!(f, "{error}"),
            RemoteError::Emit(message) => write!(f, "{message}"),
            RemoteError::ClipFrames { path, line, clip, problem } => write!(
                f,
                "E0453: {}{}: the clip `{clip}`'s `frames` {problem}.",
                slashed(path),
                line.map(|line| format!(" line {line}")).unwrap_or_default()
            ),
            RemoteError::NoAnim { path } => write!(
                f,
                "E0427: {} declares clips, and this program was built without animation. Build it with the `anim` feature, or take `[clips]` out of the project.",
                slashed(path)
            ),
            #[cfg(not(feature = "3d"))]
            RemoteError::NoThree { path } => write!(
                f,
                "E0605: {} is a 3D game (`space = \"3d\"`, or a `[render]` pass of meshes, a sky or ambient occlusion), and this player was built for 2D games, without 3D. Export the game again: `frost export` gives a 3D game a player with the `3d` feature.",
                slashed(path)
            ),
            #[cfg(not(feature = "specks"))]
            RemoteError::NoSpecks { path } => write!(
                f,
                "E0607: {} has specks (a scene, a script or the project file names `Emitter` or `Burst`), and this player was built without them. Export the game again: `frost export` gives such a game a player with the `specks` feature.",
                slashed(path)
            ),
            #[cfg(not(feature = "fur"))]
            RemoteError::NoFur { path } => write!(
                f,
                "E0615: {} has fur (a scene, a script or the project file names `Fur`), and this player was built without it. Export the game again: `frost export` gives such a game a player with the `fur` feature.",
                slashed(path)
            ),
            #[cfg(any(feature = "physics", feature = "physics3d"))]
            RemoteError::Physics(error) => write!(f, "{error}"),
            #[cfg(feature = "ui")]
            RemoteError::Ui(error) => write!(f, "{error}"),
            RemoteError::NoUi { path } => write!(
                f,
                "E0431: {} has a `[ui]` table, and this program was built without the interface. Build it with the `ui` feature, or take `[ui]` out of the project.",
                slashed(path)
            ),
            #[cfg(feature = "fonts")]
            RemoteError::Font { path, error } => write!(f, "{}: {error}", slashed(path)),
            RemoteError::NoFonts { path } => write!(
                f,
                "E0428: {} declares text styles, and this program was built without fonts. Build it with the `fonts` feature, or take `[fonts]` out of the project.",
                slashed(path)
            ),
            RemoteError::NoStyle { entity, style, styles } => write!(
                f,
                "E0429: the `Font` of entity {entity} asks for the text style \"{style}\", which the game does not have. Its styles: {}. Declare \"{style}\" under `[fonts]` in the project file, or leave `style` empty for the built-in font. See `frost reference ui`.",
                list(styles)
            ),
            RemoteError::NoScripts { script } => write!(
                f,
                "E0407: the project names the script {script}, and this program was built without the script host. Build it with the `script` feature, or take the scripts out of the project."
            ),
            RemoteError::NoCsharp { script, export: false } => write!(
                f,
                "E0482: the project names the C# script {script}, and this program was built without C# (the `dotnet` feature): take the download with C#, whose name ends in `-csharp`, which needs the .NET SDK 10 or later, or build `frost` with `--features dotnet`; or write the script in Luau. See `frost reference csharp`."
            ),
            RemoteError::NoCsharp { script, export: true } => write!(
                f,
                "E0482: the project names the C# script {script}: a game in C# is exported, to the desktop or to a browser, by a `frost` with C# (the download whose name ends in `-csharp`, or a build with `--features dotnet`), and this one was built without. Export with that `frost`, or write the scripts in Luau. See `frost reference csharp`."
            ),
            RemoteError::Key { path, line: Some(line), error } => write!(f, "{} line {line}: {error}", slashed(path)),
            RemoteError::Key { path, line: None, error } => write!(f, "{}: {error}", slashed(path)),
            RemoteError::Material { code, path, reason } => write!(f, "{code}: {}: {reason}.", slashed(path)),
            RemoteError::Atlas(error) => write!(f, "{error}"),
            RemoteError::Model { path, reason } if super::coded(reason).is_some() => write!(
                f,
                "{}: {} cannot be drawn as a model: {reason}.",
                super::coded(reason).unwrap_or_default(),
                slashed(path)
            ),
            #[cfg(feature = "baked")]
            RemoteError::Baked { path, reason } => write!(
                f,
                "E0484: the light of {} cannot be baked: {reason}. Change `[render.baked]` in the project file, or take it out to light the game without a bake.",
                slashed(path)
            ),
            RemoteError::Model { path, reason } => write!(
                f,
                "E0436: {} cannot be drawn as a model: {reason}. Use glTF 2.0 with PNG pictures; convert unsupported pictures to PNG and update their references or re-embed them.",
                slashed(path)
            ),
            RemoteError::Ground { path, reason } => write!(
                f,
                "E0490: {} cannot be a ground: {reason}.",
                slashed(path)
            ),
            RemoteError::Budget { path, floors, budget, largest } => write!(
                f,
                "E0597: {}: `stream.device` is {budget} bytes, and what is always on the graphics device takes {floors}: every picture's levels of 128 pixels and smaller, and the pictures that are always whole (the largest is {}, {} bytes). Give `device` at least {floors} bytes, or \"all\".",
                slashed(path),
                largest.0,
                largest.1
            ),
            RemoteError::Awaited { pending, first, ms } => write!(
                f,
                "E0598: the view was not settled after {ms} ms: {pending} pictures are still to come, {first} among them. Give `stream.await` a longer `timeout_ms`, or the game a larger `stream.memory`, which is how much is decoded at once."
            ),
            RemoteError::Scatter { path, reason } => write!(
                f,
                "E0590: {} cannot be scattered: {reason}. A `.scatter.toml` names its ground and its kinds (`frost reference ground`, Scatter).",
                slashed(path)
            ),
            RemoteError::Image { path, reason } if super::coded(reason).is_some() => write!(
                f,
                "{}: {} cannot be shown as a picture: {reason}.",
                super::coded(reason).unwrap_or_default(),
                slashed(path)
            ),
            RemoteError::Image { path, reason } => write!(
                f,
                "E0409: {} cannot be shown as a picture: {reason}. Save it again as a PNG file.",
                slashed(path)
            ),
            RemoteError::BadTints { entity, tints, why } => write!(
                f,
                "E0483: the Tints of entity {entity} has `list = \"{tints}\"`, which cannot tint its model: {why}. Write each material as its name or `#` and its place, then `=` and a colour `0xRRGGBB`, parted by commas, as `Tints = {{ list = \"wax_seal = 0xff3020\" }}`. See `frost reference 3d`."
            ),
            RemoteError::TileClip { entity, entry, named: true, known } => write!(
                f,
                "E0589: the Tilemap of entity {entity} plays the clip \"{entry}\" in `clips`, which is not a clip of this game.{} Its clips: {}. Use one of those, or declare \"{entry}\" under `[clips]` in the project file. See `frost reference tilemaps`.",
                meant(entry, known),
                list(known)
            ),
            RemoteError::TileClip { entity, entry, .. } => write!(
                f,
                "E0589: the Tilemap of entity {entity} has \"{entry}\" in `clips`, which is not a character, `=` and the name of a clip. Write each the way `~ = water` is, parted by commas. See `frost reference tilemaps`."
            ),
            RemoteError::TileFrame { entity, clip, frame } => write!(
                f,
                "E0589: the Tilemap of entity {entity} plays the clip \"{clip}\", whose frame \"{frame}\" its atlas keeps turned or trimmed, and a tile draws a frame whole over its cell. Pack the atlas this clip plays with no rotation and no trimming, or play the cells of the map's own picture. See `frost reference tilemaps`."
            ),
            RemoteError::NoModel { entity, model, .. } if frost_core::mesh_name_refused(model).is_none() => write!(
                f,
                "E0438: the Mesh of entity {entity} names the mesh \"{model}\", which no script built (a model file's name ends in .glb or .gltf). Build it with `mesh.make(\"{model}\", {{ points = {{...}}, triangles = {{...}} }})` in `on_scene` or before the Mesh names it. See `frost reference render`."
            ),
            RemoteError::NoModel { entity, model, loaded } => write!(
                f,
                "E0438: the Mesh of entity {entity} names the model \"{model}\", which was not loaded with the game.{} Loaded: {}. A model is loaded when a Mesh in a scene file names it or the project file lists it under `models`; add \"{model}\" there. See `frost reference 3d`.",
                meant(model, loaded),
                list(loaded)
            ),
            RemoteError::UnlistedModel { script, model, loaded } => write!(
                f,
                "E0439: {} names the model \"{model}\", which the game does not load.{} Loaded: {}. A Mesh a script gives it would draw nothing: list it under `models` in the project file. See `frost reference 3d`.",
                slashed(script),
                meant(model, loaded),
                list(loaded)
            ),
            RemoteError::NoImage { what, entity, image, loaded } => write!(
                f,
                "E0420: the {what} of entity {entity} names the picture \"{image}\", which was not loaded with the game.{} Loaded: {}. A picture is loaded when a sprite or a tilemap in the scene file names it or the project file lists it under `images`; add \"{image}\" there. See `frost reference Sprite.image`.",
                meant(image, loaded),
                list(loaded)
            ),
            RemoteError::Sound { path, code, about } => {
                write!(f, "{code}: {} cannot be played as a sound: {about}", slashed(path))
            }
            RemoteError::NoSound { sound, loaded } => {
                let meant = meant(sound, loaded);
                // A name one letter off is a typo in the script, not a file to list.
                let advice = match meant.is_empty() {
                    true => format!("add \"{sound}\" there"),
                    false => "fix the name in the script, or list the file there if it is another sound".into(),
                };
                write!(
                    f,
                    "E0421: a script asked for the sound \"{sound}\", which was not loaded with the game.{meant} Loaded: {}. A sound is loaded when the project file lists it under `sounds`; {advice}. See `frost reference sound.play`.",
                    list(loaded)
                )
            }
            RemoteError::Streamed { sound, seconds } => write!(
                f,
                "E0430: a script asked `sound.play` or `sound.loop` for \"{sound}\", an Ogg file {seconds} seconds long. One longer than 10 seconds is decoded as it plays and can only be the music: start it with `music.play`, or cut it to 10 seconds or less, or save it as a WAV file, which is played whole at any length. See `frost reference music.play`."
            ),
            RemoteError::NoScene { scene, loaded } => write!(
                f,
                "E0423: \"{scene}\" is not a scene of this game. Its scenes: {}. A game can load the project's `scene` and the scenes the project file lists under `scenes`; add \"{scene}\" there, or load one of those. See `frost reference scene.load`.",
                list(loaded)
            ),
            RemoteError::Screen { path, line, column, code, said } => {
                write!(f, "{code}: {}:{line}:{column}: {said}", slashed(path))
            }
            RemoteError::Nested { path, by } => write!(
                f,
                "E0426: the scene {} is included by {} and has an `include` of its own, which is not followed. List every scene to include in {} itself. See `frost reference project`.",
                slashed(path),
                slashed(by),
                slashed(by)
            ),
            RemoteError::NoAudio { sound } => write!(
                f,
                "E0422: the project lists the sound {sound}, and this program was built without sound. Build it with the `audio` feature, or take the sounds out of the project."
            ),
            RemoteError::World(error) => write!(f, "{error}"),
            RemoteError::Gfx(error) => write!(f, "{error}"),
            RemoteError::Listen { port, reason } => write!(
                f,
                "E0406: cannot listen on 127.0.0.1:{port} ({reason}). Pick another port, or 0 to be given a free one."
            ),
            RemoteError::Token => write!(
                f,
                "E0424: this port needs its token first, and nothing was carried out. Send {{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"auth\",\"params\":{{\"token\":\"TOKEN\"}}}} as the first line of the connection, with the token printed beside the port when the server started."
            ),
            RemoteError::HandToken => f.write_str(
                "E0458: this is a hand's token of another game or of a session that ended, and nothing was carried out: the session on this port never gave it. Ask the editor for this hand's join file again (its session.token writes a new one) and join by that."
            ),
            RemoteError::TooLong { limit } => write!(
                f,
                "E0425: the line is longer than {limit} bytes, the most a server reads, and the connection is closed. Send one request per line; a script goes in `script.reload`, and nothing else needs a line this long."
            ),
            RemoteError::NotJson { reason } => write!(
                f,
                "E0410: the line is not JSON ({reason}). Send one JSON object per line, with no line breaks inside it."
            ),
            RemoteError::NotARequest { problem } => write!(
                f,
                "E0411: the line is not a JSON-RPC 2.0 request: {problem}. Send {{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"game.info\"}}."
            ),
            RemoteError::UnknownCommand { name } => write!(
                f,
                "E0412: there is no command or method named \"{name}\".{} Run `frost protocol` for the commands; over MCP, call tools/list.",
                command_meant(name)
            ),
            RemoteError::Add { problem } => write!(f, "E0446: nothing was added: {problem}"),
            RemoteError::Remove { problem } => write!(f, "E0446: nothing was removed: {problem}"),
            RemoteError::Rename { code, problem } => write!(f, "{code}: {problem}"),
            #[cfg(feature = "protocol")]
            RemoteError::Copy { code, problem } => write!(f, "{code}: {problem}"),
            #[cfg(feature = "protocol")]
            RemoteError::Sim { code, problem } => write!(f, "{code}: {problem}"),
            #[cfg(all(feature = "protocol", feature = "render"))]
            RemoteError::Film { code, problem } => write!(f, "{code}: {problem}"),
            #[cfg(feature = "net")]
            RemoteError::Net { code, problem } => write!(f, "{code}: {problem}"),
            #[cfg(feature = "protocol")]
            RemoteError::Clashed { problem, .. } => write!(f, "E0477: {problem}"),
            RemoteError::Save { problem } => write!(f, "E0450: the save was not kept: {problem}"),
            RemoteError::Unread { slot, place, problem } => write!(
                f,
                "E0451: the save \"{slot}\" in {place} is left unread: {problem} The game starts without it, and writes over it if it saves that slot."
            ),
            RemoteError::BadParams { command, problem } => write!(f, "E0413: {command}: {problem}"),
            RemoteError::BlameOff => write!(
                f,
                "E0432: the game is not keeping who writes what. Turn it on with blame.on; then game.reset or game.seek plays the game again with every write kept from the first."
            ),
            RemoteError::UnknownEntity { entity, scene, step } => {
                write!(f, "E0414: no living entity has the id or scene name \"{entity}\"")?;
                match scene.as_str() {
                    "" => write!(f, " at step {step}.")?,
                    scene => write!(
                        f,
                        " at step {step}, in the scene {scene}. What another scene holds is there only while that scene is: game.seek plays the recording to a step."
                    )?,
                }
                write!(f, " List the living ones with world.entities.")
            }
            RemoteError::UnknownName { what, name, known } => {
                write!(f, "E0415: this game has no {what} named \"{name}\".{} It has: {}.", meant(name, known), list(known))?;
                let advice = match name.as_str() {
                    _ if *what != "component" => "",
                    "Body" | "Collider" | "TileCollider" | "Mover" | "Joint" => " It is one of the physics' components, and this game has no physics: add a `[physics]` table to the project file (an empty one will do), or give an entity one of them in a scene.",
                    "Font" => " `Font` is in a game whose project file has a `[fonts]` table: add one, with a text style.",
                    "Node" => " `Node` is the interface's, in a game whose project file has a `[ui]` table or that has a `Node` in a scene.",
                    _ => "",
                };
                f.write_str(advice)
            }
            RemoteError::WrongValue { field, expected, found } => {
                write!(f, "E0416: field \"{field}\" holds {expected}, but was given {found}. See `frost reference set`.")
            }
            #[cfg(feature = "protocol")]
            RemoteError::NotAllowed { command, needs } => write!(
                f,
                "E0417: {command} needs the \"{}\" trust class, which this connection was not granted.",
                needs.name()
            ),
            #[cfg(feature = "debug")]
            RemoteError::NoDebugger { command } => write!(
                f,
                "E0440: {command} needs the debugger, and none is attached. Send debug.attach first."
            ),
            #[cfg(feature = "debug")]
            RemoteError::Stopped { what, file, line } => write!(
                f,
                "E0441: {what} was refused: the debugger holds a script stopped at {file} line {line}, part way through a step. Let the step finish with debug.continue (or debug.detach), or start again with game.reset, then send it again."
            ),
            #[cfg(feature = "debug")]
            RemoteError::NotStopped { command } => write!(
                f,
                "E0442: {command} needs a stopped script, and the game is running. debug.state says when one has stopped: at a breakpoint, after debug.pause, or where a script raised an error."
            ),
            #[cfg(feature = "debug")]
            RemoteError::NoSuch { what, asked, hint } => {
                write!(f, "E0443: the stopped script has no {what} {asked}. {hint}")
            }
            #[cfg(feature = "debug")]
            RemoteError::Unnamed { error } => write!(
                f,
                "E0444: debug.evaluate: {} A local named in the text is not found then, and reads as nil. The text failed with: {error}",
                crate::commands::UNNAMED
            ),
            RemoteError::NoSnapshot { id, kept } => write!(
                f,
                "E0433: no snapshot has the id {id}; {kept} are kept. An id is good from the game.snapshot or game.try that gave it until game.forget, and until the game is loaded again: game.reset, a game.seek that goes back and a changed project or scene file forget every snapshot. Take it again."
            ),
            RemoteError::SnapshotsFull { kept, bytes } => write!(
                f,
                "E0434: the snapshot was not taken: with it there would be {} snapshots of {} bytes, and the server keeps at most {} and {} bytes. Let go of those the search is done with: game.forget with an id, or with none for all of them.",
                kept.0 + 1, bytes.0, kept.1, bytes.1
            ),
            RemoteError::Tuning { name, value, range } => write!(
                f,
                "E0435: the tuning value `{name}` cannot be {value}: it is {range}. The project file says what it may be, under `[tuning]`: change `min` and `max` there, or set a value inside them. Nothing was changed."
            ),
            #[cfg(feature = "protocol")]
            RemoteError::Needed { entity, component, because } => {
                let (code, said) = (because.code(), because.to_string());
                let rest = said.strip_prefix(&format!("{code}: ")).unwrap_or(&said);
                write!(f, "{code}: {entity} keeps its `{component}`, which something else needs: without it, {rest}")
            }
            #[cfg(feature = "protocol")]
            RemoteError::Applied { at, because } => {
                let (code, said) = (because.code(), because.to_string());
                let rest = said.strip_prefix(&format!("{code}: ")).unwrap_or(&said);
                write!(f, "{code}: world.apply wrote nothing: writes[{at}] was refused: {rest}")
            }
            RemoteError::NoChangeTest => write!(
                f,
                "E0452: change.test is the engine's test of a change against a commit, and this program does not carry it: ask the game under `frost serve`, `frost dev` or `frost mcp`, which do, or run `frost test --says` where its files are."
            ),
            RemoteError::Tool { message, .. } => f.write_str(message),
            #[cfg(feature = "protocol")]
            RemoteError::Planning { command, tried } => {
                // Each value as JSON writes it, a text in quotes: a client can take the
                // sentence apart whatever a name or a path holds.
                let asked: Vec<String> = tried.iter().map(|(key, value)| format!("{key} {value}")).collect();
                let with = if asked.is_empty() { String::new() } else { format!(" with {}", asked.join(", ")) };
                write!(
                    f,
                    "E0447: {command}{with} is refused: this hand is planning: it reads and does not change the game. Reads, pictures and world.series stay open; the editor's session.mode takes it out of planning."
                )
            }
            #[cfg(feature = "protocol")]
            RemoteError::ModeHeld { asked } if asked == "session.token" => f.write_str(
                "E0448: session.token is refused: only the editor gives a hand its token (on the standard streams of `frost serve --stdio`). Join by the file the editor gave this hand; its mode is the editor's to change (session.mode)."
            ),
            #[cfg(feature = "protocol")]
            RemoteError::ModeHeld { asked } => write!(
                f,
                "E0448: {asked} is refused: only the editor changes a hand's mode once it is said (session.mode, on the standard streams of `frost serve --stdio`), and a planning hand stays planning under any name until it does."
            ),
            #[cfg(feature = "protocol")]
            RemoteError::NoEye => f.write_str("E0449: a view is a rectangle of a 2D world, {left, bottom, right, top}, and an eye a place a 3D game is looked at from, {at, turn}: a 3D game is not drawn from a view, nor a 2D game from an eye. Leave both out to see what the game's camera sees."),
            #[cfg(feature = "protocol")]
            RemoteError::NotAgain { step, command, because } => {
                let (code, said) = (because.code(), because.to_string());
                let rest = said.strip_prefix(&format!("{code}: ")).unwrap_or(&said);
                write!(f, "{code}: game.restore made nothing again and put nothing back: the {command} made at step {step} is refused in the moment put back: {rest}")
            }
            RemoteError::Internal { reason } => write!(
                f,
                "E0419: the command failed inside the engine ({reason}). This is a bug in the engine, not in your request; the game may be part way through a step, so send game.reset before going on."
            ),
            RemoteError::Version { requested, supported } => write!(
                f,
                "E0418: unsupported protocol version \"{requested}\". This server speaks: {}.",
                list(supported)
            ),
        }
    }
}
