//! The schema is held to the loader: every scene of every fixture game, which the engine
//! loads, fits the schema made for its game; and what the loader refuses does not.

use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};
use toml::de::{DeTable, DeValue};

use crate::Session;

/// A TOML value as the JSON a schema is held against.
fn plain(value: &DeValue<'_>) -> Value {
    match value {
        DeValue::String(text) => json!(text.as_ref()),
        DeValue::Integer(whole) => {
            json!(i64::from_str_radix(whole.as_str(), whole.radix()).unwrap())
        }
        DeValue::Float(number) => json!(number.as_str().parse::<f64>().unwrap()),
        DeValue::Boolean(flag) => json!(flag),
        DeValue::Datetime(date) => json!(date.to_string()),
        DeValue::Array(items) => Value::Array(items.iter().map(|item| plain(item.get_ref())).collect()),
        DeValue::Table(table) => Value::Object(
            table.iter().map(|(key, item)| (key.get_ref().to_string(), plain(item.get_ref()))).collect(),
        ),
    }
}

fn read(text: &str) -> Value {
    plain(&DeValue::Table(DeTable::parse(text).unwrap().into_inner()))
}

/// The first way `value` does not fit `schema`, by the keywords the schemas here use.
fn misfit(root: &Value, schema: &Value, value: &Value, path: &str) -> Option<String> {
    if let Some(name) = schema.get("$ref").and_then(Value::as_str) {
        let named = &root["definitions"][name.trim_start_matches("#/definitions/")];
        assert!(named.is_object(), "{name} is defined");
        return misfit(root, named, value, path);
    }
    if let Some(any) = schema.get("anyOf").and_then(Value::as_array) {
        let said: Vec<_> = any.iter().map(|one| misfit(root, one, value, path)).collect();
        return if said.contains(&None) { None } else { said.into_iter().next().flatten() };
    }
    for needed in schema.get("required").and_then(Value::as_array).into_iter().flatten() {
        if value.get(needed.as_str().unwrap()).is_none() {
            return Some(format!("{path}: no {needed}"));
        }
    }
    let fits = match schema.get("type").and_then(Value::as_str) {
        Some("object") => value.is_object(),
        Some("array") => value.is_array(),
        Some("string") => value.is_string(),
        Some("boolean") => value.is_boolean(),
        Some("integer") => value.is_i64() || value.is_u64(),
        Some("number") => value.is_number(),
        Some(other) => panic!("{path}: the type {other} is not one these schemas use"),
        None => true,
    };
    if !fits {
        return Some(format!("{path}: {value} is not {}", schema["type"]));
    }
    if let Some(words) = schema.get("enum").and_then(Value::as_array) {
        if !words.contains(value) {
            return Some(format!("{path}: {value} is not one of {words:?}"));
        }
    }
    if let (Some(least), Some(number)) = (schema.get("minimum").and_then(Value::as_f64), value.as_f64()) {
        if number < least {
            return Some(format!("{path}: {number} is under {least}"));
        }
    }
    if let (Some(most), Some(number)) = (schema.get("maximum").and_then(Value::as_f64), value.as_f64()) {
        if number > most {
            return Some(format!("{path}: {number} is over {most}"));
        }
    }
    if let (Some(items), Some(list)) = (schema.get("items"), value.as_array()) {
        return list
            .iter()
            .enumerate()
            .find_map(|(at, item)| misfit(root, items, item, &format!("{path}[{at}]")));
    }
    let table = value.as_object()?;
    let none = Map::new();
    let known = schema.get("properties").and_then(Value::as_object).unwrap_or(&none);
    table.iter().find_map(|(key, item)| {
        let inner = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
        match (known.get(key), schema.get("additionalProperties")) {
            (Some(own), _) => misfit(root, own, item, &inner),
            (None, Some(Value::Bool(false))) => Some(format!("{inner}: not a key here")),
            (None, Some(rest)) if rest.is_object() => misfit(root, rest, item, &inner),
            (None, _) => None,
        }
    })
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// The scene schema of the game at `project`.
fn of(project: &Path) -> Value {
    let declared = Session::declared(project).unwrap_or_else(|error| panic!("{project:?}: {error}"));
    super::scene(&declared.components.iter().collect::<Vec<_>>(), &declared.about)
}

#[test]
fn every_scene_of_every_fixture_game_fits_its_game_s_schema() {
    let mut games: Vec<PathBuf> = std::fs::read_dir(fixtures())
        .unwrap()
        .flatten()
        .map(|entry| entry.path().join("game.toml"))
        .filter(|game| game.is_file())
        .collect();
    games.sort();
    let (mut scenes, mut skipped) = (0, Vec::new());
    for game in &games {
        let project = read(&std::fs::read_to_string(game).unwrap());
        // A fixture that is there to be refused has no world to describe.
        let Ok(declared) = Session::declared(game) else {
            skipped.push(game.clone());
            continue;
        };
        let schema = super::scene(&declared.components.iter().collect::<Vec<_>>(), &declared.about);
        let named = project["scenes"].as_array().cloned().unwrap_or_default();
        for scene in std::iter::once(&project["scene"]).chain(&named) {
            let file = game.with_file_name(scene.as_str().unwrap());
            let Ok(text) = std::fs::read_to_string(&file) else {
                continue;
            };
            assert_eq!(misfit(&schema, &schema, &read(&text), ""), None, "{file:?}");
            scenes += 1;
        }
    }
    assert!(scenes >= 40, "{scenes} scenes of {} games were held to their schemas", games.len());
    assert!(skipped.len() <= 3, "{skipped:?}");
}

#[test]
fn what_the_loader_refuses_does_not_fit_and_a_3d_game_has_its_own_words() {
    let flat = of(&fixtures().join("physics/game.toml"));
    let fit = |schema: &Value, scene: &str| misfit(schema, schema, &read(scene), "");
    assert_eq!(fit(&flat, "[a]\nTransform = { x = 1, y = 2 }\nCollider = { shape = \"circle\" }\n"), None);
    assert_eq!(fit(&flat, "include = [\"common.toml\"]\n"), None);
    for (wrong, says) in [
        ("[a]\nTransform = { z = 1 }\n", "a.Transform.z: not a key here"),
        ("[a]\nTransfrom = { x = 1 }\n", "a.Transfrom: not a key here"),
        ("[a]\nTransform = { x = \"1\" }\n", "a.Transform.x: \"1\" is not \"number\""),
        ("[a]\nCollider = { sensor = 1 }\n", "a.Collider.sensor: 1 is not \"boolean\""),
        ("[a]\nCollider = { layer = 1.5 }\n", "a.Collider.layer: 1.5 is not \"integer\""),
        ("[a]\nTransform = { turn = { y = 90 } }\n", "a.Transform.turn: not a key here"),
    ] {
        assert_eq!(fit(&flat, wrong).as_deref(), Some(says));
    }
    let said = fit(&flat, "[a]\nCollider = { shape = \"sphere\" }\n").unwrap();
    assert!(said.starts_with("a.Collider.shape: \"sphere\" is not one of"), "{said}");
    assert_eq!(flat["x-frost"], json!({"kind": "scene", "space": "2d"}));

    // In 3D the Transform is the ten fields and a turn in degrees, and the words are 3D's.
    let deep = of(&fixtures().join("space/game.toml"));
    assert_eq!(deep["x-frost"], json!({"kind": "scene", "space": "3d"}));
    assert_eq!(
        fit(&deep, "[a]\nTransform = { z = 1, turn = { y = 90 } }\nCollider = { shape = \"cylinder\" }\n"),
        None
    );
    assert!(fit(&deep, "[a]\nCollider = { shape = \"circle\" }\n").is_some());
    assert!(fit(&deep, "[a]\nTransform = { turn = { w = 1 } }\n").is_some());
    let kinds = |schema: &Value| schema["definitions"]["Joint"]["properties"]["kind"]["enum"].clone();
    assert_eq!(kinds(&flat), json!(["distance", "revolute", "prismatic", "weld", "wheel"]));
    assert_eq!(kinds(&deep), json!(["distance", "revolute", "prismatic", "weld", "ball"]));
}

#[test]
fn a_field_says_its_type_default_words_role_and_the_reference_s_own_sentence() {
    let schema = of(&fixtures().join("physics/game.toml"));
    let parts = &schema["definitions"];
    assert_eq!(
        parts["Collider"]["properties"]["senses"],
        json!({
            "type": "string", "default": "moving", "enum": ["moving", "all"], "x-frost": {"type": "str"},
            "description": crate::About::default().of("Collider", Some("senses")).unwrap()
        })
    );
    assert_eq!(
        parts["Collider"]["description"],
        json!(crate::About::default().of("Collider", None).unwrap())
    );
    assert_eq!(parts["Rect"]["properties"]["color"]["x-frost"], json!({"type": "i32", "role": "color"}));
    assert_eq!(parts["Joint"]["properties"]["from"]["x-frost"], json!({"type": "str", "role": "entity"}));
    assert_eq!(parts["thing"]["properties"]["Rect"], json!({"$ref": "#/definitions/Rect"}));
    // Every word a field is said to hold is one its own default is among: a list that
    // left the default out would refuse a scene that says nothing.
    for (name, part) in parts.as_object().unwrap() {
        for (field, said) in part["properties"].as_object().into_iter().flatten() {
            if let Some(words) = said.get("enum").and_then(Value::as_array) {
                assert!(words.contains(&said["default"]), "{name}.{field}: {words:?}");
            }
        }
    }
}

#[test]
fn a_game_s_own_components_are_there_with_their_comments_and_ranges() {
    let folder = frost_platform::test_folder().join(format!("frost_schema_own_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("game.toml"),
        "scene = \"s.toml\"\n\n# Whoever is played.\n[components.Hero]\n# How many lives are left.\nlives = { value = 3, min = 0, max = 5, step = 1 }\n# Who it follows.\npal = { entity = \"\" }\ntint = { color = 0xff0000 }\nfast = false\n",
    )
    .unwrap();
    std::fs::write(folder.join("s.toml"), "[hero]\nHero = { lives = 2, fast = true }\n").unwrap();
    let schema = of(&folder.join("game.toml"));
    let hero = &schema["definitions"]["Hero"];
    assert_eq!(hero["description"], json!("Whoever is played."));
    assert_eq!(
        hero["properties"]["lives"],
        json!({
            "type": "integer", "default": 3, "minimum": i32::MIN, "maximum": i32::MAX,
            "description": "How many lives are left.",
            "x-frost": {"type": "i32", "range": {"min": 0.0, "max": 5.0, "step": 1.0}}
        })
    );
    assert_eq!(hero["properties"]["pal"]["x-frost"], json!({"type": "str", "role": "entity"}));
    assert_eq!(hero["properties"]["tint"]["x-frost"], json!({"type": "i32", "role": "color"}));
    assert_eq!(
        hero["properties"]["fast"],
        json!({"type": "boolean", "default": false, "x-frost": {"type": "bool"}})
    );
    let fit = |scene: &str| misfit(&schema, &schema, &read(scene), "");
    assert_eq!(fit(&std::fs::read_to_string(folder.join("s.toml")).unwrap()), None);
    // Outside its range a value still loads (`frost check` warns, W0427): the schema passes it.
    assert_eq!(fit("[hero]\nHero = { lives = 9 }\n"), None);
    assert!(fit("[hero]\nHero = { lives = 3000000000 }\n").is_some());
    std::fs::remove_dir_all(folder).unwrap();
}

/// Every project file under the fixtures: a game's, and the tests saved beside it.
fn project_files() -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for folder in std::fs::read_dir(fixtures()).unwrap().flatten() {
        for file in std::fs::read_dir(folder.path()).into_iter().flatten().flatten() {
            let path = file.path();
            if path.extension().is_some_and(|kind| kind == "toml") {
                let text = std::fs::read_to_string(&path).unwrap();
                found.push((path, text));
            }
        }
    }
    found.sort();
    found
}

#[test]
fn every_project_file_the_reader_takes_fits_the_schema_and_so_does_the_reference_s_example() {
    let mut held = 0;
    for (path, text) in project_files() {
        // What the reader takes is a project file; a scene or a file of data is not one.
        if !matches!(crate::project::parse(&text), Ok(Some(_))) {
            continue;
        }
        let schema = super::project(Some(&text));
        assert_eq!(misfit(&schema, &schema, &read(&text), ""), None, "{path:?}");
        held += 1;
    }
    assert!(held >= 60, "{held} project files were held to the schema");

    let example = crate::REFERENCE.split("```toml\n").nth(1).unwrap().split("```").next().unwrap();
    for schema in [super::project(Some(example)), super::project(None)] {
        assert_eq!(misfit(&schema, &schema, &read(example), ""), None);
    }
    // And every key the example writes is one the schema describes: none is passed
    // over by a table that takes any key.
    let schema = super::project(None);
    assert_eq!(schema["properties"].as_object().unwrap().len(), crate::project::keys::ROOT.len());
}

#[test]
fn a_project_s_mistakes_do_not_fit_and_a_game_s_actions_and_space_are_its_own() {
    let bare = super::project(None);
    let fit = |schema: &Value, text: &str| misfit(schema, schema, &read(text), "");
    for (wrong, says) in [
        ("title = \"x\"\n", ": no \"scene\""),
        ("scene = \"a.toml\"\nscnes = []\n", "scnes: not a key here"),
        ("scene = \"a.toml\"\n[window]\nsise = [1, 2]\n", "window.sise: not a key here"),
        ("scene = \"a.toml\"\n[window]\nfit = \"stretch\"\n", "window.fit: \"stretch\" is not one of"),
        ("scene = \"a.toml\"\nseed = 1.5\n", "seed: 1.5 is not \"integer\""),
        (
            "scene = \"a.toml\"\n[window]\nbackground = 0x1000000\n",
            "window.background: 16777216 is over 16777215",
        ),
        ("scene = \"a.toml\"\n[physics]\nthreads = 2\n", "physics.threads: not a key here"),
        ("scene = \"a.toml\"\nshots = [{ name = \"a\", step = 1, at = 2 }]\n", "shots[0].at: not a key here"),
    ] {
        let said = fit(&bare, wrong).unwrap_or_else(|| panic!("{wrong} fits"));
        assert!(said.starts_with(says), "{said}");
    }
    // A 3D game's physics may say its threads.
    let deep = "scene = \"a.toml\"\nspace = \"3d\"\n[physics]\nthreads = 2\n";
    assert_eq!(fit(&super::project(Some(deep)), deep), None);
    // With the game's actions, an action is one of them, under [ui] and as a key bound.
    let game = "scene = \"a.toml\"\n[input]\nactions = [\"jump\", \"move_x\"]\n";
    let own = super::project(Some(game));
    assert_eq!(own["properties"]["ui"]["properties"]["accept"]["enum"], json!(["jump", "move_x"]));
    assert_eq!(fit(&own, &format!("{game}[input.keys]\njump = \"Space\"\n[ui]\naccept = \"jump\"\n")), None);
    assert!(fit(&own, &format!("{game}[input.keys]\njmp = \"Space\"\n")).is_some());
    assert!(fit(&own, &format!("{game}[ui]\naccept = \"jmp\"\n")).is_some());
    assert!(fit(&own, &format!("{game}recording = [{{ steps = 2, jmp = 1.0 }}]\n")).is_some());
    // A bound key is one of the engine's names, the list `input.keys` gives: all of them.
    let bound = &own["properties"]["input"]["properties"]["keys"]["properties"]["jump"]["anyOf"][0];
    assert_eq!(bound["enum"], json!(crate::bindable()));
    assert!(crate::bindable().len() > 100 && crate::bindable().contains(&"MouseWheel".to_owned()));
    assert!(fit(&own, &format!("{game}[input.keys]\njump = \"Spacebar\"\n")).is_some());
    assert_eq!(fit(&own, &format!("{game}[input.keys]\njump = {{ key = \"F5\" }}\n")), None);
    // A file that does not parse yet still has a schema: the plain one.
    assert_eq!(super::project(Some("scene = ")), bare);
}

#[test]
fn a_project_key_says_what_the_reference_says_of_it() {
    let schema = super::project(None);
    let keys = &schema["properties"];
    assert_eq!(keys["scene"]["description"], json!("required: the scene to load"));
    assert_eq!(keys["seed"]["description"], json!("where `math.random` starts: 0 to 4294967295"));
    assert_eq!(keys["tuning"]["description"], json!("Optional: the numbers the game is tuned by"));
    assert!(keys["tuning"]["x-frost"]["about"].as_str().unwrap().contains("`frost run --set jump=300`"));
    assert_eq!(
        keys["input"]["properties"]["players"]["description"],
        json!("how many players have input, 1 to 16")
    );
    // A key written only as a comment in the example has its words too.
    assert!(keys["test_of"]["description"].as_str().unwrap().starts_with("A saved test"));
    let window = &keys["window"]["properties"];
    assert_eq!(window["background"]["description"], json!("The colour behind everything, as 0xRRGGBB"));
    assert!(window["fit"]["x-frost"]["about"]
        .as_str()
        .unwrap()
        .contains("`frame.size()` reports that frame"));
    let net = &keys["net"]["properties"]["window"]["description"];
    assert_eq!(net, &json!("how many steps may be played on predicted input and so played again, 1 to 16"));
    assert!(keys["physics"]["properties"].get("threads").is_none(), "a 2D game's physics has no threads");
    // Nothing is said twice over: every description is the reference's text.
    let text = crate::REFERENCE.replace("\n# ", " ").replace('\n', " ");
    fn each(value: &Value, found: &mut Vec<String>) {
        if let Some(said) = value.get("description").and_then(Value::as_str) {
            found.push(said.to_owned());
        }
        for inner in value.as_object().into_iter().flat_map(|table| table.values()) {
            each(inner, found);
        }
        for inner in value.as_array().into_iter().flatten() {
            each(inner, found);
        }
    }
    let mut found = Vec::new();
    each(&schema, &mut found);
    assert!(found.len() >= 60, "{} keys are described", found.len());
    for said in found {
        assert!(text.contains(&said), "{said}");
    }
}

#[cfg(feature = "render")]
#[test]
fn a_ground_file_s_schema_is_the_cook_s_keys_in_the_reference_s_words() {
    let schema = super::ground();
    let fit = |text: &str| misfit(&schema, &schema, &read(text), "");
    let mut held = 0;
    for folder in std::fs::read_dir(fixtures()).unwrap().flatten() {
        for file in std::fs::read_dir(folder.path().join("art")).into_iter().flatten().flatten() {
            let path = file.path();
            if path.to_string_lossy().ends_with(".ground.toml") {
                assert_eq!(fit(&std::fs::read_to_string(&path).unwrap()), None, "{path:?}");
                held += 1;
            }
        }
    }
    assert!(held >= 5, "{held} ground files were held to the schema");
    assert_eq!(fit("heights = \"a.png\"\n").as_deref(), Some(": no \"size\""));
    assert_eq!(
        fit("heights = \"a.png\"\nsize = [1, 1]\nhigh = \"4\"\n").as_deref(),
        Some("high: \"4\" is not \"number\"")
    );
    let layer = "heights = \"a.png\"\nsize = [1, 1]\nlayers = [{ image = \"g.png\", tiles = 4 }]\n";
    assert_eq!(fit(layer).as_deref(), Some("layers[0].tiles: not a key here"));
    // Every key the cook reads is described, in a piece of the reference's own sentence.
    let reference = frost_render::REFERENCE.split_whitespace().collect::<Vec<_>>().join(" ");
    let layers = &schema["properties"]["layers"]["items"]["properties"];
    let all = schema["properties"].as_object().unwrap().iter().chain(layers.as_object().unwrap());
    let mut described = 0;
    for (key, said) in all {
        assert!(said.get("type").is_some(), "{key} has a type");
        if let Some(about) = said.get("description").and_then(Value::as_str) {
            assert!(reference.contains(about), "{key}: {about}");
            described += 1;
        }
    }
    assert_eq!(described, 17);
}

#[test]
fn every_schema_keeps_to_the_keywords_of_draft_4_that_taplo_reads() {
    const KNOWN: &[&str] = &[
        "$schema",
        "$ref",
        "title",
        "description",
        "type",
        "properties",
        "additionalProperties",
        "items",
        "required",
        "enum",
        "default",
        "minimum",
        "maximum",
        "minItems",
        "maxItems",
        "anyOf",
        "definitions",
        "x-frost",
        "x-frost-about",
        "x-taplo",
    ];
    /// Walks a schema: `names` is true where the keys are a game's names, not keywords.
    fn walk(value: &Value, names: bool, at: &str) {
        for (key, inner) in value.as_object().into_iter().flatten() {
            assert!(
                names || KNOWN.contains(&key.as_str()),
                "{at}: {key} is not a keyword these schemas keep to"
            );
            match key.as_str() {
                _ if names => walk(inner, false, key),
                "properties" | "definitions" => walk(inner, true, at),
                "items" | "additionalProperties" => walk(inner, false, at),
                "anyOf" => inner.as_array().unwrap().iter().for_each(|one| walk(one, false, at)),
                _ => {}
            }
        }
    }
    let scene = of(&fixtures().join("space/game.toml"));
    for schema in [scene, super::project(None), super::ground()] {
        assert_eq!(schema["$schema"], json!("http://json-schema.org/draft-04/schema#"));
        walk(&schema, false, "");
    }
}

#[test]
fn a_layer_the_game_names_is_its_number_or_one_of_the_names() {
    let folder = frost_platform::test_folder().join(format!("frost_schema_layers_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("game.toml"), "scene = \"s.toml\"\n\n[layers]\nactors = 3\nbackdrop = 0\n")
        .unwrap();
    let scene = "[hero]\nTransform = { x = 0, y = 0 }\nRect = { layer = \"actors\" }\n";
    std::fs::write(folder.join("s.toml"), scene).unwrap();
    let schema = of(&folder.join("game.toml"));
    let layer = &schema["definitions"]["Rect"]["properties"]["layer"];
    assert_eq!(
        layer["anyOf"],
        json!([
            {"type": "integer", "minimum": i32::MIN, "maximum": i32::MAX},
            {"type": "string", "enum": ["backdrop", "actors"]}
        ])
    );
    assert_eq!(
        layer["x-frost"]["names"],
        json!([{"name": "backdrop", "number": 0}, {"name": "actors", "number": 3}])
    );
    let fit = |scene: &str| misfit(&schema, &schema, &read(scene), "");
    assert_eq!(fit(scene), None);
    assert_eq!(fit("[hero]\nRect = { layer = 3 }\n"), None);
    assert!(fit("[hero]\nRect = { layer = \"actor\" }\n").is_some());
    // The project file's own schema takes the table.
    let project = super::project(None);
    let text = std::fs::read_to_string(folder.join("game.toml")).unwrap();
    assert_eq!(misfit(&project, &project, &read(&text), ""), None);
    std::fs::remove_dir_all(folder).unwrap();
}
