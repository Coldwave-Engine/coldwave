//! A copy that follows the Stage: others' changes come in, and its hand's own are never lost.

use std::fs;
use std::io::Write;

use serde_json::{json, Value};

use super::follow::put;
use super::tests::{work, Chance, Party};
use super::versions::{with, Versions};
use super::world_tests::{Game, SCENE, SCRIPT};

/// Has the Stage take in what the folders hold, and the copy `name` be sent a command.
fn ask(game: &mut Game, name: &str) {
    game.stage();
    game.on(name, "game.info", json!({})).unwrap();
}

#[test]
fn what_others_change_comes_in_and_never_over_what_the_hand_changed() {
    let mut game = Game::new("follow", &["a"]);
    game.call("copy.make", json!({"name": "b", "follow": true})).unwrap();
    game.on("b", "game.step", json!({"steps": 10})).unwrap();
    // Both change the ball's width; a adds a lamp, and changes a function b does not.
    game.save("b", "s.toml", "w = 64", "w = 90");
    game.save("b", "go.luau", "state.steps += 1", "state.steps += 2");
    game.save("a", "s.toml", "w = 64, h = 64", "w = 80, h = 32");
    game.save("a", "s.toml", "[gate]", "[lamp]\nTransform = { x = 5, y = 6 }\n\n[gate]");
    game.save("a", "go.luau", "return 1", "return 3");
    ask(&mut game, "b");
    let scene = SCENE
        .replace("w = 64, h = 64", "w = 90, h = 32")
        .replace("[gate]", "[lamp]\nTransform = { x = 5, y = 6 }\n\n[gate]");
    assert_eq!(game.read("b", "s.toml"), scene);
    let script = SCRIPT.replace("return 1", "return 3").replace("+= 1", "+= 2");
    assert_eq!(game.read("b", "go.luau"), script);
    // Its game went on from where it stood, with the lamp in it.
    let info = game.on("b", "game.info", json!({})).unwrap();
    assert_eq!(info["step"], 50, "{info}");
    game.on("b", "world.get", json!({"entity": "lamp", "component": "Transform"})).unwrap();
    // Its own changes alone are its own, and its one edit of each place is not told again.
    let rows = game.call("copy.list", json!({})).unwrap();
    let row = rows["copies"].as_array().unwrap().iter().find(|row| row["copy"] == "b").unwrap().clone();
    assert_eq!(row["follows"], true);
    let lines: Vec<_> = row["files"].as_array().unwrap().iter().map(|file| file["added"].clone()).collect();
    assert_eq!(lines, [1, 1], "{row}");
    let before = game.stage()["n"].clone();
    ask(&mut game, "b");
    assert_eq!(game.stage()["n"], before);
    // Of a, which follows nothing, nothing changed.
    assert!(!game.read("a", "go.luau").contains("+= 2"));

    // Dropped, a leaves b's folder too, but for what b changed.
    game.call("copy.drop", json!({"copy": "a"})).unwrap();
    ask(&mut game, "b");
    assert_eq!(game.read("b", "s.toml"), SCENE.replace("w = 64", "w = 90"));
    assert_eq!(game.read("b", "go.luau"), SCRIPT.replace("+= 1", "+= 2"));
}

#[test]
fn a_save_that_does_not_load_goes_no_further_than_its_own_copy() {
    let mut game = Game::new("broken", &["a"]);
    game.call("copy.make", json!({"name": "b", "follow": true})).unwrap();
    game.save("a", "go.luau", "return 1", "return (");
    game.save("a", "s.toml", "w = 64", "w = 80");
    ask(&mut game, "b");
    assert_eq!(
        (game.read("b", "go.luau"), game.read("b", "s.toml")),
        (SCRIPT.into(), SCENE.replace("w = 64", "w = 80"))
    );
    game.save("a", "go.luau", "return (", "return 3");
    ask(&mut game, "b");
    assert_eq!(game.read("b", "go.luau"), SCRIPT.replace("return 1", "return 3"));
}

#[test]
fn a_file_saved_whole_from_an_older_text_takes_no_one_s_change_back() {
    let mut game = Game::new("stale", &["a"]);
    game.call("copy.make", json!({"name": "b", "follow": true})).unwrap();
    ask(&mut game, "b");
    let read = game.read("b", "s.toml");
    game.save("a", "s.toml", "[ball]", "[lamp]\nTransform = { x = 5, y = 6 }\n\n[ball]");
    ask(&mut game, "b");
    assert!(game.read("b", "s.toml").contains("[lamp]"));
    // b saves the text it read before the lamp came, with its own change in it.
    fs::write(game.file("b", "s.toml"), read.replace("x = 1000", "x = 900")).unwrap();
    let said = game.stage();
    assert_eq!(said["edits"].as_array().unwrap().last().unwrap()["to"], "x = 900", "{said}");
    ask(&mut game, "b");
    let scene = game.read("a", "s.toml").replace("x = 1000", "x = 900");
    assert_eq!((game.read("b", "s.toml"), game.read("stage", "s.toml")), (scene.clone(), scene));
}

/// The events of `what` a copy was told, handed to whoever asks for it.
fn told(game: &mut Game, copy: &str, what: &str) -> Vec<Value> {
    let events = game.call("copy.events", json!({})).unwrap()["events"].take();
    let of_it = |event: &&Value| event["copy"] == copy && event["what"] == what;
    events.as_array().unwrap().iter().filter(of_it).cloned().collect()
}

#[test]
fn a_text_read_forty_changes_ago_changes_its_one_line_and_nothing_else() {
    let mut game = Game::new("forty", &["a", "c"]);
    game.call("copy.make", json!({"name": "b", "follow": true})).unwrap();
    ask(&mut game, "b");
    let old = [game.read("b", "s.toml"), game.read("b", "go.luau")];
    // Things made and changed, values, and lines of the very function b works in.
    for n in 0..40 {
        match n % 4 {
            0 => game.save(
                "a",
                "s.toml",
                "[gate]",
                &format!("[lamp{n}]\nTransform = {{ x = {n}, y = 6 }}\n\n[gate]"),
            ),
            1 => game.save("a", "s.toml", &format!("x = {}, y = 6", n - 1), &format!("x = {}, y = 7", n - 1)),
            2 => {
                let was = if n == 2 { 64 } else { 100 + n - 4 };
                game.save("c", "s.toml", &format!("h = {was}"), &format!("h = {}", 100 + n));
            }
            _ => game.save(
                "c",
                "go.luau",
                "    local ball = ",
                &format!("    state.n{n} = {n}\n    local ball = "),
            ),
        }
        ask(&mut game, "b");
    }
    let now = [game.read("b", "s.toml"), game.read("b", "go.luau")];
    assert_eq!((now[0].matches("[lamp").count(), now[1].matches("state.n").count()), (10, 10));
    fs::write(game.file("b", "s.toml"), old[0].replace("w = 64", "w = 90")).unwrap();
    fs::write(game.file("b", "go.luau"), old[1].replace("+= 1", "+= 2")).unwrap();
    let before = game.stage()["edits"].as_array().unwrap().len();
    assert_eq!(before, 42, "one edit for each of the two saves");
    ask(&mut game, "b");
    let scene = now[0].replace("w = 64", "w = 90");
    let script = now[1].replace("+= 1", "+= 2");
    for copy in ["b", "stage"] {
        assert_eq!((game.read(copy, "s.toml"), game.read(copy, "go.luau")), (scene.clone(), script.clone()));
    }
    // And b is told of each it would have taken back, once a place, whose it was and how to go on.
    let kept = told(&mut game, "b", "kept");
    assert_eq!(kept.len(), 12, "ten lamps, the height and the function: {kept:?}");
    let height = kept.iter().find(|event| event["place"]["field"] == "h").unwrap();
    assert_eq!(
        (&height["yours"], &height["theirs"], &height["by"]),
        (&json!("h = 64"), &json!("h = 138"), &json!(["c"]))
    );
    let line = height["line"].as_str().unwrap();
    assert!(
        line.contains("ball.Rect.h of s.toml") && line.contains("save it again now that this is read"),
        "{line}"
    );
}

#[test]
fn an_editor_that_saves_an_old_text_ten_times_undoes_nothing() {
    let mut game = Game::new("ten", &["a"]);
    game.call("copy.make", json!({"name": "b", "follow": true})).unwrap();
    ask(&mut game, "b");
    let old = game.read("b", "s.toml").replace("x = 1000", "x = 900");
    game.save("a", "s.toml", "w = 64", "w = 72");
    game.save("a", "s.toml", "[gate]", "[lamp]\nTransform = { x = 5, y = 6 }\n\n[gate]");
    ask(&mut game, "b");
    let scene = game.read("a", "s.toml").replace("x = 1000", "x = 900");
    for _ in 0..10 {
        fs::write(game.file("b", "s.toml"), &old).unwrap();
        ask(&mut game, "b");
        ask(&mut game, "b");
        assert_eq!((game.read("b", "s.toml"), game.read("stage", "s.toml")), (scene.clone(), scene.clone()));
    }
    // One event for each place, however often it was saved.
    assert_eq!(told(&mut game, "b", "kept").len(), 2);
}

#[test]
fn a_hand_that_was_told_and_saves_again_has_its_way_and_the_other_is_told() {
    let mut game = Game::new("again", &[]);
    for name in ["a", "b"] {
        game.call("copy.make", json!({"name": name, "follow": true})).unwrap();
    }
    game.save("a", "s.toml", "w = 64", "w = 72");
    ask(&mut game, "a");
    ask(&mut game, "b");
    let new = game.read("b", "s.toml");
    let old = new.replace("w = 72", "w = 64");
    assert_ne!(new, old);
    // Told, but the text is not back yet as it saves again: that is no answer to what it read.
    fs::write(game.file("b", "s.toml"), &old).unwrap();
    assert_eq!(told(&mut game, "b", "kept").len(), 1);
    ask(&mut game, "b");
    assert_eq!(game.read("b", "s.toml"), new);
    fs::write(game.file("b", "s.toml"), &old).unwrap();
    game.stage();
    ask(&mut game, "b");
    ask(&mut game, "a");
    for copy in ["a", "b", "stage"] {
        assert_eq!(game.read(copy, "s.toml"), old, "{copy}");
    }
    let over = told(&mut game, "a", "over");
    assert_eq!(over.len(), 1, "{over:?}");
    assert_eq!(
        (&over[0]["yours"], &over[0]["theirs"], &over[0]["by"]),
        (&json!("w = 72"), &json!("w = 64"), &json!(["b"]))
    );
    // What a made of it is a's to land still.
    let rows = game.call("copy.list", json!({})).unwrap();
    for row in rows["copies"].as_array().unwrap().iter().filter(|row| row["copy"] != "stage") {
        assert_eq!(row["files"][0]["path"], "s.toml", "{row}");
    }
}

#[test]
fn what_a_hand_made_is_everyone_s_to_change_and_each_lands_its_own() {
    let tent = "\n[tent]\nTransform = { x = 5, y = 6 }\nRect = { w = 9, h = 9, color = 0xffffff }\n";
    let wind = "\nlocal function wind()\n    local a = 1\n    local b = 2\n    return a + b\nend\n";
    let mut game = Game::new("tent", &[]);
    for name in ["tents", "light"] {
        game.call("copy.make", json!({"name": name, "follow": true})).unwrap();
    }
    game.save("tents", "s.toml", "y = 0 }\n", &format!("y = 0 }}\n{tent}"));
    game.save("tents", "go.luau", "\nfunction step", &format!("{wind}\nfunction step"));
    ask(&mut game, "tents");
    ask(&mut game, "light");
    assert!(game.read("light", "s.toml").contains(tent) && game.read("light", "go.luau").contains(wind));
    // Light tints it and changes a line; meanwhile tents moves it and changes another line.
    game.save("light", "s.toml", "0xffffff", "0xffcc88");
    game.save("light", "go.luau", "a = 1", "a = 10");
    ask(&mut game, "light");
    game.save("tents", "s.toml", "x = 5, y = 6", "x = 50, y = 6");
    game.save("tents", "go.luau", "b = 2", "b = 20");
    ask(&mut game, "tents");
    for name in ["tents", "light", "tents"] {
        ask(&mut game, name);
    }
    let both = SCENE.to_owned() + &tent.replace("0xffffff", "0xffcc88").replace("x = 5,", "x = 50,");
    for copy in ["stage", "tents", "light"] {
        assert_eq!(game.read(copy, "s.toml"), both, "{copy}");
        let script = game.read(copy, "go.luau");
        assert!(script.contains("a = 10") && script.contains("b = 20"), "{copy}: {script}");
    }
    let over = told(&mut game, "tents", "over");
    assert_eq!(
        (&over[0]["place"]["field"], &over[0]["by"]),
        (&json!("color"), &json!(["light"])),
        "{over:?}"
    );
    // The tint has nothing to land on before the tent has landed; the tent lands white.
    let refused =
        game.call("copy.land", json!({"copy": "light", "says": ["entities"]})).unwrap_err().to_string();
    assert!(refused.contains("E0477") && refused.contains("land that one first"), "{refused}");
    game.land("tents");
    let landed = game.read("", "s.toml");
    assert_eq!(landed, SCENE.to_owned() + &tent.replace("x = 5,", "x = 50,"));
    assert!(game.read("", "go.luau").contains("a = 1\n") && game.read("", "go.luau").contains("b = 20"));
    ask(&mut game, "light");
    ask(&mut game, "tents");
    assert_eq!((game.read("light", "s.toml"), game.read("tents", "s.toml")), (both.clone(), both.clone()));
    game.land("light");
    assert_eq!(game.read("", "s.toml"), both);
    assert!(game.read("", "go.luau").contains("a = 10"));
}

#[test]
fn of_two_words_on_one_place_the_later_shows_in_both_folders_whoever_s_it_is() {
    for later in ["a", "b"] {
        let earlier = if later == "a" { "b" } else { "a" };
        let mut game = Game::new(&format!("later_{later}"), &[]);
        for name in ["a", "b"] {
            game.call("copy.make", json!({"name": name, "follow": true})).unwrap();
        }
        // Neither had seen the other's.
        game.save(earlier, "s.toml", "w = 64", "w = 1");
        game.stage();
        game.save(later, "s.toml", "w = 64", "w = 2");
        for name in ["a", "b", "a", "b"] {
            ask(&mut game, name);
        }
        for copy in ["a", "b", "stage"] {
            assert_eq!(game.read(copy, "s.toml"), SCENE.replace("w = 64", "w = 2"), "{later}, in {copy}");
        }
        assert_eq!(told(&mut game, earlier, "over").len(), 1);
        assert_eq!(told(&mut game, later, "over").len(), 0);
        // The earlier has the last word after all: no old text, so it needs no second save.
        game.save(earlier, "s.toml", "w = 2", "w = 3");
        ask(&mut game, earlier);
        ask(&mut game, later);
        assert_eq!(game.read(later, "s.toml"), SCENE.replace("w = 64", "w = 3"));
    }
}

#[test]
fn a_game_served_again_knows_the_last_word_and_every_version_given() {
    let mut game = Game::new("served", &[]);
    for name in ["a", "b"] {
        game.call("copy.make", json!({"name": name, "follow": true})).unwrap();
    }
    let old = game.read("a", "s.toml");
    game.save("b", "s.toml", "w = 64", "w = 1");
    game.stage();
    game.save("a", "s.toml", "w = 64", "w = 2");
    game.save("b", "s.toml", "y = 270", "y = 20");
    for name in ["a", "b", "a", "b"] {
        ask(&mut game, name);
    }
    let scene = SCENE.replace("w = 64", "w = 2").replace("y = 270", "y = 20");
    assert_eq!(game.read("b", "s.toml"), scene);
    // While no session runs, a saves the text it read at the start, with a change.
    game.again(|game| fs::write(game.file("a", "s.toml"), old.replace("x = 1000", "x = 900")).unwrap());
    for name in ["a", "b", "a", "b"] {
        ask(&mut game, name);
    }
    for copy in ["a", "b", "stage"] {
        // b's height is kept; a's own width, which it took back, is the hand's to take back.
        let scene = game.read(copy, "s.toml");
        assert!(scene.contains("x = 900") && scene.contains("y = 20"), "{copy}: {scene}");
    }
    assert_eq!(told(&mut game, "a", "kept")[0]["place"]["field"], "y");
}

#[test]
fn a_file_being_written_or_saved_half_takes_nothing_from_anyone() {
    let mut game = Game::new("half", &[]);
    for name in ["a", "b"] {
        game.call("copy.make", json!({"name": name, "follow": true})).unwrap();
    }
    game.save("a", "s.toml", "w = 64", "w = 72");
    ask(&mut game, "a");
    ask(&mut game, "b");
    let scene = game.read("b", "s.toml");
    let edits = game.stage()["n"].clone();
    // Emptied, as a program does that saves in place, and not yet written.
    fs::write(game.file("b", "s.toml"), "").unwrap();
    ask(&mut game, "a");
    let said = game.stage();
    assert_eq!((&said["n"], game.read("a", "s.toml")), (&edits, scene.clone()), "{said}");
    fs::write(game.file("b", "s.toml"), scene.replace("h = 64", "h = 65")).unwrap();
    ask(&mut game, "a");
    ask(&mut game, "a");
    assert_eq!(game.read("a", "s.toml"), scene.replace("h = 64", "h = 65"));
    // Broken off in the middle: it waits, said in words, and is left as it is.
    let half = scene[..scene.len() / 2].to_owned();
    fs::write(game.file("b", "s.toml"), &half).unwrap();
    let said = game.stage();
    let why = said["waits"][0]["why"].as_str().unwrap();
    assert!(why.starts_with("s.toml as saved cannot be read"), "{said}");
    game.save("a", "s.toml", "y = 270", "y = 7");
    ask(&mut game, "a");
    assert_eq!(game.read("b", "s.toml"), half);
    let refused = game.call("copy.land", json!({"copy": "b"})).unwrap_err().to_string();
    assert!(refused.contains("cannot be read"), "{refused}");
    fs::write(game.file("b", "s.toml"), scene.replace("h = 64", "h = 66")).unwrap();
    for name in ["b", "a", "b"] {
        ask(&mut game, name);
    }
    let all = scene.replace("h = 64", "h = 66").replace("y = 270", "y = 7");
    assert_eq!((game.read("b", "s.toml"), game.read("a", "s.toml")), (all.clone(), all));
}

#[test]
fn a_save_into_the_file_that_was_just_given_over_is_not_lost() {
    let mut game = Game::new("open", &["a"]);
    game.call("copy.make", json!({"name": "b", "follow": true})).unwrap();
    ask(&mut game, "b");
    // An editor has the file open while another's change comes in, and writes to what it opened.
    let mut open = fs::OpenOptions::new().write(true).open(game.file("b", "s.toml")).unwrap();
    let read = game.read("b", "s.toml");
    game.save("a", "s.toml", "w = 64", "w = 72");
    ask(&mut game, "b");
    open.write_all(read.replace("x = 1000", "x = 9000").as_bytes()).unwrap();
    drop(open);
    for _ in 0..2 {
        ask(&mut game, "b");
    }
    let scene = SCENE.replace("w = 64", "w = 72").replace("x = 1000", "x = 9000");
    assert_eq!((game.read("b", "s.toml"), game.read("stage", "s.toml")), (scene.clone(), scene));
}

/// Ten hands change the game at random, each step a version given; then a save made of any version
/// at all, with one thing of its own: it says that one thing, and nothing of another's goes.
#[test]
fn a_save_of_any_version_ever_given_says_its_own_change_alone() {
    let hands: Vec<String> = ('a'..='j').map(String::from).collect();
    let mut chance = Chance(41);
    let (mut saves, mut held) = (0, 0);
    for _ in 0..60 {
        let mut others = Party::new();
        let paths = ["room.toml", "main.luau", "notes.txt"];
        let text = |others: &Party, path: &str| {
            others.shown(path).bytes.and_then(|bytes| String::from_utf8(bytes).ok())
        };
        let mut files = paths.map(|path| (path, Versions::default(), Vec::new()));
        for turn in 0..40 {
            for (path, file, texts) in &mut files {
                let now = text(&others, path);
                match turn {
                    0 => file.text.clone_from(&now),
                    _ => file.turn(path, now.clone(), false, turn),
                }
                texts.push(now);
            }
            let hand = chance.of(&hands).clone();
            work(&mut others, &hand, &mut chance);
        }
        for (path, file, texts) in &files {
            let (Some(now), Some(old)) = (&texts[39], &texts[chance.below(40)]) else { continue };
            // A function whose end another took away does not load, so it is given to no one.
            let whole = |text: &str| {
                text.matches("function ").count() == text.lines().filter(|line| *line == "end").count()
            };
            if *path == "main.luau" && !(whole(now) && whole(old)) {
                continue;
            }
            let mine = match *path {
                "room.toml" => "\n[mine]\nRect = { w = 1 }\n",
                "main.luau" => "\nlocal function mine()\nend\n",
                _ => "mine\n",
            };
            let save = format!("{}\n{mine}", old.trim_end_matches('\n'));
            let meant = file.meant(path, Some(save.as_bytes()), 40);
            let both = with(path, Some(now.as_bytes()), &meant.word).0.unwrap();
            let both = String::from_utf8(both).unwrap();
            let lines = |text: &str| {
                let mut lines: Vec<String> =
                    text.lines().filter(|line| !line.is_empty()).map(str::to_owned).collect();
                lines.sort();
                lines
            };
            assert_eq!(
                lines(&both),
                lines(&format!("{now}\n{mine}")),
                "{path}\n{old}\n---\n{now}\n---\n{both}"
            );
            saves += 1;
            held += meant.held.len();
        }
    }
    println!("{saves} saves of versions up to 39 changes old, {held} changes of others kept");
    assert!(saves > 100 && held > 200, "{saves} {held}");
}

/// A hand's folder among nine others who change the same game at random: after every give, each
/// piece the hand changed is as it left it, and where it changed nothing of a file, the file is
/// the others'.
#[test]
fn whatever_others_do_the_hand_s_own_work_is_as_it_left_it() {
    let hands: Vec<String> = ('a'..='j').map(String::from).collect();
    let mut chance = Chance(2212);
    let (mut gave, mut kept, mut held) = (0, 0, 0);
    for _ in 0..60 {
        let (mut mine, mut others) = (Party::new(), Party::new());
        for _ in 0..(1 + chance.below(6)) {
            work(&mut mine, "a", &mut chance);
        }
        for _ in 0..(1 + chance.below(40)) {
            let hand = chance.of(&hands[1..]).clone();
            work(&mut others, &hand, &mut chance);
        }
        for path in
            ["room.toml", "main.luau", "game.toml", "Hero.cs", "notes.txt", "enemy.luau", "art/ball.png"]
        {
            let base = mine.game.get(path).cloned();
            let folder = mine.folders.get("a").map_or(base.clone(), |files| files.get(path).cloned());
            let theirs = others.shown(path).bytes;
            let Some((now, both)) = put(path, base.as_deref(), folder.as_deref(), theirs.as_deref()) else {
                held += 1;
                continue;
            };
            if folder == base {
                assert!(now == theirs && both == theirs, "{path}");
                continue;
            }
            gave += usize::from(now != base);
            // What is not as in the new base is what the hand had changed, and all of it.
            let text =
                |bytes: &Option<Vec<u8>>| bytes.clone().and_then(|bytes| String::from_utf8(bytes).ok());
            let own = |base: &Option<Vec<u8>>, now: &Option<Vec<u8>>| {
                let found = super::pieces::changes(path, text(base).as_deref(), now.as_deref());
                // Of a text of several lines, those it put in: others' stand beside them.
                let put_in = |to: &super::edits::To| match to {
                    super::edits::To::Text { base: Some(base), text, .. } => {
                        let had: Vec<&str> = base.lines().collect();
                        Some(text.lines().filter(|line| !had.contains(line)).collect::<String>())
                    }
                    to => to.text().map(str::to_owned),
                };
                let mut found: Vec<_> = found.iter().map(|(at, to)| (at.clone(), put_in(to))).collect();
                found.sort();
                found
            };
            if folder != theirs {
                kept += 1;
                assert_eq!(own(&now, &both), own(&base, &folder), "{path}");
            }
        }
    }
    println!("{gave} files given beside the hand's own changes, {kept} looked at, {held} left as they were");
    assert!(gave > 40, "{gave} {kept} {held}");
}
