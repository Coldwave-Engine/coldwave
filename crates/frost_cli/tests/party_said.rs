//! The party's tests of what a change says (`change.test {copy}`, `copy.land`,
//! `copy.flush`): a thing kept by number declared in the change that adds a thing, a key
//! said below the top of a script's state, what differs named where no value does (a thing
//! made, the random source), a copy behind a landing told so first, and a said part held
//! to a value another copy's landing made unless said written over (`PART@STEP!`).

mod party_kit;

use std::fs;

use party_kit::*;
use serde_json::{json, Value};

#[test]
fn a_copy_behind_a_landing_on_a_file_it_changed_is_told_so_first_and_to_rebase() {
    let Some(game) = made("behind") else { return };
    let mut served = Served::start(&game);
    let (red, late) = (served.copy("red"), served.copy("late"));
    edit(&red, &first(7), &mark(7, -2000, 56, 4, "0xff0000"));
    let landed = served.call("copy.land", json!({"copy": "red", "says": ["mark_7.Rect.color"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    edit(&late, &first(8), &mark(8, -2000, 64, 4, "0x00ff00"));
    let says = json!(["mark_8.Rect.color"]);
    let held = served.call("change.test", json!({"copy": "late", "says": says}));
    assert_eq!(held["passes"], false, "the copy's s.toml has mark_7 as it was: {held}");
    let line = held["line"].as_str().unwrap();
    assert!(line.starts_with("this copy is behind landing 1"), "{line}");
    for said in ["s.toml", "\"red\"", "copy.rebase", "mark_7.Rect.color"] {
        assert!(line.contains(said), "{said}: {line}");
    }
    assert_eq!(held["behind"]["landings"], json!([1]), "{held}");
    assert_eq!(held["behind"]["base"], 0, "{held}");
    served.call("copy.rebase", json!({"copy": "late"}));
    let passed = served.call("change.test", json!({"copy": "late", "says": says}));
    assert_eq!(passed["passes"], true, "{passed}");
    assert!(passed.get("behind").is_none_or(Value::is_null), "{passed}");
}

#[test]
fn a_said_part_does_not_cover_a_value_another_copy_landed_unless_it_says_it_writes_over_it() {
    let Some(game) = made("over_landed") else { return };
    let mut served = Served::start(&game);
    let (lamp, feel) = (served.copy("lamp"), served.copy("feel"));
    fusion_line(&lamp, "    if state.n >= 100 then set(find(\"mark_3\"), \"Rect\", \"w\", 9) end");
    let landed = served.call("copy.land", json!({"copy": "lamp", "says": ["mark_3.Rect.w@100"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    // Made before landing 1, it writes the whole of mark_3's Rect from step 1 on: merged,
    // over the 9 that landing 1 puts there from step 100.
    let script = feel.join("go.luau");
    let text = fs::read_to_string(&script).unwrap();
    let text = text.replace(" end\nend\n", " end\n    set(find(\"mark_3\"), \"Rect\", \"w\", 5)\nend\n");
    fs::write(&script, text).unwrap();
    let held = served.call("copy.land", json!({"copy": "feel", "says": ["mark_3.Rect@1"]}));
    assert_eq!(held["landed"], false, "{held}");
    let line = held["line"].as_str().unwrap();
    assert!(line.starts_with("Not landed: at step 100 mark_3.Rect.w is 5"), "{line}");
    for said in ["landing 1", "\"lamp\"", "mark_3.Rect.w from step 100", "`mark_3.Rect@1!`"] {
        assert!(line.contains(said), "{said}: {line}");
    }
    let landed = served.call("copy.land", json!({"copy": "feel", "says": ["mark_3.Rect@1!"]}));
    assert_eq!(landed["landed"], true, "said as written over: {landed}");
}

#[test]
fn a_queued_landing_over_another_copy_s_landed_value_is_held_as_copy_land_holds_it() {
    let Some(game) = made("over_queued") else { return };
    let mut served = Served::start(&game);
    let (lamp, feel, other) = (served.copy("lamp"), served.copy("feel"), served.copy("other"));
    fusion_line(&lamp, "    if state.n >= 100 then set(find(\"mark_3\"), \"Rect\", \"w\", 9) end");
    let landed = served.call("copy.land", json!({"copy": "lamp", "says": ["mark_3.Rect.w@100"]}));
    assert_eq!(landed["landed"], true, "{landed}");
    let script = feel.join("go.luau");
    let text = fs::read_to_string(&script).unwrap();
    let text = text.replace(" end\nend\n", " end\n    set(find(\"mark_3\"), \"Rect\", \"w\", 5)\nend\n");
    fs::write(&script, text).unwrap();
    edit(&other, &first(9), &mark(9, -2000, 72, 4, "0x00ff00"));
    served.call("copy.queue", json!({"copy": "other", "says": ["mark_9.Rect.color"]}));
    served.call("copy.queue", json!({"copy": "feel", "says": ["mark_3.Rect@1"]}));
    let flushed = served.call("copy.flush", json!({}));
    assert_eq!(flushed["landed"].as_array().map(Vec::len), Some(1), "the other lands: {flushed}");
    let held = &flushed["held"][0];
    assert_eq!(held["copy"], "feel", "{flushed}");
    let line = held["line"].as_str().unwrap();
    assert!(line.contains("landing 1") && line.contains("`mark_3.Rect@1!`"), "{line}");
    served.call("copy.queue", json!({"copy": "feel", "says": ["mark_3.Rect@1!"]}));
    let flushed = served.call("copy.flush", json!({}));
    assert_eq!(flushed["landed"][0]["copy"], "feel", "said as written over: {flushed}");
}

#[test]
fn an_add_and_the_declaration_of_the_kept_thing_in_one_change_land_together() {
    // The game keeps the ball's number and does not declare it: the change adds a thing
    // and the line the engine's advice names, together. Its own declaration holds it.
    let Some(game) = keeping("declared_with", "    state.ball = ball\n") else { return };
    let mut served = Served::start(&game);
    let folder = served.copy("adds");
    add_aaa(&folder);
    let script = folder.join("go.luau");
    let text = fs::read_to_string(&script).unwrap();
    fs::write(&script, format!("keeps_things {{ \"ball\" }}\n\n{text}")).unwrap();
    let tested = served.call("change.test", json!({"copy": "adds", "says": ["aaa"]}));
    assert_eq!(tested["passes"], true, "{tested}");
    // The ball made another thing's number: still held, by the change's declaration too.
    let other = served.copy("other");
    add_aaa(&other);
    let script = other.join("go.luau");
    let text = fs::read_to_string(&script).unwrap();
    let text = text.replace("    state.ball = ball\n", "    state.ball = find(\"mark_0\")\n");
    fs::write(&script, format!("keeps_things {{ \"ball\" }}\n\n{text}")).unwrap();
    let held = served.call("change.test", json!({"copy": "other", "says": ["aaa"]}));
    assert_eq!(held["passes"], false, "{held}");
    assert!(held["line"].as_str().unwrap().contains("state.ball"), "{held}");
    let landed = served.call("copy.land", json!({"copy": "adds", "says": ["aaa"]}));
    assert_eq!(landed["landed"], true, "{landed}");
}

#[test]
fn a_key_of_state_said_deeper_than_the_top_covers_that_key_alone() {
    let Some(game) = keeping("deeper", "    state.hero = { e = ball, x = 3 }\n") else { return };
    let mut served = Served::start(&game);
    let folder = served.copy("adds");
    add_aaa(&folder);
    let says = json!(["aaa", "state:go.luau:hero.e"]);
    let tested = served.call("change.test", json!({"copy": "adds", "says": says}));
    assert_eq!(tested["passes"], true, "{tested}");
    let said = &tested["said"][1];
    assert_eq!(said["first_differs"], 1, "the key said differs, and is seen to: {tested}");
    // Another key of the same table is still held.
    let more = served.copy("more");
    add_aaa(&more);
    let script = more.join("go.luau");
    let text = fs::read_to_string(&script).unwrap();
    fs::write(&script, text.replace("x = 3 }", "x = 4 }")).unwrap();
    let held = served.call("change.test", json!({"copy": "more", "says": says}));
    assert_eq!(held["passes"], false, "{held}");
    assert!(held["line"].as_str().unwrap().contains("`state.hero.x`"), "{held}");
}

#[test]
fn a_change_that_draws_the_random_source_once_more_is_told_how_many_times_by_which_line_and_what_to_say() {
    let Some(game) = made("drawn") else { return };
    let mut served = Served::start(&game);
    let folder = served.copy("draws");
    fusion_line(&folder, "    if state.n == 50 then local _ = math.random(2) end");
    let held = served.call("change.test", json!({"copy": "draws", "says": []}));
    assert_eq!(held["passes"], false, "{held}");
    let line = held["line"].as_str().unwrap();
    assert!(line.starts_with("at step 50 the random source stands elsewhere"), "{line}");
    assert!(line.contains("drew it 1 more time"), "{line}");
    assert!(line.contains("go.luau:5"), "the line that drew: {line}");
    assert!(line.contains("`random@50`"), "what to say: {line}");
    assert_eq!(held["differs"]["part"], "random", "{held}");
    let passed = served.call("change.test", json!({"copy": "draws", "says": ["random@50"]}));
    assert_eq!(passed["passes"], true, "{passed}");
}

#[test]
fn a_thing_made_whose_parts_are_not_said_is_named_with_the_line_that_made_it_and_what_to_say() {
    let Some(game) = made("made_unsaid") else { return };
    let mut served = Served::start(&game);
    let folder = served.copy("makes");
    fusion_line(
        &folder,
        "    if state.n == 5 then spawn({ name = \"extra\", Transform = { x = -900, y = 0 }, Rect = { w = 1, h = 1 } }) end",
    );
    let held = served.call("change.test", json!({"copy": "makes", "says": ["entities@5"]}));
    assert_eq!(held["passes"], false, "{held}");
    let line = held["line"].as_str().unwrap();
    assert!(!line.contains("no value a command shows differs"), "{line}");
    assert!(line.starts_with("at step 5 the entity extra"), "{line}");
    assert!(line.contains("made by script go.luau:5"), "{line}");
    assert!(line.contains("Rect") && line.contains("Transform"), "its parts: {line}");
    assert!(line.contains("`extra@5`"), "what to say: {line}");
    let passed = served.call("change.test", json!({"copy": "makes", "says": ["extra@5"]}));
    assert_eq!(passed["passes"], true, "{passed}");
}

#[test]
fn an_add_said_with_entities_is_told_that_entities_pairs_the_unnamed_by_slot() {
    let Some(game) = made("entities_slots") else { return };
    let mut served = Served::start(&game);
    let folder = served.copy("adds");
    add_aaa(&folder);
    let held = served.call("change.test", json!({"copy": "adds", "says": ["entities", "aaa"]}));
    assert_eq!(held["passes"], false, "{held}");
    let line = held["line"].as_str().unwrap();
    assert!(line.contains("leave `entities` out"), "{line}");
    let passed = served.call("change.test", json!({"copy": "adds", "says": ["aaa"]}));
    assert_eq!(passed["passes"], true, "{passed}");
}
