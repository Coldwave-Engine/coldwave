//! A together test keeps the values of each run, not the reference value twice.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{json, Value};

fn made(name: &str, at: u64) -> (PathBuf, PathBuf, PathBuf) {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("change_values_{name}"));
    let _ = fs::remove_dir_all(&root);
    for folder in ["game", "a", "b"] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    let game = root.join("game/game.toml");
    fs::write(&game, "scene = \"s.toml\"\nscripts = [\"a.luau\", \"b.luau\"]\nreplay = { steps = 20, checksum = \"0000000000000000\" }\n").unwrap();
    fs::write(root.join("game/s.toml"), "[ball]\nTransform = { x = 0, y = 0 }\n").unwrap();
    for (name, amount) in [("a", 10), ("b", 20)] {
        fs::write(
            root.join(format!("game/{name}.luau")),
            "function step(dt) state.n = (state.n or 0) + 1 end\n",
        )
        .unwrap();
        fs::write(root.join(format!("{name}/{name}.luau")), format!("function step(dt)\n    state.n = (state.n or 0) + 1\n    if state.n >= {at} then\n        local e = find(\"ball\")\n        set(e, \"Transform\", \"x\", get(e, \"Transform\", \"x\") + {amount})\n    end\nend\n")).unwrap();
    }
    (game, root.join("a"), root.join("b"))
}

fn served(game: &Path, requests: &[(&str, Value)]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["serve", game.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for (id, (method, params)) in requests.iter().enumerate() {
        writeln!(input, "{}", json!({"jsonrpc":"2.0", "id":id, "method":method, "params":params})).unwrap();
    }
    drop(input);
    let out = child.wait_with_output().unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|line| {
            let reply: Value = serde_json::from_str(line).unwrap();
            assert!(reply.get("error").is_none(), "{reply}");
            reply["result"].clone()
        })
        .collect()
}

#[test]
fn each_alone_has_its_own_value_and_five_step_window_by_replaying_only_the_reported_field() {
    let (game, a, b) = made("window", 7);
    let params = json!({"folder":b, "with":[{"folder":a}], "says":[]});
    let answers = served(
        &game,
        &[
            ("change.test", json!({"folder":a,"says":["Transform.x"]})),
            ("change.test", json!({"folder":b,"says":["Transform.x"]})),
            ("change.test", params.clone()),
            ("change.test", params),
        ],
    );
    assert_eq!(answers[0]["passes"], true, "{}", answers[0]);
    assert_eq!(answers[1]["passes"], true, "{}", answers[1]);
    let answer = &answers[2];
    assert_eq!(answer["differs"]["step"], 7, "{answer}");
    let compare = &answer["differs"]["comparison"];
    assert_eq!(compare["window"], 5, "{answer}");
    assert_eq!(compare["from"], 3);
    assert_eq!(compare["to"], 7);
    assert_eq!(compare["alone"][0]["folder"], json!(a));
    assert_eq!(compare["alone"][1]["folder"], json!(b));
    for (run, value, file) in [
        (&compare["alone"][0], 10.0, "a.luau"),
        (&compare["alone"][1], 20.0, "b.luau"),
        (&compare["together"], 30.0, "b.luau"),
    ] {
        assert_eq!(run["value"], value, "{run}");
        assert_eq!(run["writer"]["file"], file, "{run}");
        let samples = run["samples"].as_array().unwrap();
        assert_eq!(samples.len(), 5);
        for (i, sample) in samples.iter().enumerate() {
            assert_eq!(sample["step"], 3 + i);
            assert_eq!(sample["present"], true);
            assert_eq!(sample["value"], if i == 4 { value } else { 0.0 });
        }
    }
    assert_eq!(compare["extra_steps"], 21);
    assert_eq!(compare, &answers[3]["differs"]["comparison"]);
    // Keep a real answer for the builder and a timing measurement (not a timing assertion).
    fs::write(game.parent().unwrap().join("answer.json"), serde_json::to_string_pretty(answer).unwrap())
        .unwrap();
}

#[test]
fn an_early_difference_keeps_step_zero_and_passing_tests_have_no_comparison() {
    let (game, a, b) = made("early", 1);
    let answers = served(
        &game,
        &[
            ("change.test", json!({"folder":b,"with":[{"folder":a}],"says":[]})),
            ("change.test", json!({"folder":b,"with":[{"folder":a}],"says":["Transform.x"]})),
        ],
    );
    let compare = &answers[0]["differs"]["comparison"];
    assert_eq!(compare["from"], 0, "{}", answers[0]);
    assert_eq!(compare["together"]["samples"].as_array().unwrap().len(), 2);
    assert_eq!(compare["together"]["samples"][0]["writer"]["kind"], "scene");
    assert_eq!(answers[1]["passes"], true);
    assert!(answers[1]["differs"].is_null());
}

#[test]
fn copies_are_named_and_the_served_game_does_not_move() {
    let (game, a, b) = made("copies", 7);
    let made = served(&game, &[("copy.make", json!({"name":"a"})), ("copy.make", json!({"name":"b"}))]);
    for (index, source, file) in [(0, a, "a.luau"), (1, b, "b.luau")] {
        let folder = Path::new(made[index]["folder"].as_str().unwrap());
        fs::copy(source.join(file), folder.join(file)).unwrap();
    }
    let answers = served(
        &game,
        &[
            ("world.checksum", json!({})),
            ("change.test", json!({"copy":"b","with":[{"copy":"a"}],"says":[]})),
            ("world.checksum", json!({})),
        ],
    );
    assert_eq!(answers[0], answers[2]);
    let alone = &answers[1]["differs"]["comparison"]["alone"];
    for (index, name, value) in [(0, "a", 10.0), (1, "b", 20.0)] {
        assert_eq!(alone[index]["copy"], name, "{}", answers[1]);
        assert!(alone[index].get("folder").is_none());
        assert!(alone[index]["who"].is_null());
        assert_eq!(alone[index]["value"], value);
    }
}

#[test]
fn three_changes_are_each_alone_not_a_prefix_of_the_stack() {
    let (game, a, b) = made("three", 7);
    let c = game.parent().unwrap().parent().unwrap().join("c");
    fs::create_dir_all(&c).unwrap();
    let project = fs::read_to_string(&game).unwrap().replace("\"b.luau\"", "\"b.luau\", \"c.luau\"");
    fs::write(&game, project).unwrap();
    fs::write(game.parent().unwrap().join("c.luau"), "function step(dt) state.n = (state.n or 0) + 1 end\n")
        .unwrap();
    fs::write(c.join("c.luau"), fs::read_to_string(b.join("b.luau")).unwrap().replace("+ 20", "+ 40"))
        .unwrap();
    let answer =
        served(&game, &[("change.test", json!({"folder":c,"with":[{"folder":a},{"folder":b}],"says":[]}))])
            .remove(0);
    let compare = &answer["differs"]["comparison"];
    for (index, value) in [10.0, 20.0, 40.0].iter().enumerate() {
        assert_eq!(compare["alone"][index]["value"], *value, "{answer}");
    }
    assert_eq!(compare["together"]["value"], 70.0);
    assert_eq!(compare["extra_steps"], 28);
}

#[test]
fn a_missing_thing_is_not_a_zero_or_an_unknown_run() {
    let (game, a, b) = made("absent", 1);
    fs::write(a.join("a.luau"), "function step(dt)\n state.n = (state.n or 0) + 1\n if state.n == 1 then spawn({name = \"extra\", Transform = {x = 10}}) end\nend\n").unwrap();
    fs::write(b.join("b.luau"), "function step(dt)\n state.n = (state.n or 0) + 1\n local e = find(\"extra\")\n if e then set(e, \"Transform\", \"x\", 20) end\nend\n").unwrap();
    let answer =
        served(&game, &[("change.test", json!({"folder":b,"with":[{"folder":a}],"says":[]}))]).remove(0);
    let compare = &answer["differs"]["comparison"];
    assert_eq!(answer["differs"]["entity"], "extra", "{answer}");
    assert_eq!(compare["alone"][1]["present"], false);
    assert!(compare["alone"][1]["value"].is_null());
    assert!(compare["alone"][1]["error"].is_null());
    assert_eq!(compare["alone"][0]["samples"][0]["present"], false);
    assert_eq!(compare["alone"][0]["samples"][1]["present"], true);
}

#[test]
fn an_unplayable_alone_is_reported_without_replacing_the_test_failure() {
    let (game, a, b) = made("unplayable", 7);
    fs::write(
        a.join("a.luau"),
        fs::read_to_string(a.join("a.luau"))
            .unwrap()
            .replace("end\nend", "end\n    set(find(\"ball\"), \"Transform\", \"y\", 1)\nend"),
    )
    .unwrap();
    let script = fs::read_to_string(b.join("b.luau")).unwrap().replace(
        "    if state.n",
        "    if get(find(\"ball\"), \"Transform\", \"y\") == 0 then error(\"needs a\") end\n    if state.n",
    );
    fs::write(b.join("b.luau"), script).unwrap();
    let answer =
        served(&game, &[("change.test", json!({"folder":b,"with":[{"folder":a}],"says":[]}))]).remove(0);
    assert_eq!(answer["differs"]["step"], 7, "{answer}");
    let one = &answer["differs"]["comparison"]["alone"][1];
    assert!(one["present"].is_null());
    assert!(one["value"].is_null());
    assert!(one["error"].as_str().unwrap().contains("needs a"));
    assert_eq!(one["samples"], json!([]));
}

#[test]
fn step_zero_has_one_sample_and_before_is_not_mislabelled_as_a_copy_alone() {
    let (game, a, b) = made("zero_before", 7);
    fs::write(a.join("s.toml"), "[ball]\nTransform = { x = 5, y = 0 }\n").unwrap();
    fs::write(b.join("s.toml"), "[ball]\nTransform = { x = 10, y = 0 }\n").unwrap();
    let before = game.parent().unwrap().parent().unwrap().join("before");
    fs::create_dir_all(&before).unwrap();
    fs::copy(&game, before.join("game.toml")).unwrap();
    for file in ["s.toml", "a.luau", "b.luau"] {
        fs::copy(game.parent().unwrap().join(file), before.join(file)).unwrap();
    }
    let answer = served(
        &game,
        &[("change.test", json!({"folder":b,"with":[{"folder":a}],"before":{"folder":before},"says":[]}))],
    )
    .remove(0);
    let compare = &answer["differs"]["comparison"];
    assert_eq!(compare["to"], 0, "{answer}");
    assert_eq!(compare["from"], 0);
    assert_eq!(compare["extra_steps"], 0);
    for (index, value) in [5.0, 10.0].iter().enumerate() {
        assert_eq!(compare["alone"][index]["samples"].as_array().unwrap().len(), 1);
        assert_eq!(compare["alone"][index]["value"], *value);
    }
}

#[test]
fn a_step_beyond_an_alones_recorded_run_is_explicitly_unavailable() {
    let (game, a, b) = made("short_run", 7);
    // A's own passing recording ends before the together failure. B restores the
    // longer recording in the combined game, but A's column must not extrapolate it.
    let project = fs::read_to_string(&game).unwrap();
    fs::write(a.join("game.toml"), project.replace("steps = 20", "steps = 3")).unwrap();
    fs::write(b.join("game.toml"), project).unwrap();
    let answer =
        served(&game, &[("change.test", json!({"folder":b,"with":[{"folder":a}],"says":[]}))]).remove(0);
    let one = &answer["differs"]["comparison"]["alone"][0];
    assert!(one["present"].is_null(), "{answer}");
    assert!(one["error"].as_str().unwrap().contains("ends at step 3"));
}

#[test]
fn before_is_the_base_of_each_with_alone_even_when_the_served_game_already_changed() {
    for count in [1, 2] {
        let (game, a, b) = made(&format!("distinct_before_{count}"), 7);
        let home = game.parent().unwrap();
        let before = home.parent().unwrap().join("before");
        fs::create_dir_all(&before).unwrap();
        for file in ["game.toml", "s.toml", "a.luau", "b.luau"] {
            fs::copy(home.join(file), before.join(file)).unwrap();
        }
        fs::copy(b.join("b.luau"), home.join("b.luau")).unwrap();
        let mut with = vec![json!({"folder": a})];
        if count == 2 {
            let empty = home.parent().unwrap().join("empty");
            fs::create_dir_all(&empty).unwrap();
            with.push(json!({"folder": empty}));
        }
        let answer =
            served(&game, &[("change.test", json!({"before":{"folder":before},"with":with,"says":[]}))])
                .remove(0);
        let compare = &answer["differs"]["comparison"];
        assert_eq!(answer["differs"]["was"], 10.0, "{answer}");
        assert_eq!(compare["alone"][0]["value"], 10.0, "{answer}");
        assert_eq!(compare["alone"][count]["value"], 20.0, "{answer}");
        if count == 2 {
            assert_eq!(compare["alone"][1]["value"], 0.0, "{answer}");
        }
        assert_eq!(compare["together"]["value"], 30.0, "{answer}");
        assert_eq!(compare["extra_steps"], if count == 1 { 21 } else { 28 });
    }
}
