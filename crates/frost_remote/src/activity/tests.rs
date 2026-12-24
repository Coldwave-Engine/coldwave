//! What the system says is step input: a leave and return between two callbacks, a turn.

use std::path::{Path, PathBuf};

use crate::{Dialect, Server, Session, Trust};
use serde_json::json;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/away/game.toml")
}

fn events(session: &Session) -> Vec<String> {
    session
        .world()
        .events()
        .iter()
        .map(|event| {
            assert_eq!(event.entity, None);
            assert_eq!(event.value, None);
            session.world().event_name(event.id).to_owned()
        })
        .collect()
}

#[test]
fn a_live_pair_is_seen_on_its_steps_and_replays_from_the_written_input() {
    let mut live = Session::load(&fixture()).unwrap();
    let mut recorded = Session::load(&fixture()).unwrap();
    let mut sums = Vec::new();
    for step in 1..=8 {
        if step == 2 {
            live.set_active(false);
            live.set_active(false);
        }
        if step == 5 {
            live.set_active(true);
            live.set_active(true);
        }
        live.step().unwrap();
        recorded.step_recorded().unwrap();
        let expected = match step {
            2 => vec!["away"],
            5 => vec!["back"],
            _ => vec![],
        };
        assert_eq!(events(&live), expected);
        assert_eq!(events(&recorded), expected);
        assert_eq!(live.checksum(), recorded.checksum());
        sums.push(live.checksum());
    }
    let mut server = Server::new(live, Dialect::Protocol, Trust::Write);
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "script.state", "params": {}});
    let reply: serde_json::Value =
        serde_json::from_str(&server.handle(&request.to_string()).unwrap()).unwrap();
    let state = &reply["result"]["states"]["main.luau"];
    assert_eq!(state["away"], json!([2]));
    assert_eq!(state["back"], json!([5]));
    let text = server.session().recording();
    let mut again = Session::load(&fixture()).unwrap();
    again.play_recording(Path::new("run.toml"), &text).unwrap();
    for sum in sums {
        again.step_recorded().unwrap();
        assert_eq!(again.checksum(), sum);
    }
    assert_eq!(again.recording(), text);
}

#[test]
fn two_transitions_before_one_step_survive_snapshots_and_moments() {
    let mut live = Session::load(&fixture()).unwrap();
    let before = live.checksum();
    live.set_active(false);
    live.set_active(true);
    assert_eq!(live.checksum(), before, "queuing input changes no world state");
    let (snapshot, _) = live.snapshot().unwrap();
    let moment = live.moment();
    live.step().unwrap();
    let sum = live.checksum();
    let text = live.recording();
    assert_eq!(events(&live), ["away", "back"]);
    for _ in 0..2 {
        live.restore(snapshot).unwrap();
        live.step().unwrap();
        assert_eq!(live.checksum(), sum);
        assert_eq!(live.recording(), text);
    }
    let mut other = Session::load(&fixture()).unwrap();
    other.put_moment(&moment).unwrap();
    other.step().unwrap();
    assert_eq!(other.checksum(), sum);
    assert_eq!(other.recording(), text);
    let mut again = Session::load(&fixture()).unwrap();
    again.play_recording(Path::new("run.toml"), &text).unwrap();
    again.step_recorded().unwrap();
    assert_eq!(events(&again), ["away", "back"]);
    assert_eq!(again.checksum(), sum);
}

#[test]
fn replays_ignore_live_activity_and_reject_bad_activity_without_replacing_input() {
    let mut game = Session::load(&fixture()).unwrap();
    game.set_active(false);
    game.step_recorded().unwrap();
    assert!(events(&game).is_empty());
    let before = game.recording();
    for activity in [
        "[{ step = 0, event = \"away\" }]",
        "[{ step = 2, event = \"sleep\" }]",
        "[{ step = 3, event = \"away\" }, { step = 2, event = \"back\" }]",
        "[{ event = \"away\" }]",
        "[{ step = 2, event = \"away\", extra = true }]",
    ] {
        let text = format!("activity = {activity}\n");
        let error = game.play_recording(Path::new("run.toml"), &text).unwrap_err();
        assert!(error.to_string().contains("activity"), "{error}");
        assert_eq!(game.recording(), before);
    }
    game.step_recorded().unwrap();
    assert_eq!(events(&game), ["away"], "the original recording still plays");
}

#[test]
fn a_game_that_ignores_window_events_keeps_its_checksum() {
    let path = fixture().parent().unwrap().join("../2d/game.toml");
    let mut plain = Session::load(&path).unwrap();
    let mut notified = Session::load(&path).unwrap();
    for step in 1..=12 {
        notified.set_active(step != 3 && step != 4);
        notified.step().unwrap();
        plain.step().unwrap();
        assert_eq!(notified.checksum(), plain.checksum(), "step {step}");
    }
}

#[test]
fn a_local_focus_change_does_not_change_one_network_peer() {
    use crate::Rollback;
    use frost_core::PlayerId;
    let mut plain = Session::load(&fixture()).unwrap();
    let mut notified = Session::load(&fixture()).unwrap();
    let mut left = Rollback::new(&plain, 8).unwrap();
    let mut right = Rollback::new(&notified, 8).unwrap();
    for step in 1..=8 {
        notified.set_active(step != 2);
        left.give(step, PlayerId(0), &[0.0]).unwrap();
        right.give(step, PlayerId(0), &[0.0]).unwrap();
        left.advance(&mut plain).unwrap();
        right.advance(&mut notified).unwrap();
        assert_eq!(notified.checksum(), plain.checksum());
        assert!(events(&notified).is_empty());
    }
}

#[test]
fn a_recording_with_safe_insets_and_activity_writes_and_replays_both() {
    let mut live = Session::load(&fixture()).unwrap();
    live.set_safe([10.0, 12.0, 0.0, 6.5]).unwrap();
    let mut sums = Vec::new();
    for step in 1..=6 {
        if step == 2 {
            live.set_active(false);
        }
        if step == 4 {
            live.set_active(true);
        }
        live.step().unwrap();
        sums.push((live.checksum(), events(&live)));
    }
    let text = live.recording();
    assert!(text.starts_with("safe = [10, 12, 0, 6.5]\n"), "{text}");
    assert!(text.contains("activity = ["), "{text}");
    let mut again = Session::load(&fixture()).unwrap();
    again.play_recording(Path::new("run.toml"), &text).unwrap();
    assert_eq!(again.frame_safe(), [10.0, 12.0, 0.0, 6.5]);
    for (sum, seen) in sums {
        again.step_recorded().unwrap();
        assert_eq!(events(&again), seen);
        assert_eq!(again.checksum(), sum);
    }
    assert_eq!(again.recording(), text);
}

fn bleed() -> Session {
    Session::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/bleed/game.toml")).unwrap()
}

/// Where the interface put `fixtures/bleed`'s plate, anchored 8 units in from the left
/// of the frame's safe part.
fn plate(session: &Session) -> f32 {
    let world = session.world();
    let (plate, transform) = (world.named("plate").unwrap(), world.component("Transform").unwrap());
    match world.get(plate, transform, "x").unwrap() {
        frost_core::Value::F32(x) => x,
        other => panic!("{other:?}"),
    }
}

fn names(session: &Session) -> Vec<&str> {
    session.world().events().iter().map(|event| session.world().event_name(event.id)).collect()
}

#[test]
fn a_phone_turned_over_moves_the_insets_at_a_step_and_the_game_goes_on() {
    // An Android phone on its side, its cutout at the left: turned over, it is at the right.
    let mut live = bleed();
    live.set_safe([80.0, 0.0, 0.0, 21.0]).unwrap();
    live.step().unwrap();
    let before = plate(&live);
    let (kept, _) = live.snapshot().unwrap();
    assert!(live.turn_safe([0.0, 80.0, 0.0, 21.0]), "new insets wait for the next step");
    assert!(!live.turn_safe([0.0, 80.0, 0.0, 21.0]), "said once");
    assert_eq!(live.frame_safe(), [80.0, 0.0, 0.0, 21.0], "nothing moves between steps");
    let mut sums = vec![live.checksum()];
    live.step().unwrap();
    assert_eq!(live.steps(), 2, "the game goes on: it is not started again");
    assert_eq!(names(&live), ["reshaped"]);
    assert_eq!(live.frame_safe(), [0.0, 80.0, 0.0, 21.0]);
    assert_eq!(plate(&live), before - 80.0, "the interface is laid out again in that step");
    sums.push(live.checksum());
    // The insets the game has are not said again; the first ones, turned back to, are.
    assert!(!live.turn_safe([0.0, 80.0, 0.0, 21.0]));
    live.step().unwrap();
    assert!(names(&live).is_empty());
    sums.push(live.checksum());
    let text = live.recording();
    assert!(text.starts_with("safe = [80, 0, 0, 21]\n"), "the head is what the run started with: {text}");
    assert!(text.contains("{ step = 2, event = \"reshaped\", safe = [0, 80, 0, 21] }"), "{text}");
    // The recording plays to the same worlds, and writes itself again.
    let mut again = bleed();
    again.play_recording(Path::new("run.toml"), &text).unwrap();
    assert_eq!(again.frame_safe(), [80.0, 0.0, 0.0, 21.0]);
    for sum in &sums {
        again.step_recorded().unwrap();
        assert_eq!(again.checksum(), *sum);
    }
    assert_eq!((again.frame_safe(), again.recording()), ([0.0, 80.0, 0.0, 21.0], text));
    // A moment from before the turn has the insets of before it, and plays on the same.
    live.restore(kept).unwrap();
    assert_eq!((live.frame_safe(), plate(&live)), ([80.0, 0.0, 0.0, 21.0], before));
    assert!(live.turn_safe([0.0, 80.0, 0.0, 21.0]));
    live.step().unwrap();
    assert_eq!((live.checksum(), plate(&live)), (sums[1], before - 80.0));
    // Another game's moment (a network peer's) brings its insets with it.
    let mut other = bleed();
    other.set_safe([80.0, 0.0, 0.0, 21.0]).unwrap();
    other.put_moment(&live.moment()).unwrap();
    assert_eq!(other.frame_safe(), [0.0, 80.0, 0.0, 21.0]);
    other.step().unwrap();
    assert_eq!(other.checksum(), sums[2]);
}

#[test]
fn a_recording_says_a_turn_s_insets_or_is_refused() {
    let mut game = bleed();
    for activity in [
        "[{ step = 2, event = \"reshaped\" }]",
        "[{ step = 2, event = \"reshaped\", safe = [1, 2, 3] }]",
        "[{ step = 2, event = \"reshaped\", safe = [1, 2, 3, -4] }]",
        "[{ step = 2, event = \"away\", safe = [1, 2, 3, 4] }]",
    ] {
        let error =
            game.play_recording(Path::new("run.toml"), &format!("activity = {activity}\n")).unwrap_err();
        assert!(error.to_string().contains("activity[0]"), "{error}");
    }
    let text = "activity = [\n    { step = 1, event = \"reshaped\", safe = [0.5, 0, 0, 7] },\n]\nrecording = [\n    { steps = 1 },\n]\n";
    game.play_recording(Path::new("run.toml"), text).unwrap();
    assert_eq!(game.frame_safe(), [0.0; 4], "a recording with no `safe` starts with none");
    game.step_recorded().unwrap();
    assert_eq!((game.frame_safe(), game.recording().as_str()), ([0.5, 0.0, 0.0, 7.0], text));
}

#[test]
fn low_memory_lets_go_of_garbage_at_once_and_tells_the_game_at_a_step() {
    let project = "scene = \"s.toml\"\nscripts = [\"g.luau\"]\n";
    let script = "state.heard = 0\nfunction step(dt)\n  local junk = {}\n  for i = 1, 4000 do junk[i] = { i, tostring(i) } end\n  for _ in events(\"memory\") do state.heard += 1 end\nend\n";
    let game = || {
        let files = [
            ("g.toml".to_owned(), project.to_owned()),
            ("s.toml".to_owned(), String::new()),
            ("g.luau".to_owned(), script.to_owned()),
        ];
        Session::from_files(Path::new("g.toml"), files).unwrap()
    };
    let (mut live, mut plain) = (game(), game());
    live.step().unwrap();
    plain.step().unwrap();
    let freed = live.low_memory();
    assert!(freed.scripts > 100_000, "a step's garbage is given back at once: {freed:?}");
    assert_eq!(live.checksum(), plain.checksum(), "nothing of the world moves");
    assert!(live.low_memory().scripts < freed.scripts, "and little is left to give");
    live.step().unwrap();
    assert_eq!(names(&live), ["memory"], "said once, however often the system warned");
    let sum = live.checksum();
    let text = live.recording();
    assert!(text.contains("{ step = 2, event = \"memory\" }"), "{text}");
    let mut again = game();
    again.play_recording(Path::new("run.toml"), &text).unwrap();
    again.step_recorded().unwrap();
    again.step_recorded().unwrap();
    assert_eq!((again.checksum(), again.recording()), (sum, text), "a replay hears it at the same step");
    // A game that does not listen plays the same game.
    let path = fixture().parent().unwrap().join("../2d/game.toml");
    let (mut warned, mut plain) = (Session::load(&path).unwrap(), Session::load(&path).unwrap());
    for step in 1..=12 {
        warned.low_memory();
        warned.step().unwrap();
        plain.step().unwrap();
        assert_eq!(warned.checksum(), plain.checksum(), "step {step}");
    }
}

#[test]
fn a_pad_that_comes_or_goes_is_said_about_its_player_at_a_step() {
    use frost_platform::{Devices, Pad};
    let project = "scene = \"s.toml\"\nscripts = [\"p.luau\"]\n[input]\nactions = [\"use\"]\n[input.keys]\nuse = [\"Space\", \"PadA\"]\n";
    let script = "state.pads = {}\nfunction step(dt)\n  for _, e in events(\"pad_came\") do table.insert(state.pads, e.value) end\n  for _, e in events(\"pad_gone\") do table.insert(state.pads, -1 - e.value) end\nend\n";
    let game = || {
        let files = [
            ("g.toml".to_owned(), project.to_owned()),
            ("s.toml".to_owned(), String::new()),
            ("p.luau".to_owned(), script.to_owned()),
        ];
        Session::from_files(Path::new("g.toml"), files).unwrap()
    };
    let said = |session: &Session| -> Vec<(String, Option<frost_core::Value>)> {
        let world = session.world();
        world
            .events()
            .iter()
            .map(|event| (world.event_name(event.id).to_owned(), event.value.clone()))
            .collect()
    };
    let mut live = game();
    let mut play = crate::Play::new(&live).unwrap();
    let mut devices = Devices::default();
    let mut sums = Vec::new();
    let mut frame = |live: &mut Session, devices: Devices| {
        play.input(live, devices, (320, 180));
        live.step().unwrap();
        sums.push(live.checksum());
        said(live)
    };
    assert!(frame(&mut live, devices).is_empty(), "no pad, nothing said");
    // A pad that is there and holds nothing is still a pad that came; a second pad is
    // nobody's in a game of one player.
    devices.pads[0] = Pad::standard(0, [0.0; 4]);
    devices.pads[1] = Pad::standard(0, [0.0; 4]);
    let one = Some(frost_core::Value::I32(0));
    assert_eq!(frame(&mut live, devices), [("pad_came".to_owned(), one.clone())]);
    assert!(frame(&mut live, devices).is_empty(), "said once");
    devices.pads[0] = Pad::REST;
    assert_eq!(frame(&mut live, devices), [("pad_gone".to_owned(), one)]);
    let text = live.recording();
    assert!(text.contains("{ step = 2, event = \"pad_came\", player = 0 }"), "{text}");
    assert!(text.contains("{ step = 4, event = \"pad_gone\", player = 0 }"), "{text}");
    // A recording says them again at their steps, to the same worlds.
    let mut again = game();
    again.play_recording(Path::new("run.toml"), &text).unwrap();
    for sum in &sums {
        again.step_recorded().unwrap();
        assert_eq!(again.checksum(), *sum);
    }
    assert_eq!(again.recording(), text);
    for activity in [
        "[{ step = 2, event = \"pad_gone\" }]",
        "[{ step = 2, event = \"pad_came\", player = 16 }]",
        "[{ step = 2, event = \"away\", player = 0 }]",
    ] {
        let error =
            again.play_recording(Path::new("run.toml"), &format!("activity = {activity}\n")).unwrap_err();
        assert!(error.to_string().contains("activity[0]"), "{error}");
    }
}

/// A system short of memory takes the pixels of the pictures on the graphics device, which
/// draws from its own copy: in `fixtures/blocks`, a painted sky and hill, an atlas and a
/// picture kept as its pixels, most in the device's blocks. The next picture is the same
/// picture; once the device is new each is read again from its file and drawn the same,
/// and can be given back again.
#[test]
fn low_memory_gives_back_the_pictures_on_the_device_and_draws_the_same() {
    let path = fixture().parent().unwrap().join("../blocks/game.toml");
    let mut session = Session::load(&path).unwrap();
    for _ in 0..30 {
        session.step().unwrap();
    }
    let before = match session.pixels() {
        Ok(pixels) => pixels,
        Err(error) if error.to_string().starts_with("E0201") => {
            println!("SKIPPED: this machine has no graphics adapter");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    let freed = session.low_memory();
    assert!(freed.pictures > 20_000, "the pictures' pixels are given back: {freed:?}");
    println!("fixtures/blocks gave back {} bytes of its pictures' pixels", freed.pictures);
    assert_eq!(session.low_memory().pictures, 0, "and none is left to give");
    assert!(session.pixels().unwrap() == before, "the next picture is the same");
    assert!(session.game.painter.renderer.gone("art/sky.png"));
    let folder = path.parent().unwrap().to_owned();
    session.game.painter.device_changed(&session.source, &folder, &session.game.images);
    assert!(!session.game.painter.renderer.gone("art/sky.png"), "read again from its file");
    assert!(session.pixels().unwrap() == before, "drawn the same on the new device");
    assert_eq!(session.low_memory().pictures, freed.pictures, "and given back again");
}
