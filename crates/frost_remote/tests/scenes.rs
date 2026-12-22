//! Scenes through a session: a script starts another scene, or the same one again.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// A game of two scenes. Its script counts steps in `state`, moves `dot` right, goes to
/// the second scene at step 3 and starts that one again at step 6.
fn game(script: &str) -> Vec<(String, Vec<u8>)> {
    let project = "scene = \"one.toml\"\nscenes = [\"levels/two.toml\"]\nscripts = [\"play.luau\"]\n";
    let two = "[dot]\nTransform = { x = 100, y = 0 }\n\n[flag]\nTransform = { x = 5, y = 5 }\nSprite = { image = \"flag.png\" }\n";
    let mut flag = Vec::new();
    let mut encoder = png::Encoder::new(&mut flag, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().unwrap().write_image_data(&[255, 255, 255, 255]).unwrap();
    vec![
        ("game.toml".into(), project.into()),
        ("one.toml".into(), "[dot]\nTransform = { x = 1, y = 0 }\n\n[wall]\nTransform = {}\n".into()),
        ("levels/two.toml".into(), two.into()),
        ("play.luau".into(), script.into()),
        ("flag.png".into(), flag),
    ]
}

const PLAY: &str = r#"
state.n = 0
function step(dt)
    state.n += 1
    local dot = find("dot")
    set(dot, "Transform", "x", get(dot, "Transform", "x") + 1)
    if state.n == 3 or state.n == 6 then
        scene.load("levels/two.toml")
        assert(find("wall") ~= nil or state.n == 6, "the step ends in the scene it began in")
    end
end
"#;

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

#[test]
fn a_script_starts_another_scene_and_the_same_one_again_and_keeps_its_state() {
    let session = Session::from_files(Path::new("game.toml"), game(PLAY)).unwrap();
    let files: Vec<_> = session.files().iter().map(|file| file.to_str().unwrap().to_owned()).collect();
    assert_eq!(
        files,
        ["game.toml", "one.toml", "levels/two.toml", "play.luau", "flag.png"],
        "the other scene and the picture only it names are files of the game"
    );
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let x = |server: &mut Server| {
        let dot = call(server, "world.get", json!({"entity": "dot", "component": "Transform"}));
        dot["result"]["components"]["Transform"]["x"].as_f64().unwrap()
    };
    let names = |server: &mut Server| {
        let listed = call(server, "world.entities", json!({}));
        let listed = listed["result"]["entities"].as_array().unwrap().clone();
        // In name order: which slot an entity gets is not the scene file's to say.
        let mut names: Vec<_> =
            listed.iter().map(|entity| entity["name"].as_str().unwrap().to_owned()).collect();
        names.sort();
        names
    };
    call(&mut server, "game.step", json!({"steps": 2}));
    assert_eq!((x(&mut server), names(&mut server)), (3.0, vec!["dot".to_owned(), "wall".to_owned()]));

    // Step 3 asks; after it the world is the second scene, as its file has it.
    call(&mut server, "game.step", json!({}));
    assert_eq!((x(&mut server), names(&mut server)), (100.0, vec!["dot".to_owned(), "flag".to_owned()]));
    call(&mut server, "game.step", json!({"steps": 2}));
    assert_eq!(x(&mut server), 102.0, "the script goes on, and finds the new dot");
    // Step 6 loads the scene it is in: the same scene from its start.
    let sixth = call(&mut server, "game.step", json!({}));
    assert_eq!(x(&mut server), 100.0);
    let state = call(&mut server, "script.state", json!({}));
    assert_eq!(state["result"]["states"]["play.luau"]["n"], 6, "state is the script's, not the scene's");

    // The same game played again ends in the same world.
    let mut again = Session::from_files(Path::new("game.toml"), game(PLAY)).unwrap();
    (0..6).for_each(|_| again.step().unwrap());
    assert_eq!(json!(format!("{:016x}", again.checksum())), sixth["result"]["checksum"]);
}

#[test]
fn a_scene_that_is_not_the_game_s_fails_the_step_and_a_broken_one_fails_the_load() {
    let wrong = PLAY.replace("levels/two.toml", "three.toml");
    let mut session = Session::from_files(Path::new("game.toml"), game(&wrong)).unwrap();
    session.step().unwrap();
    session.step().unwrap();
    let error = session.step().unwrap_err();
    assert_eq!(
        error.to_string(),
        "E0423: \"three.toml\" is not a scene of this game. Its scenes: one.toml, levels/two.toml. A game can load the project's `scene` and the scenes the project file lists under `scenes`; add \"three.toml\" there, or load one of those. See `frost reference scene.load`."
    );

    let mut files = game(PLAY);
    files[2].1 = "[dot]\nTransfrom = {}\n".into();
    let broken = Session::from_files(Path::new("game.toml"), files.clone()).err().unwrap();
    assert_eq!(
        (broken.code(), broken.file(), broken.line()),
        ("E0103", Some(Path::new("levels/two.toml")), Some(2))
    );
    files.remove(2);
    let gone = Session::from_files(Path::new("game.toml"), files).err().unwrap();
    assert_eq!((gone.code(), gone.file()), ("E0401", Some(Path::new("levels/two.toml"))));
}

#[test]
fn an_entity_a_script_named_is_addressed_by_that_name_over_the_protocol() {
    let script = "function step(dt)\n  if not find(\"boss\") then spawn({ name = \"boss\", Transform = { x = 7 } }) end\nend\n";
    let session = Session::from_files(Path::new("game.toml"), game(script)).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    call(&mut server, "game.step", json!({}));
    let boss = call(&mut server, "world.get", json!({"entity": "boss", "component": "Transform"}));
    assert_eq!(boss["result"]["components"]["Transform"]["x"], 7.0);
    let listed = call(&mut server, "world.entities", json!({}));
    let names: Vec<_> =
        listed["result"]["entities"].as_array().unwrap().iter().map(|e| e["name"].clone()).collect();
    assert!(names.contains(&json!("boss")), "{names:?}");
}

#[test]
fn the_scenes_fixture_ends_in_its_second_scene_with_what_the_script_made_there() {
    let mut session = Session::load(&common::fixtures().join("../scenes/game.toml")).unwrap();
    (0..90).for_each(|_| session.step_recorded().unwrap());
    assert_eq!(format!("{:016x}", session.checksum()), "dfef02f554afafc2");
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let veil = call(&mut server, "world.get", json!({"entity": "veil", "component": "Opacity"}));
    assert_eq!(veil["result"]["components"]["Opacity"]["alpha"], 0.25);
    let listed = call(&mut server, "world.entities", json!({"with": ["Opacity", "Rect"]}));
    assert_eq!(listed["result"]["entities"].as_array().unwrap().len(), 9, "the veil and the eight squares");
    assert!(
        call(&mut server, "world.get", json!({"entity": "dots"}))["result"].is_object(),
        "found by its name"
    );
}

/// A scene that started is handed to the scripts in the step that asked for it, so what
/// a script adds to a scene is there before any frame is drawn of it.
#[test]
fn on_scene_fills_a_scene_in_the_step_that_loaded_it() {
    let script = r#"
state.n, state.seen = 0, {}
function step(dt)
    state.n += 1
    if state.n == 3 then scene.load("levels/two.toml") end
end
function on_scene(name)
    table.insert(state.seen, name)
    assert(scene.name() == name, "the scene the game is in is the one that started")
    -- The scene a game starts in is filled the same way, before its first step.
    if name == "one.toml" then
        assert(state.n == 0 and find("wall") ~= nil)
        spawn({ name = "title", Transform = {} })
        return
    end
    assert(find("flag") ~= nil and find("wall") == nil, "the new scene is in place")
    spawn({ name = "score", Transform = { x = state.n, y = 0 } })
end
"#;
    let session = Session::from_files(Path::new("game.toml"), game(script)).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let mut names_after = |steps: u64| {
        let step = json!({"jsonrpc": "2.0", "id": 1, "method": "game.step", "params": {"steps": steps}});
        send(&mut server, &step.to_string());
        let listed = send(&mut server, r#"{"jsonrpc":"2.0","id":2,"method":"world.entities"}"#);
        let names = listed["result"]["entities"].as_array().unwrap().iter();
        names.filter_map(|entity| entity["name"].as_str().map(str::to_owned)).collect::<Vec<_>>()
    };
    assert_eq!(names_after(0), ["dot", "wall", "title"], "the starting scene was filled at load");
    assert_eq!(names_after(2), ["dot", "wall", "title"]);
    assert_eq!(names_after(1), ["score", "flag", "dot"], "filled in the very step that loaded it");
    let state = send(&mut server, r#"{"jsonrpc":"2.0","id":1,"method":"script.state"}"#);
    assert_eq!(
        state["result"]["states"]["play.luau"],
        json!({"n": 3, "seen": ["one.toml", "levels/two.toml"]})
    );
}

/// A scene starts with the entities of the scenes it includes: what every level shares
/// is written once.
#[test]
fn a_scene_starts_with_the_entities_of_the_scenes_it_includes() {
    let files = |one: &str, shared: &str| -> Vec<(String, String)> {
        vec![
            ("game.toml".into(), "scene = \"one.toml\"\nscenes = [\"two.toml\"]\nscripts = [\"go.luau\"]\n".into()),
            ("shared.toml".into(), shared.into()),
            ("one.toml".into(), one.into()),
            ("two.toml".into(), "include = [\"shared.toml\"]\n[b]\nTransform = {}\n".into()),
            ("go.luau".into(), "state.n = 0\nfunction step(dt)\n  state.n += 1\n  if state.n == 2 then scene.load(\"two.toml\") end\nend\n".into()),
        ]
    };
    let shared = "[camera]\nTransform = { x = 5, y = 5 }\nCamera = {}\n";
    let session = Session::from_files(
        Path::new("game.toml"),
        files("include = [\"shared.toml\"]\n[a]\nTransform = {}\n", shared),
    )
    .unwrap();
    let listed: Vec<String> = session.files().iter().map(|file| file.display().to_string()).collect();
    assert_eq!(
        listed,
        ["game.toml", "one.toml", "shared.toml", "two.toml", "go.luau"],
        "an included scene is a file of the game, once"
    );
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let mut names_after = |steps: u64| {
        let step = json!({"jsonrpc": "2.0", "id": 1, "method": "game.step", "params": {"steps": steps}});
        send(&mut server, &step.to_string());
        let listed = send(&mut server, r#"{"jsonrpc":"2.0","id":2,"method":"world.entities"}"#);
        let names = listed["result"]["entities"].as_array().unwrap().iter();
        names.filter_map(|entity| entity["name"].as_str().map(str::to_owned)).collect::<Vec<_>>()
    };
    assert_eq!(names_after(1), ["camera", "a"], "the included scene's entities first");
    assert_eq!(names_after(1), ["b", "camera"], "and again in the scene a script loads (listed by slot)");

    // What can go wrong says which file and what to do.
    let load = |one: &str, shared: &str| {
        Session::from_files(Path::new("game.toml"), files(one, shared)).err().unwrap().to_string()
    };
    let twice = load("include = [\"shared.toml\"]\n[camera]\nTransform = {}\n", shared);
    assert!(
        twice.starts_with("one.toml: E0106 line 2: an entity named `camera` is already in the world"),
        "{twice}"
    );
    let nested = load("include = [\"shared.toml\"]\n", "include = [\"one.toml\"]\n");
    assert!(nested.starts_with("E0426: the scene shared.toml is included by one.toml"), "{nested}");
    let wrong = load("include = \"shared.toml\"\n", shared);
    assert!(wrong.starts_with("one.toml: E0107 line 1: `include` must be a list of scene files"), "{wrong}");
    let gone = load("include = [\"lost.toml\"]\n", shared);
    assert!(gone.starts_with("E0401: cannot read lost.toml"), "{gone}");
}

/// A client starts a scene as a script would, to jump to a level; the scripts fill it.
#[test]
fn a_client_loads_a_scene_by_name_and_the_scripts_fill_it() {
    let script = "function step(dt) end\nfunction on_scene(name)\n  state.at = name\n  spawn({ name = \"hud\", Transform = {} })\nend\n";
    let session = Session::from_files(Path::new("game.toml"), game(script)).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let info = call(&mut server, "game.info", json!({}));
    assert_eq!(info["result"]["scenes"], json!(["one.toml", "levels/two.toml"]));
    let loaded = call(&mut server, "scene.load", json!({"name": "levels/two.toml"}));
    assert_eq!(
        (&loaded["result"]["scene"], &loaded["result"]["step"]),
        (&json!("levels/two.toml"), &json!(0))
    );
    let listed = call(&mut server, "world.entities", json!({}));
    let names: Vec<&str> = listed["result"]["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entity| entity["name"].as_str())
        .collect();
    // Listed by slot: the scene the game started in had been filled too, so the new
    // `hud` has the slot the first one had.
    assert_eq!(names, ["hud", "flag", "dot"]);
    let state = call(&mut server, "script.state", json!({}));
    assert_eq!(state["result"]["states"]["play.luau"], json!({"at": "levels/two.toml"}));
    let lost = call(&mut server, "scene.load", json!({"name": "three.toml"}));
    assert!(lost["error"]["message"].as_str().unwrap().starts_with("E0423: "), "{lost}");
    // A connection that may only read cannot.
    let session = Session::from_files(Path::new("game.toml"), game(script)).unwrap();
    let mut reader = Server::new(session, Dialect::Protocol, Trust::Read);
    let refused = call(&mut reader, "scene.load", json!({"name": "one.toml"}));
    assert!(refused["error"]["message"].as_str().unwrap().starts_with("E0417: "), "{refused}");
}

/// What a script keeps reads the same way every time: an empty table is `{}`, and an
/// entity is a whole number JSON holds exactly, whose two parts are the protocol's id.
#[test]
fn state_as_json_writes_an_empty_table_as_an_object_and_an_entity_as_an_exact_number() {
    let script = r#"
state.none, state.list, state.n = {}, { 1 }, 0
function step(dt)
    state.n += 1
    if state.n == 2 then scene.load("one.toml") end
    state.list = {}
end
function on_scene(name)
    state.dot = find("dot")
end
"#;
    let session = Session::from_files(Path::new("game.toml"), game(script)).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    call(&mut server, "game.step", json!({"steps": 2}));
    let reply = send(&mut server, r#"{"jsonrpc":"2.0","id":1,"method":"script.state"}"#);
    let state = &reply["result"]["states"]["play.luau"];
    assert_eq!((&state["none"], &state["list"]), (&json!({}), &json!({})), "{state}");
    // The scene was loaded again, so the dot's slot is in its second use.
    let number = state["dot"].as_u64().expect("a whole number");
    let (index, generation) = (number % (1 << 32), number >> 32);
    assert!(generation >= 1 && number < (1 << 53), "{number}");
    let found = call(&mut server, "world.get", json!({"entity": format!("e{index}.{generation}")}));
    assert_eq!(found["result"]["components"]["Transform"]["x"], 1.0, "the dot of one.toml: {found}");
    // The text of the reply holds the number digit for digit.
    assert!(reply.to_string().contains(&format!("\"dot\":{number}")));
}

/// A script that fails says which entity it had last touched, so a tool can select it.
#[test]
fn a_failing_script_s_error_names_the_entity_it_was_working_on() {
    let script = r#"
function step(dt)
    local dot = find("dot")
    set(dot, "Transform", "x", get(dot, "Transform", "x") + 1)
    local wall = find("wall")
    if get(wall, "Transform", "x") == 0 then
        set(wall, "Transform", "y", nil + 1)
    end
end
"#;
    let session = Session::from_files(Path::new("game.toml"), game(script)).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let failed = call(&mut server, "game.step", json!({}));
    let data = &failed["error"]["data"];
    assert_eq!(
        (&data["code"], &data["file"], &data["line"]),
        (&json!("E0302"), &json!("play.luau"), &json!(7))
    );
    // The wall is the scene's second entity: slot 1, first use.
    assert_eq!((&data["entity"], &data["name"]), (&json!("e1.0"), &json!("wall")), "{failed}");

    // A script that fails before it touches any entity names none.
    let early = "function step(dt)\n  local x = nil + 1\nend\n";
    let session = Session::from_files(Path::new("game.toml"), game(early)).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let failed = call(&mut server, "game.step", json!({}));
    assert_eq!(failed["error"]["data"].get("entity"), None, "{failed}");
}

/// A field may say that its text names an entity: an editor reads that to offer the
/// scene's things for it, and a check warns about a scene where it names none.
#[test]
fn a_field_that_names_an_entity_says_so_and_a_scene_where_it_names_none_is_warned_about() {
    let mut files = game(PLAY);
    files[0].1 = "scene = \"one.toml\"\nscenes = [\"levels/two.toml\"]\nscripts = [\"play.luau\"]\n\n[components]\nSeeker = { speed = 2.0, target = { entity = \"\" } }\n".into();
    // In the scene the game starts in: a name that is one, a name that is none, no name
    // at all, and a focus neighbour that is not there, which the interface passes over.
    let one = "[dot]\nTransform = { x = 1, y = 0 }\nSeeker = { target = \"wall\" }\n\n[wall]\nTransform = {}\nSeeker = { target = \"plyer\" }\n\n[idle]\nSeeker = {}\n\n[play]\nTransform = {}\nNode = { w = 4, h = 4, up = \"quit\" }\n";
    files[1].1 = one.into();
    // In a scene it does not start in, which no check settles: a joint to nothing and a
    // node in nothing.
    files[2].1 = "[dot]\nTransform = { x = 100, y = 0 }\n\n[hinge]\nTransform = {}\nJoint = { to = \"door\" }\n\n[panel]\nTransform = {}\nNode = { w = 4, h = 4, parent = \"frame\" }\n".into();
    let session = Session::from_files(Path::new("game.toml"), files.clone()).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);

    let listed = call(&mut server, "world.components", json!({}));
    let mut naming = Vec::new();
    for component in listed["result"]["components"].as_array().unwrap() {
        for field in component["fields"].as_array().unwrap().iter().filter(|field| field["role"] == "entity")
        {
            assert_eq!((&field["type"], &field["default"]), (&json!("str"), &json!("")), "{field}");
            naming.push(format!(
                "{}.{}",
                component["name"].as_str().unwrap(),
                field["name"].as_str().unwrap()
            ));
        }
    }
    assert_eq!(
        naming,
        [
            "Follow.of",
            "Follow.within",
            "Joint.from",
            "Joint.to",
            "Parent.of",
            "Seeker.target",
            "Node.parent",
            "Node.up",
            "Node.down",
            "Node.left",
            "Node.right",
            "Anchor.to",
            "Slider.fill",
            "Slider.label",
            "Choice.label",
            "Toggle.mark",
            "Bar.fill"
        ],
        "the engine's own and the game's: every field that names a thing, and no other"
    );

    let problems = |server: &mut Server| -> Vec<(String, String)> {
        let checked = call(server, "game.check", json!({}));
        let problems = checked["result"]["problems"].as_array().unwrap().iter();
        problems
            .map(|problem| {
                let file = problem["file"].as_str().unwrap_or_default().to_owned();
                (file, problem["message"].as_str().unwrap().to_owned())
            })
            .collect()
    };
    let said = |file: &str, who: &str, field: &str, named: &str| {
        (file.to_owned(), format!("W0436 {file}: `{who}` has {field} = \"{named}\", and no entity of the scene has that name. Write the name of one, or \"\" for none. A check reads the scene as its files say: an entity a script spawns later is not seen."))
    };
    // The joint to nothing fails once its scene is loaded, at step 3: the check plays the
    // game's first second and says so, first, as an error.
    let mut found = problems(&mut server);
    let (file, failed) = found.remove(0);
    assert!(
        file.is_empty()
            && failed.starts_with("E1111: the `Joint` of entity hinge")
            && failed.ends_with("it failed in step 3.)"),
        "{failed}"
    );
    assert_eq!(
        found,
        [
            said("one.toml", "wall", "Seeker.target", "plyer"),
            said("one.toml", "play", "Node.up", "quit"),
            said("levels/two.toml", "hinge", "Joint.to", "door"),
            said("levels/two.toml", "panel", "Node.parent", "frame"),
        ]
    );

    // What the interface refuses the starting scene for is its error to say, once: the
    // scene's warnings wait until it is taken. The other scene's are still there.
    files[1].1 = one.replace("up = \"quit\"", "parent = \"frame\"").into();
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_remote_named_{}", std::process::id()));
    std::fs::create_dir_all(folder.join("levels")).unwrap();
    for (name, bytes) in &files {
        std::fs::write(folder.join(name), bytes).unwrap();
    }
    let (found, _) = Session::check(&folder.join("game.toml"));
    std::fs::remove_dir_all(&folder).unwrap();
    let codes: Vec<(&str, Option<String>)> =
        found.iter().map(|problem| (problem.code.as_str(), problem.file_in(&folder))).collect();
    let two = Some("levels/two.toml".to_owned());
    assert_eq!(codes, [("E1301", None), ("W0436", two.clone()), ("W0436", two)], "{found:?}");
}

/// A field may say the range it is meant to stay in. Nothing enforces it: a check warns
/// about a scene that leaves it, and an editor reads it for its controls.
#[test]
fn a_field_s_range_is_reported_and_a_scene_outside_it_is_warned_about() {
    let mut files = game(PLAY);
    let project = "scene = \"one.toml\"\nscenes = [\"levels/two.toml\"]\nscripts = [\"play.luau\"]\n\n[components]\nMeter = { level = { value = 0.5, min = 0, max = 1, step = 0.25 }, cells = { value = 3, min = 1, max = 9 } }\n";
    files[0].1 = project.into();
    files[1].1 = "[dot]\nTransform = { x = 1, y = 0 }\nMeter = { level = 1.5 }\n\n[wall]\nTransform = {}\nMeter = { level = 1.0, cells = 9 }\n".into();
    files[2].1 = "[dot]\nTransform = { x = 100, y = 0 }\nOpacity = { alpha = -1 }\n\n[flag]\nTransform = { x = 5, y = 5 }\nSprite = { image = \"flag.png\" }\n".into();
    let session = Session::from_files(Path::new("game.toml"), files.clone()).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);

    let listed = call(&mut server, "world.components", json!({}));
    let meter =
        listed["result"]["components"].as_array().unwrap().iter().find(|c| c["name"] == "Meter").unwrap();
    assert_eq!(meter["declared"], json!({"file": "game.toml", "line": 6}));
    let ranges: Vec<&Value> =
        meter["fields"].as_array().unwrap().iter().map(|field| &field["range"]).collect();
    assert_eq!(
        ranges,
        [&json!({"min": 1.0, "max": 9.0, "step": null}), &json!({"min": 0.0, "max": 1.0, "step": 0.25})]
    );
    assert_eq!(meter["fields"][0]["type"], "i32", "the default's type is the field's");

    let checked = call(&mut server, "game.check", json!({}));
    let warned: Vec<(&str, &str)> = checked["result"]["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|problem| (problem["file"].as_str().unwrap(), problem["message"].as_str().unwrap()))
        .collect();
    assert_eq!(
        warned,
        [
            ("one.toml", "W0427 one.toml: `dot` has Meter.level = 1.5, outside the 0 to 1 the component declares for it. Nothing stops it; change the value, or the range if it is meant."),
            ("levels/two.toml", "W0427 levels/two.toml: `dot` has Opacity.alpha = -1, outside the 0 to 1 the component declares for it. Nothing stops it; change the value, or the range if it is meant."),
        ]
    );
    assert_eq!((&checked["result"]["errors"], &checked["result"]["warnings"]), (&json!(0), &json!(2)));

    // A write outside the range is stored as written.
    let set = call(
        &mut server,
        "world.set",
        json!({"entity": "wall", "component": "Meter", "field": "level", "value": 7.5}),
    );
    assert_eq!(set["result"]["value"], json!(7.5), "{set}");

    // A range that holds nothing is refused with the line it is on.
    files[0].1 = project.replace("max = 9", "max = 0").into();
    let refused = Session::from_files(Path::new("game.toml"), files).err().unwrap();
    assert_eq!(
        refused.to_string(),
        "game.toml: E0408 line 6: `components.Meter.cells` has a range that holds nothing: `min` must not be above `max`, and a `step` is more than 0."
    );
}

/// A text field may say its words. A check names any other, with the nearest and the whole
/// set, in every component that has such a field; the scene loads as it did.
#[test]
fn a_word_that_is_none_of_its_field_s_is_warned_about_with_the_field_s_words() {
    let said = |space: &str, part: &str| -> Vec<String> {
        let project = format!("space = \"{space}\"\nscene = \"s.toml\"\n");
        let files = vec![
            ("game.toml".to_owned(), project.into_bytes()),
            ("s.toml".to_owned(), format!("[a]\nTransform = {{}}\n{part}\n").into_bytes()),
        ];
        let game = Session::from_files(Path::new("game.toml"), files).unwrap();
        game.problems().into_iter().map(|problem| problem.message).collect()
    };
    // What another engine calls it, which was drawn solid without a word.
    assert_eq!(
        said("3d", "Mesh = { file = \"box\", blend = \"alpha\" }"),
        ["W0428 s.toml: `a` has Mesh.blend = \"alpha\", which is none of its words. Its words: blend, add, premultiplied, opaque."]
    );
    assert_eq!(
        said("3d", "Light = { kind = \"spott\" }"),
        ["W0428 s.toml: `a` has Light.kind = \"spott\", which is none of its words. Did you mean \"spot\"? Its words: point, spot, sun, ambient."]
    );
    // A 2D light has fewer.
    let flat = said("2d", "Rect = { w = 9, h = 9 }\nLight = { kind = \"sun\" }");
    let words = "W0428 s.toml: `a` has Light.kind = \"sun\", which is none of its words. Its words: point, spot, ambient.";
    assert!(flat.iter().any(|line| line == words), "{flat:?}");
    // One of its words is not named, nor is what the field holds unwritten.
    assert_eq!(said("3d", "Mesh = { file = \"box\", blend = \"add\", depth = \"\" }"), Vec::<String>::new());
    assert_eq!(said("3d", "Emitter = { rate = 1, face = \"\" }"), Vec::<String>::new());
}

/// robot's probe, porting a 2D game: `on_scene` asks for another scene while the game
/// loads. The end of step 1 starts it, so the moment before step 1 must hold that it was
/// asked for, or a game put back there never goes to it.
#[test]
fn a_scene_asked_for_in_on_scene_as_the_game_loads_is_held_by_a_snapshot_before_step_1() {
    let script = "function on_scene(name)\n  state.scenes = (state.scenes or 0) + 1\n  if name == \"a.toml\" and not state.asked then\n    state.asked = true\n    scene.load(\"b.toml\")\n  end\nend\nfunction step(dt)\n  state.n = (state.n or 0) + 1\nend\n";
    let files: Vec<(String, Vec<u8>)> = vec![
        ("game.toml".into(), b"scene = \"a.toml\"\nscenes = [\"b.toml\"]\nscripts = [\"p.luau\"]\n".to_vec()),
        ("a.toml".into(), b"[x]\nTransform = {}\n".to_vec()),
        ("b.toml".into(), b"[y]\nTransform = {}\n".to_vec()),
        ("p.luau".into(), script.as_bytes().to_vec()),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let ask =
        |server: &mut Server, method: &str, params: Value| call(server, method, params)["result"].clone();
    let kept = ask(&mut server, "game.snapshot", json!({}))["id"].clone();
    let first = ask(&mut server, "game.step", json!({}))["checksum"].clone();
    assert!(
        ask(&mut server, "world.get", json!({"entity": "y"}))["entity"].is_string(),
        "step 1 started b.toml"
    );
    ask(&mut server, "game.restore", json!({"id": kept}));
    let again = ask(&mut server, "game.step", json!({}))["checksum"].clone();
    assert_eq!(again, first, "put back before step 1, the game goes to b.toml as it did the first time");
    assert!(ask(&mut server, "world.get", json!({"entity": "y"}))["entity"].is_string());
}

/// A scene asked for and not started is in the checksum: two games whose worlds are
/// the same, one about to start another scene, do not go on the same way.
#[test]
fn a_scene_asked_for_and_not_started_is_in_the_checksum() {
    let sum = |asked: &str| {
        let script = format!("function on_scene(name)\n  if name == \"a.toml\" then {asked} end\nend\n");
        let files: Vec<(String, Vec<u8>)> = vec![
            (
                "game.toml".into(),
                b"scene = \"a.toml\"\nscenes = [\"b.toml\"]\nscripts = [\"p.luau\"]\n".to_vec(),
            ),
            ("a.toml".into(), b"[x]\nTransform = {}\n".to_vec()),
            ("b.toml".into(), b"[y]\nTransform = {}\n".to_vec()),
            ("p.luau".into(), script.into_bytes()),
        ];
        Session::from_files(Path::new("game.toml"), files).unwrap().checksum()
    };
    let (none, a, b) = (sum(""), sum("scene.load(\"a.toml\")"), sum("scene.load(\"b.toml\")"));
    assert!(none != a && none != b && a != b, "{none:x} {a:x} {b:x}");
}
