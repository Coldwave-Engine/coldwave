//! The session's own tests: a recorded run, its stretches and players, live input, its
//! files and keys, and a game loaded from files.

use std::fs;

use super::*;
use frost_core::{Entity, Value};

fn fixture() -> Session {
    Session::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d/game.toml")).unwrap()
}

fn player(game: &Session) -> Entity {
    let player = game.world().component("Player").unwrap();
    game.world().entities(player).next().expect("the scene has a player")
}

fn number(game: &Session, entity: Entity, component: &str, field: &str) -> f32 {
    match game.world().get(entity, game.world().component(component).unwrap(), field) {
        Ok(Value::F32(value)) => value,
        other => panic!("{component}.{field} is not a number: {other:?}"),
    }
}

fn notes(game: &Session) -> usize {
    game.world().len(game.world().component("Note").unwrap())
}

#[test]
fn the_recorded_run_collects_every_note_and_ends_standing_on_the_platform() {
    let mut game = fixture();
    let player = player(&game);
    assert_eq!(notes(&game), 5);

    // Feet on the ground line are at y 100, so the centre is at 118; on the platform, 196.
    let mut heights_stood_at = Vec::new();
    let mut scores = Vec::new();
    for _ in 0..360 {
        game.step_recorded().unwrap();
        let y = number(&game, player, "Transform", "y");
        let grounded = game.world().get(player, game.world().component("Player").unwrap(), "grounded");
        if grounded == Ok(Value::Bool(true)) && heights_stood_at.last() != Some(&y) {
            heights_stood_at.push(y);
        }
        for event in game.world().events() {
            assert_eq!((game.world().event_name(event.id), event.entity), ("collected", Some(player)));
            scores.push(event.value.clone());
        }
    }
    assert_eq!(game.steps(), 360);
    assert_eq!(heights_stood_at, [118.0, 196.0, 118.0, 196.0], "ground, platform, ground, platform");
    assert_eq!(notes(&game), 0, "every note was touched");
    let counted: Vec<_> = (1..=5).map(|score| Some(Value::F32(score as f32))).collect();
    assert_eq!(scores, counted, "one `collected` event a note, carrying the score kept in `state`");

    // The player has come to rest, so running on past the recording changes nothing.
    let end = game.world().checksum();
    for _ in 0..60 {
        game.step_recorded().unwrap();
    }
    assert_eq!(game.world().checksum(), end);
    let x = number(&game, player, "Transform", "x");
    assert!((18.0..942.0).contains(&x), "still inside the frame, at x = {x}");
}

#[test]
fn two_runs_of_the_recording_give_the_same_checksum_at_every_step() {
    let (mut a, mut b) = (fixture(), fixture());
    let start = a.checksum();
    for _ in 0..360 {
        a.step_recorded().unwrap();
        b.step_recorded().unwrap();
        assert_eq!(a.checksum(), b.checksum());
    }
    assert_ne!(a.checksum(), start, "the world did change");
}

#[test]
fn the_recording_is_played_stretch_by_stretch_and_then_rests() {
    let mut game = fixture();
    let (move_x, jump) = (game.action("move_x").unwrap(), game.action("jump").unwrap());
    let mut played = Vec::new();
    for _ in 0..370 {
        game.step_recorded().unwrap();
        played.push((game.game.played.get(PlayerId(0), move_x), game.game.played.held(PlayerId(0), jump)));
    }
    assert_eq!(played[19], (0.0, false), "the first stretch rests for 20 steps");
    assert_eq!(played[20], (1.0, false));
    assert_eq!(played[75], (1.0, true), "steps 75 and 76 jump");
    assert_eq!(played[77], (1.0, false));
    assert_eq!(played[359], (0.0, false), "six seconds are recorded");
    assert_eq!(played[369], (0.0, false), "and past them everything rests");
    assert_eq!(game.game.played.players(), 1);
}

#[test]
fn each_player_s_stretches_run_on_that_player_s_own_clock() {
    let project = "scene = \"s.toml\"\n[input]\nactions = [\"move\", \"fire\"]\nplayers = 3\nrecording = [\n { steps = 2, move = 1 },\n { player = 2, steps = 1 },\n { steps = 2, move = -1, fire = 1 },\n { player = 2, steps = 2, fire = 1 },\n]\n";
    let files = [("g.toml".to_owned(), project.to_owned()), ("s.toml".to_owned(), String::new())];
    let mut game = Session::from_files(Path::new("g.toml"), files).unwrap();
    let (move_, fire) = (game.action("move").unwrap(), game.action("fire").unwrap());
    let mut seen = Vec::new();
    for _ in 0..5 {
        game.step_recorded().unwrap();
        let of = |player| {
            (game.game.played.get(PlayerId(player), move_), game.game.played.get(PlayerId(player), fire))
        };
        seen.push((of(0), of(1), of(2)));
    }
    let rest = (0.0, 0.0);
    assert_eq!(
        seen,
        [
            ((1.0, 0.0), rest, rest),
            ((1.0, 0.0), rest, (0.0, 1.0)),
            ((-1.0, 1.0), rest, (0.0, 1.0)),
            ((-1.0, 1.0), rest, rest),
            (rest, rest, rest),
        ]
    );
    // What was played comes back in the form it was written in, and plays the same again.
    let recording = game.recording();
    assert_eq!(
        recording,
        "recording = [\n    { steps = 2, move = 1 },\n    { steps = 2, move = -1, fire = 1 },\n    { steps = 1 },\n    { player = 2, steps = 1 },\n    { player = 2, steps = 2, fire = 1 },\n]\n"
    );
    let again =
        format!("scene = \"s.toml\"\n[input]\nactions = [\"move\", \"fire\"]\nplayers = 3\n{recording}");
    let files = [("g.toml".to_owned(), again), ("s.toml".to_owned(), String::new())];
    let mut replay = Session::from_files(Path::new("g.toml"), files).unwrap();
    for _ in 0..5 {
        replay.step_recorded().unwrap();
    }
    assert_eq!(replay.recording(), recording);
}

#[test]
fn live_input_drives_a_step_and_a_reset_starts_again_from_the_files() {
    let mut game = fixture();
    let (start, player) = (game.checksum(), player(&game));
    let x = number(&game, player, "Transform", "x");
    game.set_input(PlayerId(0), game.action("move_x").unwrap(), 1.0);
    for _ in 0..30 {
        game.step().unwrap();
    }
    assert!(number(&game, player, "Transform", "x") > x + 50.0, "held input moved the player");
    assert_eq!(game.name_of(player), Some("player"));

    game.reset().unwrap();
    assert_eq!((game.steps(), game.checksum()), (0, start));
    game.step().unwrap();
    assert_eq!(number(&game, player, "Transform", "x"), x, "a reset puts every input at rest");
}

#[test]
fn a_session_knows_its_files_and_the_keys_its_project_binds() {
    let game = fixture();
    let names: Vec<_> = game.files().iter().map(|file| file.file_name().unwrap().to_str().unwrap()).collect();
    assert_eq!(names, ["game.toml", "demo.toml", "demo.luau"], "the project, the scene, then the scripts");
    assert_eq!(game.script_file(&game.files()[2]), Some("demo.luau"));
    assert_eq!(game.script_file(&game.files()[1]), None, "the scene is not a script");

    let keys: Vec<_> = game
        .keys()
        .iter()
        .map(|key| (key.action.as_str(), key.negative.as_deref(), &*key.positive))
        .collect();
    assert_eq!(keys, [("jump", None, "Space"), ("move_x", Some("A"), "D")]);

    let bare = frost_platform::test_folder().join(format!("frost_remote_bare_{}.toml", std::process::id()));
    fs::write(&bare, "[a]\nTransform = { x = 1 }\n").unwrap();
    let scene = Session::load(&bare).unwrap();
    assert_eq!((scene.files(), scene.keys().len(), scene.scripts().len()), (&[bare.clone()][..], 0, 0));
    fs::remove_file(&bare).unwrap();
}

#[test]
fn a_game_loads_from_files_and_plays_the_same_as_from_disk() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d");
    let text = |name: &str| (name.to_owned(), fs::read_to_string(folder.join(name)).unwrap());
    let files = ["game.toml", "demo.toml", "demo.luau"].map(text);
    let mut game = Session::from_files(Path::new("game.toml"), files.clone()).unwrap();
    let names: Vec<_> = game.files().iter().map(|file| file.to_str().unwrap()).collect();
    assert_eq!(names, ["game.toml", "demo.toml", "demo.luau"]);

    let mut disk = fixture();
    for _ in 0..360 {
        game.step_recorded().unwrap();
        disk.step_recorded().unwrap();
    }
    assert_eq!(game.checksum(), disk.checksum());

    // A missing text is the same error a missing file is, and names the file.
    let error = Session::from_files(Path::new("game.toml"), files[..2].to_vec()).err().unwrap();
    assert_eq!((error.code(), error.file()), ("E0401", Some(Path::new("demo.luau"))));
    assert!(error.to_string().contains("was not handed to the program"), "{error}");

    // In a folder of its own, the files are still named relative to the project.
    let nested = Session::from_files(
        Path::new("games/one/game.toml"),
        files.clone().map(|(name, text)| {
            (if name == "game.toml" { "games/one/game.toml".to_owned() } else { name }, text)
        }),
    )
    .unwrap();
    assert_eq!(nested.files()[2], Path::new("games/one/demo.luau"));
    assert_eq!(nested.path_of("demo.luau"), Path::new("games/one/demo.luau"));
}
