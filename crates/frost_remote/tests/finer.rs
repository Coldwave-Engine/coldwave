//! The view ring (`ring.rs`, `parts/arriving.rs`) on `fixtures/finer`: three boards painted
//! with large pictures, two beside their models and one inside, and a graphics device given
//! less than they take whole.
//!
//! A picture a tool takes is drawn from the settled set, so it is the same bytes whatever
//! arrived before it and in whichever order. (The run with any reach, any budget and any
//! order of arrival: `src/parts/arriving/tests.rs`, which says the order.)

use std::path::{Path, PathBuf};

use frost_remote::Session;

fn game() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/finer/game.toml")
}

/// The fixture's files, its `[stream]` table replaced by `stream` (none for no table).
fn files(stream: Option<&str>) -> Vec<(String, Vec<u8>)> {
    let folder = game().parent().unwrap().to_owned();
    let read = |name: &str| (name.to_owned(), std::fs::read(folder.join(name)).unwrap());
    let project = String::from_utf8(read("game.toml").1).unwrap();
    let (head, _) = project.split_once("\n[stream]\n").expect("the fixture has a view ring");
    let project = format!("{head}\n{}", stream.map_or(String::new(), |keys| format!("[stream]\n{keys}\n")));
    let mut files = vec![("game.toml".to_owned(), project.into_bytes())];
    let names = ["scene.toml", "walk.luau", "art/rings.png", "art/stripes.png"];
    files.extend(names.into_iter().chain(MODELS).map(read));
    files
}

const MODELS: [&str; 3] = ["art/rings.gltf", "art/stripes.gltf", "art/squares.gltf"];

/// The fixture as an export for `profile` carries it: each model as the one cooked from it.
fn exported(profile: &str) -> Vec<(String, Vec<u8>)> {
    let mut files = files(Some("device = \"3MiB\""));
    for (name, bytes) in files.iter_mut().filter(|(name, _)| MODELS.contains(&name.as_str())) {
        let beside = |other: &str| Err(format!("{name} needs no {other} to be cooked"));
        *bytes = frost_remote::model_shipped(Path::new(name), bytes, &beside, profile).unwrap();
        name.push_str(".vmsh");
    }
    files
}

/// A step at which the board in view shows its level: the eye is 1.9 units from the
/// stripes, which are flat a level coarser than the one that view reads.
const SHOWN: u64 = 33;

/// The picture of the game at `step`, or None on a machine with no graphics adapter.
fn shot(session: &mut Session, step: u64) -> Option<Vec<u8>> {
    while session.steps() < step {
        session.step_recorded().unwrap();
    }
    match session.capture() {
        Ok(frame) => Some(frame.png),
        Err(error) if error.to_string().starts_with("E0201") => {
            println!("SKIPPED: {error}");
            None
        }
        Err(error) => panic!("{error}"),
    }
}

#[test]
fn a_shot_is_the_same_bytes_after_three_histories_of_what_arrived_when() {
    // At once: nothing was on the device before the shot. With the floors alone it is another.
    let Some(at_once) = shot(&mut Session::load(&game()).unwrap(), SHOWN) else { return };
    let floors = files(Some(&format!("device = {FLOORS}")));
    let mut floors = Session::from_files(Path::new("game.toml"), floors).unwrap();
    assert_ne!(shot(&mut floors, SHOWN).unwrap(), at_once, "the step shows a level");

    // One at a time: every frame on the way drawn as a played game draws it, its levels
    // arriving behind the frames, each when its job is done.
    let mut live = Session::load(&game()).unwrap();
    let first = shot(&mut live, 0).unwrap();
    while live.steps() < SHOWN {
        live.step_recorded().unwrap();
        live.draw_as_played().unwrap();
    }
    assert_eq!(shot(&mut live, SHOWN).unwrap(), at_once, "after a played flight");

    // Reversed: the far end of the lane first, where the far board is the fine one and the
    // near ones are floors, a shot taken there, and then back.
    let mut back = Session::load(&game()).unwrap();
    let far = shot(&mut back, 150).unwrap();
    assert_ne!(far, at_once);
    back.seek(SHOWN).unwrap();
    assert_eq!(shot(&mut back, SHOWN).unwrap(), at_once, "after the other end of the lane");
    // And the first view again is the first picture.
    back.seek(0).unwrap();
    assert_eq!(shot(&mut back, 0).unwrap(), first);
}

#[test]
fn an_export_that_packs_a_model_s_picture_loads_and_draws_what_the_desktop_draws() {
    // On the web and a phone the far board's picture is a PNG inside its model: whole, 5.6 MB
    // where the device is given 3 MiB. The two beside their models come by level there too.
    for profile in ["desktop", "web", "phone"] {
        let mut there = Session::from_files(Path::new("game.toml"), exported(profile))
            .unwrap_or_else(|error| panic!("{profile}: {error}"));
        let mut here = Session::load(&game()).unwrap();
        for step in [0, SHOWN] {
            let Some(drawn) = shot(&mut there, step) else { return };
            assert!(drawn == shot(&mut here, step).unwrap(), "{profile} at step {step}: another picture");
        }
    }
}

#[test]
fn a_budget_smaller_than_the_floors_is_refused_and_the_view_keys_are_checked() {
    let refused = |stream: &str| {
        Session::from_files(Path::new("game.toml"), files(Some(stream))).err().expect("refused").to_string()
    };
    let said = refused("device = \"200KiB\"");
    assert!(said.starts_with("E0597") && said.contains("262140") && said.contains("204800"), "{said}");
    for (stream, key) in [
        ("reach = -1", "stream.reach"),
        ("reach = \"far\"", "stream.reach"),
        ("keep = 0.5", "stream.keep"),
        ("memory = \"lots\"", "stream.memory"),
        ("first = \"now\"", "stream.first"),
    ] {
        let said = refused(stream);
        assert!(said.contains("E0408") && said.contains(key), "{stream}: {said}");
    }
    // The view ring alone needs no grid of cells, and a grid still needs its three keys.
    assert!(Session::from_files(Path::new("game.toml"), files(Some("first = \"whole\""))).is_ok());
    let said = refused("reach = 10\nload = 1");
    assert!(said.contains("E0576") && said.contains("folder"), "{said}");
}

/// Asks the served game one command.
fn ask(server: &mut frost_remote::Server, method: &str, params: serde_json::Value) -> serde_json::Value {
    let line = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    serde_json::from_str(&server.handle(&line.to_string()).unwrap()).unwrap()
}

fn served() -> frost_remote::Server {
    serving(Session::load(&game()).unwrap())
}

fn serving(session: Session) -> frost_remote::Server {
    use frost_remote::{Dialect, Server, Trust};
    Server::new(session, Dialect::Protocol, Trust::Trusted)
}

/// What is always on the device: three pictures' levels of 128 pixels and smaller.
const FLOORS: u64 = 3 * 4 * (128 * 128 + 64 * 64 + 32 * 32 + 16 * 16 + 8 * 8 + 4 * 4 + 2 * 2 + 1);

#[test]
fn check_warns_of_a_floor_over_a_sixteenth_of_a_budget_and_of_no_other() {
    // Each board's floor is 87,380 bytes: a sixteenth of 1 MiB is under it, of the fixture's
    // 2 MiB of `memory` over it.
    for (stream, warned) in [("memory = \"1MiB\"", true), ("memory = \"2MiB\"\ndevice = \"3MiB\"", false)] {
        let mut server = serving(Session::from_files(Path::new("game.toml"), files(Some(stream))).unwrap());
        let checked = ask(&mut server, "game.check", serde_json::json!({}));
        let said: Vec<&str> = checked["result"]["problems"]
            .as_array()
            .expect("problems")
            .iter()
            .filter(|problem| problem["code"] == "W0465")
            .map(|problem| problem["message"].as_str().unwrap())
            .collect();
        assert_eq!(said.len(), usize::from(warned), "{stream}: {checked}");
        assert!(said.iter().all(|said| said.starts_with("W0465 art/") && said.contains("87380")), "{said:?}");
    }
}

#[test]
fn the_protocol_says_what_the_ring_holds_and_waits_for_the_settled_view() {
    use serde_json::json;
    let mut server = served();
    // Loaded, nothing drawn: nothing is on the device, and every picture is still to come.
    let view = ask(&mut server, "stream.read", json!({}))["result"]["view"].clone();
    assert_eq!(view["budgets"], json!({"memory": 2 << 20, "device": 3 << 20}), "{view}");
    assert_eq!(
        (view["device_bytes"].as_u64(), view["by_kind"]["picture"]["count"].as_u64()),
        (Some(0), Some(3))
    );
    assert_eq!(view["whole"], false);
    let awaited = ask(&mut server, "stream.await", json!({}));
    if awaited["error"]["data"]["code"] == "E0201" {
        println!("SKIPPED: this machine has no graphics adapter (E0201)");
        return;
    }
    let settled = &awaited["result"];
    assert!(settled["loaded_bytes"].as_u64().unwrap() > FLOORS, "more than the floors: {awaited}");
    assert_eq!(settled["whole"], false, "3 MiB does not hold them whole");
    let view = ask(&mut server, "stream.read", json!({}))["result"]["view"].clone();
    let device = view["device_bytes"].as_u64().unwrap();
    assert!((FLOORS + 1..=3 << 20).contains(&device), "{view}");
    assert_eq!((view["pending"].as_u64(), view["cpu_bytes"].as_u64()), (Some(0), Some(0)), "{view}");
    // Settled already: a second wait loads nothing, and the picture taken now loads nothing more.
    assert_eq!(ask(&mut server, "stream.await", json!({}))["result"]["loaded_bytes"], 0);
    assert!(ask(&mut server, "frame.capture", json!({})).get("result").is_some());
    let after = ask(&mut server, "stream.read", json!({}))["result"]["view"].clone();
    assert_eq!(after["by_kind"], view["by_kind"]);
    // No time at all to settle another view in: E0598, naming a picture still to come.
    ask(&mut server, "game.step", json!({"steps": 150}));
    let late = ask(&mut server, "stream.await", json!({"timeout_ms": 0}));
    assert_eq!(late["error"]["data"]["code"], "E0598", "{late}");
    assert!(late["error"]["message"].as_str().unwrap().contains("art/"), "{late}");
    // And with time, it settles.
    assert!(ask(&mut server, "stream.await", json!({}))["result"]["loaded_bytes"].as_u64().unwrap() > 0);
}

#[test]
fn a_played_game_s_frames_never_wait_and_come_to_the_settled_view_by_themselves() {
    use serde_json::json;
    use std::time::{Duration, Instant};
    let mut server = served();
    match server.session().draw_as_played() {
        Err(error) if error.to_string().starts_with("E0201") => return println!("SKIPPED: {error}"),
        drawn => drawn.unwrap(),
    }
    // The first frame waited for the floors and for nothing else.
    let view = ask(&mut server, "stream.read", json!({}))["result"]["view"].clone();
    assert_eq!(view["device_bytes"].as_u64(), Some(FLOORS), "{view}");
    // Standing still, the finer levels arrive behind the frames, with nobody waiting.
    let until = Instant::now() + Duration::from_secs(60);
    let mut frames = 0;
    let view = loop {
        server.session().draw_as_played().unwrap();
        frames += 1;
        let view = ask(&mut server, "stream.read", json!({}))["result"]["view"].clone();
        if frames > 8 && view["pending"] == 0 && view["cpu_bytes"] == 0 {
            break view;
        }
        assert!(Instant::now() < until, "after {frames} frames: {view}");
        std::thread::sleep(Duration::from_millis(2));
    };
    let device = view["device_bytes"].as_u64().unwrap();
    assert!((FLOORS + 1..=3 << 20).contains(&device), "{view}");
    // What a played game came to is what a tool's picture is drawn from: nothing more to load.
    assert_eq!(ask(&mut server, "stream.await", json!({}))["result"]["loaded_bytes"], 0);
    let after = ask(&mut server, "stream.read", json!({}))["result"]["view"].clone();
    assert_eq!(after["by_kind"], view["by_kind"]);
    // And a hundred frames more load nothing: no level comes and goes while nothing moves.
    for _ in 0..100 {
        server.session().draw_as_played().unwrap();
    }
    let later = ask(&mut server, "stream.read", json!({}))["result"]["view"].clone();
    assert_eq!(later["by_kind"], view["by_kind"]);
}

/// How many pixels of two pictures differ, of how many, and by how many levels at most.
fn apart(a: &[u8], b: &[u8]) -> (usize, usize, u8) {
    let [(_, _, a), (_, _, b)] = [a, b].map(|png| frost_assets::image::decode(png).unwrap());
    assert_eq!(a.len(), b.len());
    let pixels = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0);
    let off = pixels.map(|(a, b)| (0..4).map(|k| a[k].abs_diff(b[k])).max().unwrap_or(0));
    off.fold((0, 0, 0), |(moved, all, most), by| (moved + usize::from(by > 0), all + 1, most.max(by)))
}

#[test]
fn a_ring_with_room_for_everything_draws_what_a_game_with_none_draws_from_less() {
    use frost_remote::{Dialect, Server, Trust};
    // Posed characters (their parts are anywhere their models reach) and what a
    // first-person game holds (seen through its own lens), each with pictures of 1024; the
    // second's are so near that every level is read.
    for (name, steps, less) in [("retarget", [10u64, 45, 85], true), ("viewmodel", [150, 300, 450], false)] {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name);
        let over = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("finer-{name}"));
        std::fs::create_dir_all(&over).unwrap();
        let project = std::fs::read_to_string(folder.join("game.toml")).unwrap();
        let ring = "\n[stream]\nreach = \"all\"\nmemory = \"all\"\ndevice = \"all\"\n";
        std::fs::write(over.join("game.toml"), project + ring).unwrap();
        let mut plain = Session::load(&folder.join("game.toml")).unwrap();
        let ringed = Session::load_over(&folder.join("game.toml"), &[over], &[], &folder).unwrap();
        let mut ringed = Server::new(ringed, Dialect::Protocol, Trust::Trusted);
        for step in steps {
            let Some(whole) = shot(&mut plain, step) else { return };
            // A hundredth of a part's surface may be read finer than its want: a pixel there
            // is a level or two of 255 off.
            let (moved, all, most) = apart(&shot(ringed.session(), step).unwrap(), &whole);
            assert!(moved * 10_000 <= all && most <= 2, "{name} at step {step}: {moved} of {all}, by {most}");
        }
        // The first's from fewer levels than its pictures have.
        let view = ask(&mut ringed, "stream.read", serde_json::json!({}))["result"]["view"].clone();
        assert_eq!((&view["whole"], &view["pending"]), (&(!less).into(), &0.into()), "{name}: {view}");
    }
}
