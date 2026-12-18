//! The party: many agents building one game at once, each in a copy of its own, landing
//! one after another on one scene file. A landing merges a scene by thing, part and field
//! (`copies/fields.rs`), so changes to other things, or to other fields of one thing,
//! land with no hand; and a change says the one thing it changes (`mark_3.Rect.color`),
//! so a landing since its base that changed another thing's field is no reason to hold it.
//! The same field changed twice is refused, naming the thing, the part, the field and
//! both values.

mod party_kit;

use std::fs;
use std::path::{Path, PathBuf};

use party_kit::*;
use serde_json::{json, Value};

#[test]
fn fifty_hands_on_one_scene_all_land_with_no_hand_and_the_game_passes_frost_test() {
    let Some(game) = made("fifty") else { return };
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start(&game);
    // Every copy made before any lands: each is 0 to 49 landings behind when it lands.
    let folders: Vec<PathBuf> = (0..MARKS).map(|i| served.copy(&format!("h{i}"))).collect();
    let mut wanted = Vec::new();
    let mut says = Vec::new();
    for (i, folder) in folders.iter().enumerate() {
        // Four change a field each of one thing, on two lines that touch; the others a field
        // of a thing of their own.
        let (now, said) = match i {
            0 => (mark(0, -2100, 0, 4, "0x203040"), "mark_0.Transform.x"),
            1 => (mark(0, -2000, 3, 4, "0x203040"), "mark_0.Transform.y"),
            2 => (mark(0, -2000, 0, 6, "0x203040"), "mark_0.Rect.w"),
            3 => (mark(0, -2000, 0, 4, "0x112233"), "mark_0.Rect.color"),
            _ => (mark(i, -2000, i * 8, 4, &format!("0x{:06x}", 0x40_0000 + i)), ""),
        };
        let said = match said {
            "" => format!("mark_{i}.Rect.color"),
            said => said.to_owned(),
        };
        edit(folder, &first(if i < 4 { 0 } else { i }), &now);
        wanted.push(now);
        says.push(said);
    }
    for (i, said) in says.iter().enumerate() {
        let landed = served.call("copy.land", json!({"copy": format!("h{i}"), "says": [said]}));
        assert_eq!((&landed["landed"], &landed["landing"]), (&json!(true), &json!(i + 1)), "h{i}: {landed}");
    }
    let scene = fs::read_to_string(home.join("s.toml")).unwrap();
    // mark_0 has the four fields its four hands changed, each.
    assert!(scene.contains(&mark(0, -2100, 3, 6, "0x112233")), "{scene}");
    for now in &wanted[4..] {
        assert!(scene.contains(now.as_str()), "{now}");
    }
    let listed = served.call("copy.list", json!({}));
    assert_eq!(listed["landing"], MARKS, "{listed}");
    drop(served);
    let tested = frost(&["test", game.to_str().unwrap()]);
    assert!(tested.status.success(), "{}", String::from_utf8_lossy(&tested.stdout));
}

#[test]
fn the_same_field_changed_twice_is_refused_naming_thing_part_field_and_both_values() {
    let Some(game) = made("same_field") else { return };
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start(&game);
    let (red, green) = (served.copy("red"), served.copy("green"));
    edit(&red, &first(7), &mark(7, -2000, 56, 4, "0xff0000"));
    edit(&green, &first(7), &mark(7, -2000, 56, 4, "0x00ff00"));
    let landed = served.call("copy.land", json!({"copy": "red", "says": ["mark_7.Rect.color"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    let before = fs::read(home.join("s.toml")).unwrap();
    for (command, params) in [
        ("copy.land", json!({"copy": "green", "says": ["mark_7.Rect.color"]})),
        ("copy.rebase", json!({"copy": "green"})),
    ] {
        let refused = served.ask(command, params);
        assert_eq!(refused["error"]["data"]["code"], "E0477", "{refused}");
        let message = refused["error"]["message"].as_str().unwrap();
        for said in
            ["s.toml", "mark_7.Rect.color", "0x00ff00", "0xff0000", "0x203040", "landing 1", "\"red\""]
        {
            assert!(message.contains(said), "{said}: {message}");
        }
        // What to do, in the field's words: no lines.
        assert!(!message.contains("those lines"), "{message}");
        for said in [
            "To go on, put mark_7.Rect.color in this copy back to the game's 0xff0000 and copy.rebase",
            "to have 0x00ff00 after all, change it again on top and land, saying mark_7.Rect.color",
        ] {
            assert!(message.contains(said), "{said}: {message}");
        }
        let clash = &refused["error"]["data"]["clashes"][0];
        assert_eq!(
            (&clash["path"], &clash["thing"], &clash["part"], &clash["field"]),
            (&json!("s.toml"), &json!("mark_7"), &json!("Rect"), &json!("color")),
            "{refused}"
        );
        assert_eq!(
            (&clash["base"], &clash["ours"], &clash["theirs"]),
            (&json!("0x203040"), &json!("0x00ff00"), &json!("0xff0000")),
            "{refused}"
        );
        assert_eq!(fs::read(home.join("s.toml")).unwrap(), before, "{command} wrote nothing");
    }
}

#[test]
fn a_rebase_takes_another_field_of_the_same_thing_in_and_the_copy_keeps_its_own() {
    let Some(game) = made("rebase_fields") else { return };
    let mut served = Served::start(&game);
    let (wide, low) = (served.copy("wide"), served.copy("low"));
    edit(&wide, &first(9), &mark(9, -2000, 72, 9, "0x203040"));
    edit(&low, &first(9), &mark(9, -2000, 1, 4, "0x203040"));
    served.call("copy.land", json!({"copy": "wide", "says": ["mark_9.Rect.w"]}));
    let rebased = served.call("copy.rebase", json!({"copy": "low"}));
    assert_eq!(rebased["base"]["landing"], 1, "{rebased}");
    let scene = fs::read_to_string(low.join("s.toml")).unwrap();
    assert!(scene.contains(&mark(9, -2000, 1, 9, "0x203040")), "{scene}");
    let landed = served.call("copy.land", json!({"copy": "low", "says": ["mark_9.Transform.y"]}));
    assert_eq!(landed["landed"], true, "{landed}");
}

#[test]
fn a_change_that_says_one_thing_is_held_when_another_thing_differs() {
    let Some(game) = made("one_thing") else { return };
    let mut served = Served::start(&game);
    let folder = served.copy("two");
    edit(&folder, &first(3), &mark(3, -2000, 24, 4, "0x010101"));
    edit(&folder, &first(4), &mark(4, -2000, 32, 4, "0x010101"));
    let held = served.call("copy.land", json!({"copy": "two", "says": ["mark_3.Rect.color"]}));
    assert_eq!(held["landed"], false, "{held}");
    let line = held["line"].as_str().unwrap();
    assert!(line.contains("mark_4.Rect.color"), "{line}");
    let landed =
        served.call("copy.land", json!({"copy": "two", "says": ["mark_3.Rect.color", "mark_4.Rect"]}));
    assert_eq!(landed["landed"], true, "{landed}");
}

#[test]
fn twenty_five_hands_each_add_a_thing_at_the_scene_s_end_and_all_land_first_try() {
    let Some(game) = made("adds") else { return };
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start(&game);
    let folders: Vec<PathBuf> = (0..25).map(|i| served.copy(&format!("a{i}"))).collect();
    let added =
        |i: usize| format!("[added_{i}]\nTransform = {{ x = -3000, y = {i} }}\nRect = {{ w = 2, h = 2 }}\n");
    for (i, folder) in folders.iter().enumerate() {
        let path = folder.join("s.toml");
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, format!("{text}\n{}", added(i))).unwrap();
    }
    // Each says the one thing it adds: every speck after it is in another slot, and its
    // number in `state` another, which is no part the change changed.
    for i in 0..25 {
        let landed =
            served.call("copy.land", json!({"copy": format!("a{i}"), "says": [format!("added_{i}")]}));
        assert_eq!((&landed["landed"], &landed["landing"]), (&json!(true), &json!(i + 1)), "a{i}: {landed}");
    }
    let scene = fs::read_to_string(home.join("s.toml")).unwrap();
    let at: Vec<usize> =
        (0..25).map(|i| scene.find(&added(i)).unwrap_or_else(|| panic!("added_{i}: {scene}"))).collect();
    assert!(at.windows(2).all(|two| two[0] < two[1]), "in the order they landed: {scene}");
    drop(served);
    let tested = frost(&["test", game.to_str().unwrap()]);
    assert!(tested.status.success(), "{}", String::from_utf8_lossy(&tested.stdout));
}

#[test]
fn an_add_that_says_itself_is_held_when_it_moves_another_thing() {
    let Some(game) = made("add_moves") else { return };
    let mut served = Served::start(&game);
    let folder = served.copy("pusher");
    let path = folder.join("s.toml");
    let text = fs::read_to_string(&path).unwrap();
    // Added, and the ball moved by it: the ball is no part of the thing added.
    let text = text.replacen("x = 0, y = 270", "x = 5, y = 270", 1);
    fs::write(&path, format!("{text}\n[added]\nRect = {{ w = 2, h = 2 }}\n")).unwrap();
    let held = served.call("copy.land", json!({"copy": "pusher", "says": ["added"]}));
    assert_eq!(held["landed"], false, "{held}");
    assert!(held["line"].as_str().unwrap().contains("ball.Transform.x"), "{held}");
}

#[test]
fn a_counter_that_differs_is_held_even_where_it_is_a_thing_s_number() {
    // Things are loaded in the order of their names: the ball in slot 0, mark_0 in 1,
    // mark_1 in 2, mark_10 in 3 ... A thing named aaa comes first and moves each one on.
    let Some(game) = keeping("counter", "    state.count = 7\n") else { return };
    let mut served = Served::start(&game);
    let folder = served.copy("more");
    let path = folder.join("s.toml");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("[aaa]\nRect = {{ w = 2, h = 2 }}\n\n{text}")).unwrap();
    // 8 in the changed game is the number of the thing 7 is in the game: still not 7.
    let script = folder.join("go.luau");
    let text = fs::read_to_string(&script).unwrap();
    fs::write(&script, text.replace("state.count = 7", "state.count = 8")).unwrap();
    let held = served.call("copy.land", json!({"copy": "more", "says": ["aaa"]}));
    assert_eq!(held["landed"], false, "{held}");
    assert!(held["line"].as_str().unwrap().contains("count"), "{held}");
}

#[test]
fn an_add_in_a_game_that_keeps_a_thing_s_number_is_held_naming_where_it_is_kept() {
    let Some(game) = keeping("kept_number", "    state.ball = ball\n") else { return };
    let mut served = Served::start(&game);
    let folder = served.copy("first");
    let path = folder.join("s.toml");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("[aaa]\nRect = {{ w = 2, h = 2 }}\n\n{text}")).unwrap();
    let held = served.call("copy.land", json!({"copy": "first", "says": ["aaa"]}));
    assert_eq!(held["landed"], false, "{held}");
    let line = held["line"].as_str().unwrap();
    // The path kept, first, and the way out, in one sentence.
    assert!(line.starts_with("Not landed: at step 1 `state.ball` of go.luau is"), "{line}");
    assert!(
        line.contains("keep such data on the things themselves (a part of each, found with each) rather than their numbers in state"),
        "{line}"
    );
}

/// A game in C# that keeps the ball as a `Thing` in its `[State]`, and a count: the
/// thing's number moves when a thing is added before it, and C# says it is a thing.
#[cfg(feature = "dotnet")]
fn in_csharp(test: &str, count: u32) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("party_{test}"));
    let _ = fs::remove_dir_all(&root);
    let folder = root.join("game");
    fs::create_dir_all(&folder).unwrap();
    let mut scene = "[ball]\nTransform = { x = 0, y = 270 }\nRect = { w = 64, h = 64 }\n".to_owned();
    for i in 0..10 {
        scene.push('\n');
        scene.push_str(&first(i));
    }
    let script = format!(
        "using Coldwave;\n\n[State]\npublic struct Game\n{{\n    public Thing Ball;\n    public int Count;\n}}\n\npublic static class Go\n{{\n    public static void OnScene(string scene, ref Game game)\n    {{\n        game.Ball = World.Find(\"ball\");\n        game.Count = {count};\n    }}\n\n    public static void Step(float dt, ref Game game)\n    {{\n    }}\n}}\n"
    );
    let project = "scene = \"s.toml\"\nscripts = [\"go.cs\"]\nreplay = { steps = 120, checksum = \"0000000000000000\" }\n";
    for (name, text) in [("game.toml", project), ("s.toml", scene.as_str()), ("go.cs", script.as_str())] {
        fs::write(folder.join(name), text).unwrap();
    }
    let game = folder.join("game.toml");
    frost(&["test", "--write", game.to_str().unwrap()]);
    let tested = frost(&["test", game.to_str().unwrap()]);
    assert!(tested.status.success(), "{}", String::from_utf8_lossy(&tested.stdout));
    game
}

/// Adds `[aaa]` before every other thing in the copy's scene: each moves one slot on.
#[cfg(feature = "dotnet")]
fn add_first(folder: &Path) {
    let path = folder.join("s.toml");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("[aaa]\nRect = {{ w = 2, h = 2 }}\n\n{text}")).unwrap();
}

#[cfg(feature = "dotnet")]
#[test]
fn a_csharp_game_keeping_a_thing_lands_an_add_first_try() {
    let game = in_csharp("csharp_thing", 7);
    let mut served = Served::start(&game);
    let folder = served.copy("adds");
    add_first(&folder);
    let landed = served.call("copy.land", json!({"copy": "adds", "says": ["aaa"]}));
    assert_eq!(landed["landed"], true, "{landed}");
}

#[cfg(feature = "dotnet")]
#[test]
fn a_csharp_count_that_differs_is_held_even_where_it_is_a_thing_s_number() {
    // The ball is slot 0, mark_0 slot 1, ... with aaa first, slot 8 is what slot 7 was.
    let game = in_csharp("csharp_count", 7);
    let mut served = Served::start(&game);
    let folder = served.copy("more");
    add_first(&folder);
    let script = folder.join("go.cs");
    let text = fs::read_to_string(&script).unwrap();
    fs::write(&script, text.replace("game.Count = 7;", "game.Count = 8;")).unwrap();
    let held = served.call("copy.land", json!({"copy": "more", "says": ["aaa"]}));
    assert_eq!(held["landed"], false, "{held}");
    assert!(held["line"].as_str().unwrap().contains("Count"), "{held}");
}

#[test]
fn a_luau_game_that_declares_a_kept_thing_lands_an_add_first_try_and_a_counter_still_holds() {
    let Some(game) = keeping("declared", "    state.ball = ball\n    state.count = 7\n") else { return };
    let script = game.with_file_name("go.luau");
    let text = fs::read_to_string(&script).unwrap();
    fs::write(&script, format!("keeps_things {{ \"ball\" }}\n\n{text}")).unwrap();
    let path = game.to_str().unwrap();
    let tested = frost(&["test", path]);
    assert!(tested.status.success(), "the line keeps nothing: {}", String::from_utf8_lossy(&tested.stdout));
    let mut served = Served::start(&game);
    let (adds, more) = (served.copy("adds"), served.copy("more"));
    for folder in [&adds, &more] {
        let scene = folder.join("s.toml");
        let text = fs::read_to_string(&scene).unwrap();
        fs::write(&scene, format!("[aaa]\nRect = {{ w = 2, h = 2 }}\n\n{text}")).unwrap();
    }
    let script = more.join("go.luau");
    let text = fs::read_to_string(&script).unwrap();
    fs::write(&script, text.replace("state.count = 7", "state.count = 8")).unwrap();
    let held = served.call("copy.land", json!({"copy": "more", "says": ["aaa"]}));
    assert_eq!(held["landed"], false, "{held}");
    assert!(held["line"].as_str().unwrap().contains("state.count"), "{held}");
    let landed = served.call("copy.land", json!({"copy": "adds", "says": ["aaa"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    let kinds = served.call("script.state", json!({}))["kinds"].clone();
    assert_eq!(kinds, json!({"go.luau": {"ball": "thing"}}), "script.state says it as C#'s are said");
}

#[test]
fn an_add_held_by_an_undeclared_thing_names_the_line_to_add() {
    let Some(game) = keeping("undeclared", "    state.ball = ball\n") else { return };
    let mut served = Served::start(&game);
    let folder = served.copy("first");
    let path = folder.join("s.toml");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("[aaa]\nRect = {{ w = 2, h = 2 }}\n\n{text}")).unwrap();
    let held = served.call("copy.land", json!({"copy": "first", "says": ["aaa"]}));
    let line = held["line"].as_str().unwrap();
    assert!(line.contains("keeps_things { \"ball\" } at the top of go.luau"), "{line}");
}

#[test]
fn frost_check_says_the_line_to_add_for_a_kept_thing_and_warns_of_a_declared_path_that_holds_none() {
    // The ball's number kept, not declared: the line to add, as advice.
    let Some(game) = keeping("check_undeclared", "    state.ball = ball\n") else { return };
    let checked = frost(&["check", game.to_str().unwrap()]);
    let printed = String::from_utf8_lossy(&checked.stdout);
    assert!(printed.contains("W0312") && printed.contains("keeps_things { \"ball\" }"), "{printed}");
    // Declared, and holding a number that is no thing's: said too.
    let Some(game) = keeping("check_declared", "    state.count = -5\n") else { return };
    let script = game.with_file_name("go.luau");
    let text = fs::read_to_string(&script).unwrap();
    fs::write(&script, format!("keeps_things {{ \"count\" }}\n\n{text}")).unwrap();
    let checked = frost(&["check", game.to_str().unwrap()]);
    let printed = String::from_utf8_lossy(&checked.stdout);
    assert!(printed.contains("W0313") && printed.contains("count"), "{printed}");
    // A count that is no thing's number, kept and not declared: nothing said.
    let Some(game) = keeping("check_count", "") else { return };
    let checked = frost(&["check", game.to_str().unwrap()]);
    let printed = String::from_utf8_lossy(&checked.stdout);
    assert!(!printed.contains("W0312"), "{printed}");
}

#[test]
fn fifty_queued_landings_land_in_one_batch_tested_once_in_the_order_asked() {
    let Some(game) = made("queue") else { return };
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start(&game);
    let folders: Vec<PathBuf> = (0..MARKS).map(|i| served.copy(&format!("q{i}"))).collect();
    for (i, folder) in folders.iter().enumerate() {
        edit(folder, &first(i), &mark(i, -2000, i * 8, 4, &format!("0x{:06x}", 0x40_0000 + i)));
    }
    // Asked in an order of their own: the queue keeps it.
    let order: Vec<usize> = (0..MARKS).map(|i| (i * 7) % MARKS).collect();
    for (place, i) in order.iter().enumerate() {
        let queued = served
            .call("copy.queue", json!({"copy": format!("q{i}"), "says": [format!("mark_{i}.Rect.color")]}));
        assert_eq!(queued["place"], place + 1, "{queued}");
    }
    let refused = served.ask("copy.queue", json!({"copy": "q0", "says": []}));
    assert_eq!(refused["error"]["data"]["code"], "E0550", "{refused}");
    let flushed = served.call("copy.flush", json!({}));
    assert_eq!(flushed["runs"], 1, "one test for all fifty: {flushed}");
    let landed: Vec<String> = flushed["landed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["copy"].as_str().unwrap().to_owned())
        .collect();
    let asked: Vec<String> = order.iter().map(|i| format!("q{i}")).collect();
    assert_eq!(landed, asked, "in the order asked");
    assert_eq!(flushed["landed"][49]["landing"], 50, "{flushed}");
    let scene = fs::read_to_string(home.join("s.toml")).unwrap();
    for i in 0..MARKS {
        assert!(scene.contains(&mark(i, -2000, i * 8, 4, &format!("0x{:06x}", 0x40_0000 + i))), "mark_{i}");
    }
    let log = served.call("copy.landed", json!({}));
    assert_eq!(log["landing"], 50, "{log}");
    drop(served);
    let tested = frost(&["test", game.to_str().unwrap()]);
    assert!(tested.status.success(), "{}", String::from_utf8_lossy(&tested.stdout));
}

#[test]
fn a_queued_landing_that_fails_is_found_by_halves_and_held_and_the_others_land() {
    let Some(game) = made("queue_halves") else { return };
    let mut served = Served::start(&game);
    let folders: Vec<PathBuf> = (0..8).map(|i| served.copy(&format!("q{i}"))).collect();
    for (i, folder) in folders.iter().enumerate() {
        edit(folder, &first(i), &mark(i, -2000, i * 8, 4, "0x010101"));
    }
    // The sixth moves the ball too, which it does not say.
    edit(&folders[5], "x = 0, y = 270", "x = 9, y = 270");
    for i in 0..8 {
        served.call("copy.queue", json!({"copy": format!("q{i}"), "says": [format!("mark_{i}.Rect.color")]}));
    }
    let flushed = served.call("copy.flush", json!({}));
    let held: Vec<&str> =
        flushed["held"].as_array().unwrap().iter().map(|one| one["copy"].as_str().unwrap()).collect();
    assert_eq!(held, ["q5"], "{flushed}");
    assert!(flushed["held"][0]["line"].as_str().unwrap().contains("ball.Transform.x"), "{flushed}");
    let landed: Vec<&str> =
        flushed["landed"].as_array().unwrap().iter().map(|one| one["copy"].as_str().unwrap()).collect();
    assert_eq!(landed, ["q0", "q1", "q2", "q3", "q4", "q6", "q7"], "{flushed}");
    // All, then each half down to the one: at most 1 + 2 log2(8) runs.
    let runs = flushed["runs"].as_u64().unwrap();
    assert!(runs <= 7, "{runs} runs: {flushed}");
}

#[test]
fn adds_and_field_changes_queued_together_are_one_batch_and_one_run() {
    let Some(game) = made("queue_adds") else { return };
    let mut served = Served::start(&game);
    for i in 0..6 {
        let folder = served.copy(&format!("q{i}"));
        match i % 2 {
            0 => edit(&folder, &first(i), &mark(i, -2000, i * 8, 4, "0x020202")),
            _ => {
                let path = folder.join("s.toml");
                let text = fs::read_to_string(&path).unwrap();
                fs::write(&path, format!("{text}\n[added_{i}]\nRect = {{ w = 2, h = 2 }}\n")).unwrap();
            }
        }
        let says = match i % 2 {
            0 => format!("mark_{i}.Rect.color"),
            _ => format!("added_{i}"),
        };
        served.call("copy.queue", json!({"copy": format!("q{i}"), "says": [says]}));
    }
    let flushed = served.call("copy.flush", json!({}));
    assert_eq!((&flushed["runs"], flushed["landed"].as_array().unwrap().len()), (&json!(1), 6), "{flushed}");
}

#[test]
fn each_member_of_a_batch_is_a_change_of_its_own_with_its_own_lines_and_undo_takes_back_the_last() {
    let Some(game) = made("queue_members") else { return };
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start(&game);
    for i in 0..3 {
        let folder = served.copy(&format!("q{i}"));
        edit(&folder, &first(i), &mark(i, -2000, i * 8, 4, "0x030303"));
        served.call("copy.queue", json!({"copy": format!("q{i}"), "says": [format!("mark_{i}.Rect.color")]}));
    }
    let flushed = served.call("copy.flush", json!({}));
    assert_eq!(flushed["runs"], 1, "{flushed}");
    let changes: Vec<u64> =
        flushed["landed"].as_array().unwrap().iter().map(|one| one["change"].as_u64().unwrap()).collect();
    assert!(changes[0] < changes[1] && changes[1] < changes[2], "one change each, in queue order: {flushed}");
    // Each entry of the log has its own lines: mark_i's line of s.toml (the scene's line 6
    // for mark_0, then four lines a mark), and no other mark's.
    let log = served.call("copy.landed", json!({}));
    for i in 0..3 {
        let files = &log["entries"][i]["files"];
        let line = 6 + 4 * i as u64 + 2;
        let scene: Vec<&Value> =
            files.as_array().unwrap().iter().filter(|file| file["path"] == "s.toml").collect();
        assert_eq!(scene.len(), 1, "{log}");
        assert_eq!((&scene[0]["from"], &scene[0]["to"]), (&json!(line), &json!(line)), "q{i}: {log}");
    }
    // Undo takes back the last member alone.
    served.call("project.undo", json!({}));
    let scene = fs::read_to_string(home.join("s.toml")).unwrap();
    assert!(
        scene.contains(&mark(0, -2000, 0, 4, "0x030303"))
            && scene.contains(&mark(1, -2000, 8, 4, "0x030303"))
    );
    assert!(scene.contains(&first(2)), "{scene}");
    let log = served.call("copy.landed", json!({}));
    let undone: Vec<&Value> =
        log["entries"].as_array().unwrap().iter().map(|entry| &entry["undone"]).collect();
    assert_eq!(undone, [&json!(false), &json!(false), &json!(true)], "{log}");
}

#[test]
fn copy_list_answers_counts_and_groups_and_pages_without_a_row_it_was_not_asked() {
    let Some(game) = made("list_summary") else { return };
    let mut served = Served::start(&game);
    for (name, tag) in [("a1", "red/a"), ("a2", "red/b")] {
        served.call("copy.make", json!({"name": name, "for": tag}));
    }
    for name in ["b1", "b2", "b3"] {
        served.call("copy.make", json!({"name": name, "about": "blue tasks"}));
    }
    let folder = PathBuf::from(served.call("copy.list", json!({}))["copies"][0]["folder"].as_str().unwrap());
    edit(&folder, &first(0), &mark(0, -2000, 0, 4, "0x050505"));
    served.call("copy.land", json!({"copy": "a1", "says": ["mark_0.Rect.color"]}));
    let summary = served.call("copy.list", json!({"summary": true}));
    assert!(summary.get("copies").is_none(), "no rows: {summary}");
    assert_eq!(summary["count"], 5, "{summary}");
    assert_eq!(summary["states"], json!({"live": 5, "parked": 0, "busy": 0}), "{summary}");
    assert_eq!(summary["behind"], json!({"0": 1, "1-9": 4, "10+": 0}), "{summary}");
    assert_eq!(summary["tests"], json!({"passes": 1, "failed": 0, "none": 4}), "{summary}");
    assert_eq!(
        summary["groups"],
        json!([{"group": "blue", "count": 3, "live": 3, "behind": 3}, {"group": "red", "count": 2, "live": 2, "behind": 1}]),
        "{summary}"
    );
    let names = |answer: &Value| -> Vec<String> {
        answer["copies"]
            .as_array()
            .unwrap()
            .iter()
            .map(|copy| copy["copy"].as_str().unwrap().to_owned())
            .collect()
    };
    let page = served.call("copy.list", json!({"limit": 2}));
    assert_eq!(
        (names(&page), &page["next"]),
        (vec!["a1".to_owned(), "a2".to_owned()], &json!("a2")),
        "{page}"
    );
    let page = served.call("copy.list", json!({"limit": 2, "after": "a2"}));
    assert_eq!(names(&page), ["b1", "b2"], "{page}");
    let red = served.call("copy.list", json!({"group": "red"}));
    assert_eq!(names(&red), ["a1", "a2"], "{red}");
}

#[test]
fn copy_events_say_who_works_on_which_thing_and_what_became_of_it() {
    let Some(game) = made("events") else { return };
    let mut served = Served::start(&game);
    let ana = PathBuf::from(
        served.call("copy.make", json!({"name": "c0", "for": "ana"}))["folder"].as_str().unwrap(),
    );
    let ben = served.copy("c1");
    let what = |events: &Value| -> Vec<String> {
        events["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|event| format!("{} {}", event["copy"].as_str().unwrap(), event["what"].as_str().unwrap()))
            .collect()
    };
    let events = served.call("copy.events", json!({}));
    assert_eq!(what(&events), ["c0 made", "c1 made"], "{events}");
    assert_eq!(events["events"][0]["who"], "ana", "{events}");
    let seen = events["n"].as_u64().unwrap();
    edit(&ana, &first(3), &mark(3, -2000, 24, 4, "0x060606"));
    edit(&ben, &first(3), &mark(3, -2000, 24, 4, "0x070707"));
    let events = served.events_of_saves(seen, 2);
    // In the order the folders were looked at, which goes on from where the last ask
    // stopped: either copy's may come first.
    let mut working = what(&events);
    working.sort();
    assert_eq!(working, ["c0 working", "c1 working"], "{events}");
    let of_ana = events["events"].as_array().unwrap().iter().find(|event| event["copy"] == "c0").unwrap();
    assert_eq!(
        (&of_ana["who"], &of_ana["things"], &of_ana["fields"]),
        (&json!("ana"), &json!(["mark_3"]), &json!(["mark_3.Rect.color"])),
        "{events}"
    );
    let seen = events["n"].as_u64().unwrap();
    served.call("copy.land", json!({"copy": "c0", "says": ["mark_3.Rect.color"]}));
    served.ask("copy.land", json!({"copy": "c1", "says": ["mark_3.Rect.color"]}));
    let events = served.call("copy.events", json!({"after": seen}));
    assert_eq!(what(&events), ["c0 asked", "c0 tested", "c0 landed", "c1 asked", "c1 refused"], "{events}");
    let landed = &events["events"][2];
    assert_eq!(
        (&landed["landing"], &landed["fields"]),
        (&json!(1), &json!(["mark_3.Rect.color"])),
        "{events}"
    );
    let refused = &events["events"][4];
    assert_eq!(
        (&refused["code"], &refused["clashes"][0]["field"]),
        (&json!("E0477"), &json!("color")),
        "{events}"
    );
    assert_eq!(served.call("copy.events", json!({"after": events["n"]}))["events"], json!([]));
    // The stream is the session's: served again, it starts again, and says so.
    let started = events["started"].as_f64().unwrap();
    drop(served);
    let mut again = Served::start(&game);
    let afresh = again.call("copy.events", json!({"after": 7}));
    assert!(afresh["started"].as_f64().unwrap() > started, "{afresh}");
    assert_eq!((&afresh["n"], &afresh["events"]), (&json!(0), &json!([])), "{afresh}");
}

/// Every file under `folder` with its bytes, sorted, leaving out what starts with a dot.
fn all_bytes(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(at) = folders.pop() {
        for entry in fs::read_dir(&at).unwrap().flatten() {
            if entry.file_name().to_string_lossy().starts_with('.') || entry.file_name() == "session.json" {
                continue;
            }
            match entry.file_type().unwrap().is_dir() {
                true => folders.push(entry.path()),
                false => found.push((
                    entry.path().strip_prefix(folder).unwrap().to_owned(),
                    fs::read(entry.path()).unwrap(),
                )),
            }
        }
    }
    found.sort();
    found
}

#[test]
fn copies_keep_their_base_texts_once_and_a_copy_written_in_place_moves_no_other() {
    let Some(game) = made("cheap") else { return };
    let home = game.parent().unwrap().to_owned();
    let mut served = Served::start(&game);
    let folders: Vec<PathBuf> = (0..5).map(|i| served.copy(&format!("c{i}"))).collect();
    let kept = home.join(".frost/copies");
    // A record keeps its base's texts by hash, each text once for every copy that has it.
    for i in 0..5 {
        let record: Value =
            serde_json::from_slice(&fs::read(kept.join(format!("c{i}.json"))).unwrap()).unwrap();
        let files = record["base"]["files"].as_array().unwrap();
        assert!(files.iter().all(|file| file["text"].is_null()), "c{i}: {record}");
    }
    let texts: Vec<_> = fs::read_dir(kept.join(".texts")).unwrap().flatten().collect();
    assert_eq!(texts.len(), 3, "game.toml, s.toml and go.luau, once: {texts:?}");
    // A copy whose every file is written in place moves no byte of the game or another copy.
    let (game_before, other_before) = (all_bytes(&home), all_bytes(&folders[1]));
    for (path, bytes) in all_bytes(&folders[0]) {
        use std::io::Write as _;
        let mut file = fs::OpenOptions::new().write(true).open(folders[0].join(&path)).unwrap();
        file.write_all(&vec![b'x'; bytes.len()]).unwrap();
    }
    assert_eq!(all_bytes(&home), game_before, "the game as it was");
    assert_eq!(all_bytes(&folders[1]), other_before, "the other copy as it was");
    // Landing and rebasing read the texts back.
    edit(&folders[2], &first(4), &mark(4, -2000, 32, 4, "0x080808"));
    assert_eq!(
        served.call("copy.land", json!({"copy": "c2", "says": ["mark_4.Rect.color"]}))["landed"],
        true
    );
    assert_eq!(served.call("copy.rebase", json!({"copy": "c3"}))["base"]["landing"], 1);
    // When no copy keeps a text, it goes, but for what the landing log keeps of each
    // landing's writes (copy.diff).
    for i in 0..5 {
        served.call("copy.drop", json!({"copy": format!("c{i}")}));
    }
    let log: Value = serde_json::from_slice(&fs::read(home.join(".frost/landings.json")).unwrap()).unwrap();
    let mut named: Vec<String> = log["entries"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|entry| entry["texts"].as_array().unwrap().clone())
        .flat_map(|file| [file["before"].clone(), file["after"].clone()])
        .filter_map(|hash| hash.as_str().map(str::to_owned))
        .collect();
    named.sort();
    named.dedup();
    let mut left: Vec<String> = fs::read_dir(kept.join(".texts"))
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, named, "only what the landing log names is left once every copy is dropped");
}

#[test]
fn a_claim_is_seen_by_everyone_and_holds_no_one_back() {
    let Some(game) = made("claims") else { return };
    let mut served = Served::start(&game);
    let (boss, other) = (served.copy("boss"), served.copy("other"));
    let claimed = served.call(
        "copy.claim",
        json!({"copy": "boss", "things": ["mark_1"], "files": ["go.luau"], "about": "the boss fight"}),
    );
    assert_eq!(claimed["claims"]["things"], json!(["mark_1"]), "{claimed}");
    let row = served.call("copy.list", json!({"limit": 1}))["copies"][0].clone();
    assert_eq!(
        row["claims"],
        json!({"things": ["mark_1"], "files": ["go.luau"], "about": "the boss fight"}),
        "{row}"
    );
    // Another lands on the thing claimed: it lands, and is told whose it was.
    edit(&other, &first(1), &mark(1, -2000, 8, 4, "0x090909"));
    let landed = served.call("copy.land", json!({"copy": "other", "says": ["mark_1.Rect.color"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    assert_eq!(
        landed["claimed"],
        json!([{"thing": "mark_1", "copy": "boss", "about": "the boss fight"}]),
        "{landed}"
    );
    let events = served.call("copy.events", json!({}));
    let what: Vec<String> = events["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| format!("{} {}", event["copy"].as_str().unwrap(), event["what"].as_str().unwrap()))
        .collect();
    assert!(what.contains(&"boss claimed".to_owned()), "{what:?}");
    // Landing what it claimed ends the claim on it; release ends the rest.
    edit(&boss, &first(2), &mark(2, -2000, 16, 4, "0x0a0a0a"));
    served.call("copy.claim", json!({"copy": "boss", "things": ["mark_2"]}));
    served.call("copy.rebase", json!({"copy": "boss"}));
    served.call("copy.land", json!({"copy": "boss", "says": ["mark_2.Rect.color"]}));
    let row = served.call("copy.list", json!({"limit": 1}))["copies"][0].clone();
    assert_eq!(row["claims"]["things"], json!(["mark_1"]), "mark_2 landed: {row}");
    let released = served.call("copy.claim", json!({"copy": "boss", "release": true}));
    assert_eq!(released["claims"], Value::Null, "{released}");
    let summary = served.call("copy.list", json!({"summary": true}));
    assert_eq!(summary["claims"], 0, "{summary}");
}

#[test]
fn copy_events_and_copy_list_answer_a_page_and_a_bounded_one_when_none_is_asked() {
    let Some(game) = made("pages") else { return };
    let mut served = Served::start(&game);
    for i in 0..105 {
        served.copy(&format!("p{i:03}"));
    }
    // copy.events: a page and its next; left out, at most 500.
    let page = served.call("copy.events", json!({"limit": 2}));
    let ns: Vec<u64> =
        page["events"].as_array().unwrap().iter().map(|event| event["n"].as_u64().unwrap()).collect();
    assert_eq!((ns, &page["next"]), (vec![1, 2], &json!(2)), "{page}");
    let rest = served.call("copy.events", json!({"after": page["next"]}));
    assert_eq!(rest["events"].as_array().unwrap().len(), 103, "{rest}");
    assert_eq!(rest["next"], Value::Null, "nothing after: {rest}");
    // copy.list with no limit: the first 100 and where to go on.
    let listed = served.call("copy.list", json!({}));
    assert_eq!(listed["copies"].as_array().unwrap().len(), 100, "bounded");
    assert_eq!(listed["next"], "p099", "{}", listed["next"]);
    let more = served.call("copy.list", json!({"after": "p099"}));
    assert_eq!(more["copies"].as_array().unwrap().len(), 5);
    assert_eq!(more["next"], Value::Null);
}

#[test]
fn copies_made_from_one_moment_of_the_game_share_one_parked_moment() {
    let Some(game) = made("shared_moment") else { return };
    let mut served = Served::start(&game);
    // Sixteen live; the rest parked as more are made, each from the game as it stands.
    for i in 0..30 {
        served.copy(&format!("s{i:02}"));
    }
    let rows = served.call("copy.list", json!({}))["copies"].clone();
    let parked: Vec<&Value> =
        rows.as_array().unwrap().iter().filter(|row| row["state"] == "parked").collect();
    assert_eq!(parked.len(), 14, "{rows}");
    assert!(parked.iter().all(|row| row["shared"] == 14), "one moment for the fourteen: {rows}");
    // One that wakes and moves on is parked with a moment of its own.
    served.call("game.step", json!({"copy": "s00", "steps": 3}));
    served.call("copy.park", json!({"copy": "s00"}));
    let rows = served.call("copy.list", json!({}))["copies"].clone();
    let row = rows.as_array().unwrap().iter().find(|row| row["copy"] == "s00").unwrap().clone();
    assert_eq!((&row["state"], &row["shared"]), (&json!("parked"), &json!(1)), "{row}");
    // Its game goes on from where it was: three steps on.
    let stood = served.call("game.info", json!({"copy": "s00"}));
    assert_eq!(stood["step"], 3, "{stood}");
}
