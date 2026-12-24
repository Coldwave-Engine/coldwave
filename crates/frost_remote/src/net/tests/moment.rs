//! A moment of a game as bytes (`VMOM`, `snapshot/moment.rs`): written, read into
//! another session of the same files, and played on, it goes on as the game it was
//! taken of did, bit for bit; written again, it is the same bytes. And bytes that are not
//! a whole moment of this game are refused, never a panic.

use std::path::Path;

use crate::session::Session;

fn game(file: &str) -> Session {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../").join(file);
    Session::load(&path).unwrap_or_else(|error| panic!("{file}: {error}"))
}

/// Plays `file` to `at` on its recording, writes the moment, reads it into a fresh
/// session, and requires both to come to the same checksum at each of the next `then`
/// steps, and the moment read to write the same bytes. Answers the moment's size.
fn goes_on_from_bytes(file: &str, at: u64, then: u64) -> usize {
    let mut first = game(file);
    for _ in 0..at {
        first.step_recorded().unwrap();
    }
    let bytes = first.moment();
    let mut second = game(file);
    second.put_moment(&bytes).unwrap_or_else(|error| panic!("{file} at {at}: {error}"));
    assert_eq!(second.steps(), at);
    // Box2D's restore leaves a few bytes of its image otherwise than it found them (as a
    // put-back in memory does too: the next steps are the same), so the bytes are held
    // to the game put back in memory, and a moment read and written again is a fixed
    // point.
    let mut put = game(file);
    for _ in 0..at {
        put.step_recorded().unwrap();
    }
    let kept = put.game.keep();
    put.game.put_back(&kept);
    let again = second.moment();
    assert!(again == put.moment(), "{file} at {at}: the moment read writes what the moment put back writes");
    let mut third = game(file);
    third.put_moment(&again).unwrap();
    assert!(third.moment() == again, "{file} at {at}: read and written again, the same bytes");
    for step in 1..=then {
        first.step_recorded().unwrap();
        second.step_recorded().unwrap();
        assert_eq!(second.checksum(), first.checksum(), "{file}: step {} after the moment at {at}", step);
    }
    bytes.len()
}

/// The steps of a game's recording: its `replay`, or 600.
fn steps(file: &str) -> u64 {
    game(file).replay().map_or(600, |replay| replay.steps)
}

#[test]
fn a_moment_as_bytes_goes_on_in_another_session_bit_for_bit() {
    for file in [
        "fixtures/duel/game.toml",
        "fixtures/duel/four.toml",
        "fixtures/ballast/game.toml",
        "fixtures/physics/game.toml",
        "fixtures/machines/game.toml",
        "fixtures/embers/game.toml",
        "fixtures/pong/game.toml",
    ] {
        let steps = steps(file);
        for at in [steps / 3, steps * 2 / 3] {
            goes_on_from_bytes(file, at, 120.min(steps - at));
        }
    }
}

/// The same for every fixture and stress game, at a third and two thirds of its
/// recording: long in a debug build.
#[test]
#[ignore = "long: cargo test --release -p frost_remote --lib net::tests::moment -- --ignored"]
fn a_moment_as_bytes_goes_on_bit_for_bit_in_every_game() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for folder in ["fixtures", "stress"] {
        let mut games: Vec<_> = std::fs::read_dir(root.join(folder)).unwrap().flatten().collect();
        games.sort_by_key(std::fs::DirEntry::file_name);
        for entry in games.iter().filter(|entry| entry.path().join("game.toml").is_file()) {
            let file = format!("{folder}/{}/game.toml", entry.file_name().to_string_lossy());
            let steps = steps(&file);
            for at in [steps / 3, steps * 2 / 3] {
                let size = goes_on_from_bytes(&file, at, 120.min(steps - at).max(1));
                println!("{file} at {at}: {size} bytes");
            }
        }
    }
}

/// Where each section of a moment begins (its tag), and where its length is.
fn sections(bytes: &[u8]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut at = 16;
    while at < bytes.len() {
        let length = u64::from_le_bytes(bytes[at + 4..at + 12].try_into().unwrap()) as usize;
        found.push((at, length));
        at += 12 + length;
    }
    found
}

/// Bytes from another machine are hostile until shown otherwise: a moment cut short at
/// every section's edge and at 200 places drawn at random, and one with any byte changed
/// of what is before its sections, of HEAD, of a section's tag or length, or at 200 places,
/// is refused each time with a code, and nothing panics.
#[test]
fn bytes_that_are_not_a_whole_moment_of_this_game_are_refused_and_never_panic() {
    // Box2D's image (Duel) and Jolt's state (Embers): the two that C and C++ read.
    for (file, physics) in [("fixtures/duel/game.toml", "BOX2"), ("fixtures/embers/game.toml", "JOLT")] {
        refused_whatever_is_cut_or_changed(file, physics);
    }
}

fn refused_whatever_is_cut_or_changed(file: &str, physics: &str) {
    let mut taken = game(file);
    for _ in 0..200 {
        taken.step_recorded().unwrap();
    }
    let bytes = taken.moment();
    let refused = |bytes: &[u8], what: &str| {
        let mut fresh = game(file);
        fresh.step_recorded().unwrap();
        let before = fresh.moment();
        let code = fresh.put_moment(bytes).err().map(|error| error.code());
        assert!(matches!(code, Some("E0541" | "E0566" | "E0567")), "{file}, {what}: {code:?}");
        assert_eq!(fresh.steps(), 1, "{file}, {what}: a refusal must not change the clock");
        assert!(fresh.moment() == before, "{file}, {what}: a refusal must leave the game untouched");
    };
    let edges = sections(&bytes);
    let tags: Vec<String> =
        edges.iter().map(|(at, _)| String::from_utf8_lossy(&bytes[*at..at + 4]).into_owned()).collect();
    assert_eq!(tags, ["HEAD", "WRLD", "TIME", physics]);
    let mut cuts: Vec<usize> = vec![0, 3, 4, 7, 8, 15];
    for (at, length) in &edges {
        cuts.extend([*at, at + 4, at + 11, at + 12, at + 12 + length - 1]);
    }
    let mut dice = 0x9E37_79B9_7F4A_7C15_u64;
    for _ in 0..200 {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        cuts.push((dice % bytes.len() as u64) as usize);
    }
    for cut in cuts.iter().copied().filter(|cut| *cut < bytes.len()) {
        refused(&bytes[..cut], &format!("cut at {cut} of {}", bytes.len()));
    }
    let (head, head_length) = edges[0];
    let mut flipped: Vec<usize> = (0..head + 12 + head_length).chain(cuts.iter().copied()).collect();
    for (at, _) in &edges[1..] {
        flipped.extend(*at..at + 12);
    }
    for at in flipped {
        let mut changed = bytes.clone();
        changed[at] ^= 0x5a;
        refused(&changed, &format!("byte {at} changed"));
    }
    // A section's bytes changed on the way: the sum says so.
    let (world, _) = edges[1];
    let mut changed = bytes.clone();
    changed[world + 40] ^= 1;
    refused(&changed, "a byte of WRLD changed");
    // And of the physics' section, which C or C++ would read.
    let (simulation, length) = edges[3];
    let mut changed = bytes.clone();
    changed[simulation + 12 + length / 2] ^= 1;
    refused(&changed, "a byte of the physics changed");
    // Another game's moment.
    let mut pong = game("fixtures/pong/game.toml");
    pong.step_recorded().unwrap();
    refused(&pong.moment(), "Pong's moment put into Duel");
}

/// What a moment weighs, and in how many datagrams of 1,200 bytes it goes: what a join
/// on a bad link waits for.
#[test]
#[ignore = "a measurement: cargo test --release -p frost_remote --lib net::tests::moment::what -- --ignored --nocapture"]
fn what_a_moment_weighs() {
    for (file, at) in [
        ("fixtures/duel/four.toml", 300),
        ("fixtures/ballast/game.toml", 700),
        ("fixtures/embers/game.toml", 300),
    ] {
        let mut session = game(file);
        for _ in 0..at {
            session.step_recorded().unwrap();
        }
        let bytes = session.moment();
        let parts: Vec<String> = sections(&bytes)
            .iter()
            .map(|(at, length)| format!("{} {length}", String::from_utf8_lossy(&bytes[*at..at + 4])))
            .collect();
        println!(
            "{file} at step {at}: {} bytes, {} datagrams of 1,200 ({})",
            bytes.len(),
            bytes.len().div_ceil(1200),
            parts.join(", ")
        );
    }
}
