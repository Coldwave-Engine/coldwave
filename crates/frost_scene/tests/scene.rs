//! Headless tests for loading and saving text scenes.

use frost_core::{Schema, Value, World};
use frost_scene::{load, save, SceneError};

fn world() -> World {
    let mut world = World::new();
    world.declare(Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0))).unwrap();
    world
        .declare(
            Schema::new("Sprite")
                .field("image", Value::Str(String::new()))
                .field("layer", Value::I32(0))
                .field("visible", Value::Bool(true)),
        )
        .unwrap();
    world.declare(Schema::new("Player")).unwrap();
    world
}

const LEVEL: &str = r#"
# A tiny level.
[player]
Transform = { x = 2, y = 1.5 }
Sprite = { image = "art/player.png", layer = 3 }
Player = {}

[coin]
Transform = { x = -4.25 }

[coin.Sprite]
image = "art/coin.png"
visible = false
"#;

#[test]
fn a_scene_loads_entities_components_and_values() {
    let mut world = world();
    load(&mut world, LEVEL).unwrap();
    let transform = world.component("Transform").unwrap();
    let sprite = world.component("Sprite").unwrap();
    let player = world.named("player").unwrap();
    let coin = world.named("coin").unwrap();

    assert_eq!(world.entity_count(), 2);
    assert_eq!(world.get(player, transform, "x"), Ok(Value::F32(2.0)), "a whole number fills a float");
    assert_eq!(world.get(player, transform, "y"), Ok(Value::F32(1.5)));
    assert_eq!(world.get(player, sprite, "layer"), Ok(Value::I32(3)));
    assert_eq!(world.get(player, sprite, "visible"), Ok(Value::Bool(true)), "left out, so the default");
    assert!(world.has(player, world.component("Player").unwrap()));
    assert_eq!(world.get(coin, transform, "y"), Ok(Value::F32(0.0)));
    assert_eq!(world.get(coin, sprite, "image"), Ok(Value::Str("art/coin.png".into())));
    assert_eq!(world.get(coin, sprite, "visible"), Ok(Value::Bool(false)));
}

#[test]
fn saving_is_stable_and_reads_back_to_the_same_world() {
    let mut first = world();
    load(&mut first, LEVEL).unwrap();
    let text = save(&first);
    assert_eq!(
        text,
        r#"[coin]
Transform = { x = -4.25, y = 0.0 }
Sprite = { image = "art/coin.png", layer = 0, visible = false }

[player]
Transform = { x = 2.0, y = 1.5 }
Sprite = { image = "art/player.png", layer = 3, visible = true }
Player = {}
"#
    );

    let mut second = world();
    load(&mut second, &text).unwrap();
    assert_eq!(save(&second), text, "save, load, save gives the same bytes");
    assert_eq!(first.checksum(), second.checksum());
}

#[test]
fn awkward_names_and_strings_survive_a_round_trip() {
    let mut world = world();
    let sprite = world.component("Sprite").unwrap();
    load(&mut world, "").unwrap();
    let entity = world.spawn();
    world.insert(entity, sprite).unwrap();
    world.set(entity, sprite, "image", Value::Str("a \"quoted\" \\ path\n\ttab é".into())).unwrap();
    world.name(entity, "door 1.left").unwrap();

    let text = save(&world);
    let mut second = self::world();
    load(&mut second, &text).unwrap();
    let loaded = second.named("door 1.left").unwrap();
    assert_eq!(second.get(loaded, sprite, "image"), world.get(entity, sprite, "image"));
}

#[test]
fn a_despawned_entity_is_left_out_of_the_file() {
    let mut world = world();
    load(&mut world, LEVEL).unwrap();
    world.despawn(world.named("coin").unwrap());
    let text = save(&world);
    assert!(text.starts_with("[player]"));
    assert!(!text.contains("coin"));
}

#[test]
fn every_error_has_a_code_a_line_and_a_suggestion() {
    let cases: [(&str, &str, usize, &str); 6] = [
        ("[a]\nTransform = { x = }", "E0101", 2, "not valid TOML"),
        ("a = 3", "E0102", 1, "`a` must be a table"),
        ("[a]\nTransform = 3", "E0102", 2, "`a.Transform` must be a table"),
        (
            "[a]\n\nSprit = {}",
            "E0103",
            3,
            "Did you mean \"Sprite\"? Declared components: Player, Sprite, Transform.",
        ),
        ("[a]\nTransform = { x = 1,\n  z = 2 }", "E0104", 3, "Its fields: x, y."),
        (
            "[a]\nTransform = { x = 1 }\nSprite = { layer = \"top\" }",
            "E0105",
            3,
            "`a.Sprite.layer` must be a whole number",
        ),
    ];
    for (text, code, line, says) in cases {
        let mut world = world();
        let error = load(&mut world, text).unwrap_err();
        assert_eq!((error.code(), error.line()), (code, Some(line)), "{text:?}");
        let message = error.to_string();
        assert!(message.starts_with(&format!("{code} line {line}: ")), "{message}");
        assert!(message.contains(says), "{message}");
        assert_eq!(world.entity_count(), 0, "a failed load leaves nothing behind: {text:?}");
    }
}

/// A mistyped name says what it most likely meant, then the whole list; one check
/// names every line with the same unknown component, not only the first it met.
#[test]
fn an_unknown_name_says_what_it_meant_and_every_place_it_is() {
    let mut world = world();
    let text = "[b]\nTransform = {}\nSprit = {}\n\n[a]\nSprit = { layer = 1 }\n\n[c.Sprit]\nlayer = 2\n";
    let message = load(&mut world, text).unwrap_err().to_string();
    let (line, others) = match message.starts_with("E0103 line 3") {
        true => (3, "6, 8"),
        false => (6, "3, 8"),
    };
    assert_eq!(
        message,
        format!("E0103 line {line}: entity `{}` uses component `Sprit`, which is not declared. So does lines {others}. Did you mean \"Sprite\"? Declared components: Player, Sprite, Transform.", if line == 3 { "b" } else { "a" })
    );
    // A name near none: the line to write that declares it.
    let mut world = self::world();
    let message = load(&mut world, "[a]\nHealth = { now = 3 }\n").unwrap_err().to_string();
    assert_eq!(
        message,
        "E0103 line 2: entity `a` uses component `Health`, which is not declared. To make it a component of your own, declare it in the project file, under `[components]`: `Health = { value = 0 }`, each field with its starting value. Declared components: Player, Sprite, Transform."
    );
    let mut world = self::world();
    let message = load(&mut world, "[a]\nSprite = { lyer = 1 }").unwrap_err().to_string();
    assert!(
        message.starts_with(
            "E0104 line 2: `a.Sprite` has no field `lyer`. Did you mean \"layer\"? Its fields: "
        ),
        "{message}"
    );
}

#[test]
fn a_number_too_large_for_the_field_is_a_type_error_not_a_wrap() {
    let mut world = world();
    let error = load(&mut world, "[a]\nSprite = { layer = 5000000000 }").unwrap_err();
    assert!(matches!(error, SceneError::WrongType { .. }));
}

#[test]
fn a_scene_cannot_take_a_name_that_is_in_the_world_and_leaves_nothing_behind() {
    let mut world = world();
    load(&mut world, LEVEL).unwrap();
    let before = (world.entity_count(), world.checksum());
    let error = load(&mut world, "[lamp]\nTransform = {}\n\n[coin]\nTransform = {}\n").unwrap_err();
    assert_eq!(
        error.to_string(),
        "E0106 line 4: an entity named `coin` is already in the world, and a name belongs to one entity. Rename this one, or remove the other before loading the scene."
    );
    assert_eq!((world.entity_count(), world.named("lamp")), (before.0, None), "the lamp was taken out again");
}

#[test]
fn a_number_the_game_names_is_written_by_its_name_or_as_itself() {
    let mut world = world();
    let sprite = world.component("Sprite").unwrap();
    world.name_values(sprite, "layer", &[("actors".to_owned(), 3), ("backdrop".to_owned(), -1)]);
    load(&mut world, "[a]\nSprite = { layer = \"actors\" }\n[b]\nSprite = { layer = -1 }\n").unwrap();
    let layer = |name: &str| world.get(world.named(name).unwrap(), sprite, "layer").unwrap();
    assert_eq!((layer("a"), layer("b")), (Value::I32(3), Value::I32(-1)));
    // The world holds the number, which is what is written back.
    assert!(save(&world).contains("layer = 3"), "{}", save(&world));
    // A name it has not is refused, with those it has, lowest number first.
    let error = load(&mut world, "[c]\nSprite = { layer = \"actor\" }\n").unwrap_err();
    assert_eq!(
        error.to_string(),
        "E0108 line 2: `c.Sprite.layer` is \"actor\", which is no name the game gives. Did you mean \"actors\"? Its names: backdrop, actors. Write one of them, or the whole number."
    );
    assert_eq!(world.named("c"), None, "nothing is left behind");
    // A field with no names takes no string, and a string field is not a name.
    let wrong = load(&mut world, "[d]\nSprite = { visible = \"actors\" }\n").unwrap_err();
    assert!(matches!(wrong, SceneError::WrongType { .. }), "{wrong}");
    load(&mut world, "[e]\nSprite = { image = \"actors\" }\n").unwrap();
}

/// A part's preset is written before the fields beside it, whatever their order, so they
/// change it; a name that is no preset is refused with the presets.
#[test]
fn a_preset_is_written_first_and_the_fields_beside_it_change_it() {
    const GLOW: frost_core::Presets =
        &[("dim", &[("image", frost_core::Given::Text("dim.png")), ("layer", frost_core::Given::Whole(3))])];
    let mut world = World::new();
    let lamp = Schema::new("Lamp")
        .field("image", Value::Str(String::new()))
        .field("layer", Value::I32(0))
        .field("look", Value::Str(String::new()))
        .presets("look", GLOW, &["dim"]);
    let lamp = world.declare(lamp).unwrap();
    load(&mut world, "[a]\nLamp = { image = \"mine.png\", look = \"dim\" }\n").unwrap();
    let a = world.named("a").unwrap();
    assert_eq!(world.get(a, lamp, "image"), Ok(Value::Str("mine.png".to_owned())));
    assert_eq!(world.get(a, lamp, "layer"), Ok(Value::I32(3)));
    let refused = load(&mut world, "[b]\nLamp = { look = \"dime\" }\n").unwrap_err();
    assert!(matches!(refused, SceneError::UnknownPreset { .. }), "{refused}");
    assert_eq!(refused.to_string(), "E0109 line 2: `b.Lamp.look` is \"dime\", which is no preset. Did you mean \"dim\"? The presets: dim.");
}
