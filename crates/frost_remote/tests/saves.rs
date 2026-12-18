//! Saves through a session: what a script keeps reaches a folder and comes back, what
//! cannot be kept is refused in words, and a run that was not given a folder touches
//! none and plays the same everywhere.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{fixtures, send};
use frost_platform::SavePlace;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn tally() -> PathBuf {
    fixtures().join("../saves/game.toml")
}

fn scratch(name: &str) -> PathBuf {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_remote_saves_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    folder
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

/// The fixture's board: launches, best, score, loud.
fn board(session: Session) -> Value {
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let board = call(&mut server, "world.get", json!({"entity": "board"}));
    board["result"]["components"]["Board"].clone()
}

/// The fixture, keeping its saves in `folder`.
fn kept_in(folder: &Path) -> Session {
    Session::load_keeping(&tally(), |id, saves| {
        assert_eq!((id, saves), (Some("frost.fixtures.tally"), true), "what the place is chosen by");
        Some(SavePlace::folder(folder.to_owned()))
    })
    .unwrap()
}

/// A game of one script, held in memory, keeping its saves in `folder` when given one.
fn game_in(script: &str, folder: Option<&Path>) -> Session {
    let files =
        [("game.toml", "scene = \"s.toml\"\nscripts = [\"k.luau\"]\n"), ("s.toml", ""), ("k.luau", script)];
    let files = files.map(|(name, text)| (name.to_owned(), text.to_owned()));
    let place = |_: Option<&str>, _| folder.map(|folder| SavePlace::folder(folder.to_owned()));
    Session::from_files_keeping(Path::new("game.toml"), files, place).unwrap()
}

fn game(script: &str) -> Session {
    game_in(script, None)
}

#[test]
fn what_a_game_saves_is_in_the_folder_as_toml_and_is_there_for_the_next_launch() {
    let folder = scratch("round");
    let first = kept_in(&folder);
    assert_eq!(first.saves_place(), Some(frost_platform::slashed(&folder)));
    // A first launch: the folder held nothing, and not what the project's recording declares.
    assert_eq!(board(first), json!({"launches": 1, "best": 0, "score": 0, "loud": true}));

    let mut server = Server::new(kept_in(&folder), Dialect::Protocol, Trust::Write);
    call(&mut server, "input.set", json!({"player": 0, "action": "count", "value": 1}));
    call(&mut server, "game.step", json!({"steps": 7}));
    call(&mut server, "input.set", json!({"player": 0, "action": "count", "value": 0}));
    call(&mut server, "input.set", json!({"player": 0, "action": "mute", "value": 1}));
    call(&mut server, "game.step", json!({"steps": 1}));
    server.session().settle_saves();
    assert_eq!(server.session().save_problems(), Vec::<String>::new());
    assert_eq!(fs::read_to_string(folder.join("profile.toml")).unwrap(), "best = 7\nlaunches = 2\n");
    assert_eq!(
        fs::read_to_string(folder.join("settings.toml")).unwrap(),
        "keys = [\"Space\", \"M\"]\nloud = false\n"
    );
    drop(server);

    assert_eq!(board(kept_in(&folder)), json!({"launches": 3, "best": 7, "score": 0, "loud": false}));
    // A reset under a folder is one more launch, from what the folder holds now.
    let mut next = kept_in(&folder);
    next.reset().unwrap();
    assert_eq!(board(next)["launches"], 5);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn every_kind_of_value_comes_back_as_it_was_kept_and_a_copy_is_the_script_s_own() {
    let folder = scratch("values");
    let script = r#"
function step(dt)
    local kept = { n = 0.1, whole = 3, big = 2 ^ 60, text = "a \"b\"\n", on = true, off = false,
        list = { 1, "two", { 3 } }, deep = { a = { b = { c = {} } } }, ["odd key"] = -0.0 }
    save.set("all", kept)
    local back = save.get("all")
    assert(back ~= kept and back.n == 0.1 and back.whole == 3 and back.big == 2 ^ 60)
    assert(back.text == "a \"b\"\n" and back.on == true and back.off == false)
    assert(#back.list == 3 and back.list[2] == "two" and back.list[3][1] == 3)
    assert(next(back.deep.a.b.c) == nil and 1 / back["odd key"] == -math.huge)
    back.whole = 4
    assert(save.get("all").whole == 3, "changing a copy changes no save")
    assert(save.get("never") == nil)
    save.set("b-2", {})
    local names = save.slots()
    assert(#names == 2 and names[1] == "all" and names[2] == "b-2")
    save.delete("b-2")
    save.delete("b-2")
    assert(#save.slots() == 1)
    state.done = true
end
"#;
    let mut session = game_in(script, Some(&folder));
    session.step().unwrap();
    drop(session);
    let text = fs::read_to_string(folder.join("all.toml")).unwrap();
    assert!(
        text.contains("big = 1152921504606847000.0\n") && text.contains("list = [1, \"two\", [3]]\n"),
        "{text}"
    );
    assert!(!folder.join("b-2.toml").exists(), "set and deleted in one step: never written");
    // The same values, read from the file by the next run.
    let again = "function step(dt) local b = save.get(\"all\") assert(b.n == 0.1 and b.deep.a.b.c and b.list[3][1] == 3) state.ok = true end";
    game_in(again, Some(&folder)).step().unwrap();
    fs::remove_dir_all(&folder).unwrap();
}

/// A table with gaps in its number keys, numbers beside names, and a list at the top of
/// a slot are kept as they are: the next run reads the same keys, numbers as numbers.
#[test]
fn a_table_with_gaps_or_with_numbers_beside_names_comes_back_as_it_was() {
    let folder = scratch("gaps");
    let keep = r#"function step(dt)
    save.set("times", { best = { [3] = 41.5, [7] = 60 }, items = { 1, 2, name = "x" }, ["12"] = "a name" })
    save.set("list", { "a", "b" })
    -- A slider's value as a component's field gives it, a 32-bit float: kept bit for bit.
    save.set("options", { volume = 0.4000000059604645, small = 2 ^ -20 })
    assert(save.get("options").volume == 0.4000000059604645)
end"#;
    let mut session = game_in(keep, Some(&folder));
    session.step().unwrap();
    session.settle_saves();
    let text = |slot: &str| fs::read_to_string(folder.join(format!("{slot}.toml"))).unwrap();
    assert_eq!(
        text("times"),
        "\"12\" = \"a name\"\nbest = { 3 = 41.5, 7 = 60 }\nitems = { 1 = 1, 2 = 2, name = \"x\" }\n"
    );
    assert_eq!(text("list"), "1 = \"a\"\n2 = \"b\"\n");
    assert_eq!(text("options"), "small = 0.00000095367431640625\nvolume = 0.4000000059604645\n");
    let again = r#"function step(dt)
    local times, list = save.get("times"), save.get("list")
    assert(times.best[3] == 41.5 and times.best[7] == 60 and times.best[1] == nil and times.best["3"] == nil)
    assert(times.items[2] == 2 and times.items.name == "x" and times["12"] == "a name" and times[12] == nil)
    assert(#list == 2 and list[2] == "b")
    local options = save.get("options")
    assert(options.volume == 0.4000000059604645 and options.volume ~= 0.4 and options.small == 2 ^ -20)
end"#;
    game_in(again, Some(&folder)).step().unwrap();
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn what_cannot_be_kept_is_refused_in_words_and_the_slot_keeps_what_it_had() {
    let refused = |call: &str| {
        let script = format!("save.set(\"kept\", {{ n = 1 }})\nfunction step(dt)\n    {call}\nend\n");
        let mut session = game(&script);
        let said = session.step().unwrap_err().to_string();
        assert_eq!(session.saves().len(), 1, "{call}: the slot that was there is still the only one");
        said
    };
    // The cap: 64 KB of text a slot.
    let big = refused("save.set(\"kept\", { text = string.rep(\"x\", 70000) })");
    assert!(big.contains("the slot \"kept\" would be 70010 bytes as text, and a slot holds at most 65536 (64 KB). Keep less in it, or spread it over more slots."), "{big}");
    // Just under it is kept.
    game("function step(dt) save.set(\"kept\", { text = string.rep(\"x\", 65520) }) end").step().unwrap();
    // A slot's name.
    for name in ["", "Profile", "a/b", "../up", "a b", "con.toml", "abcdefghijklmnopqrstuvwxyz0123456"] {
        for call in ["save.set(NAME, {})", "local _ = save.get(NAME)", "save.delete(NAME)"] {
            let said = refused(&call.replace("NAME", &format!("{name:?}")));
            assert!(said.contains("cannot be a slot's name. A name is 1 to 32 of the letters a to z, the digits, `-` and `_`"), "{name}: {said}");
        }
    }
    // What a save cannot hold.
    let function = refused("save.set(\"kept\", { deep = { run = print } })");
    assert!(
        function.contains("the slot \"kept\" cannot hold `data.deep.run`: it is a function.")
            && function.contains("A save holds numbers, strings, true or false, and tables of those."),
        "{function}"
    );
    let half = refused("save.set(\"kept\", { times = { [1.5] = 40 } })");
    assert!(half.contains("the slot \"kept\" cannot hold `data.times`: it has the number key 1.5, and a number key in a save is a whole number"), "{half}");
    let twice = refused("save.set(\"kept\", { [3] = 1, [\"3\"] = 2 })");
    assert!(
        twice.contains("cannot hold `data`: it has the number key 3 and the name \"3\" at once"),
        "{twice}"
    );
    // A call a helper made says where the helper was called from: the error's own line
    // is only the first of them.
    let script = "local function keep(slot, data)\n    save.set(slot, data)\nend\nlocal function finish()\n    keep(\"Bad Name\", {})\nend\nfunction step(dt)\n    finish()\nend\n";
    let called = game(script).step().unwrap_err().to_string();
    assert!(called.starts_with("E0302 k.luau line 2: \"Bad Name\" cannot be a slot's name."), "{called}");
    assert!(
        called.ends_with(" Called at k.luau line 2, from k.luau line 5, from k.luau line 8."),
        "{called}"
    );
    let number = refused("save.set(\"kept\", 5)");
    assert!(
        number.contains(
            "`save.set` keeps a table, like save.set(\"profile\", { best = 120 }), but was given a number. To empty a slot: save.delete."
        ),
        "{number}"
    );
    // Too many slots: the first 32 are kept, the next is refused.
    let mut session = game("function step(dt) for at = 1, 40 do save.set(\"s\" .. at, {}) end end");
    let many = session.step().unwrap_err().to_string();
    assert!(many.contains("the game has 32 slots already, and that is the most."), "{many}");
    assert_eq!(session.saves().len(), 32);
}

#[test]
fn a_recording_starts_from_the_saves_it_declares_on_any_machine_and_touches_no_folder() {
    let beside = tally().with_file_name("saves");
    let played = |mut session: Session| {
        for _ in 0..40 {
            session.step_recorded().unwrap();
        }
        let checksum = session.checksum();
        (board(session), checksum)
    };
    // The fixture's own recording, from the saves its project declares.
    let (seen, checksum) = played(Session::load(&tally()).unwrap());
    assert_eq!(seen, json!({"launches": 3, "best": 20, "score": 20, "loud": true}));
    assert_eq!(format!("{checksum:016x}"), "53099f2c82cdadac");
    assert!(!beside.exists(), "a run that was given no folder made none");

    // What the session says it played carries the saves it started from...
    let mut session = Session::load(&tally()).unwrap();
    for _ in 0..40 {
        session.step_recorded().unwrap();
    }
    let recording = session.recording();
    assert!(
        recording.starts_with("saves = { profile = { best = 12, launches = 2 }, settings = { keys = [\"Space\", \"M\"], loud = false } }\nrecording = [\n"),
        "{recording}"
    );
    // ...so it plays the same on a machine whose player has other saves, and leaves them be.
    let folder = scratch("replay");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("profile.toml"), "best = 900\nlaunches = 77\n").unwrap();
    // Opening the game on the folder was a launch of it, and is kept as one.
    let mut other = kept_in(&folder);
    other.settle_saves();
    let kept = "best = 900\nlaunches = 78\n";
    assert_eq!(fs::read_to_string(folder.join("profile.toml")).unwrap(), kept);
    other.play_recording(Path::new("run.toml"), &recording).unwrap();
    assert_eq!(played(other), (seen.clone(), checksum));
    assert_eq!(fs::read_to_string(folder.join("profile.toml")).unwrap(), kept, "the replay wrote nothing");
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1, "and nothing beside it");

    // A recording that declares none starts from none, whatever the project declares.
    let mut bare = Session::load(&tally()).unwrap();
    bare.play_recording(Path::new("run.toml"), "recording = [{ steps = 40 }]\n").unwrap();
    assert_eq!(played(bare).0, json!({"launches": 1, "best": 0, "score": 0, "loud": true}));
    // Seeking is replaying: under a folder too it is the declared saves that are played.
    let mut sought = kept_in(&folder);
    sought.seek(40).unwrap();
    assert_eq!(sought.checksum(), checksum);
    drop(sought);
    let after = fs::read_to_string(folder.join("profile.toml")).unwrap();
    assert_eq!(after, "best = 900\nlaunches = 79\n", "one more launch, and nothing of the replay");

    // A declared save is checked like one a script sets.
    let wrong = "saves = { \"Bad Name\" = { a = 1 } }\nrecording = []\n";
    let said = Session::load(&tally())
        .unwrap()
        .play_recording(Path::new("run.toml"), wrong)
        .unwrap_err()
        .to_string();
    assert!(
        said.contains("E0408")
            && said.contains("`saves.Bad Name` cannot be a save: \"Bad Name\" cannot be a slot's name."),
        "{said}"
    );
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_save_cut_off_before_its_rename_leaves_the_old_one_and_one_that_cannot_be_read_is_said() {
    let folder = scratch("cut");
    fs::create_dir_all(&folder).unwrap();
    // The last run was killed between writing the new file and renaming it.
    fs::write(folder.join("profile.toml"), "best = 5\nlaunches = 1\n").unwrap();
    fs::write(folder.join("profile.toml.tmp"), "best = 6\nlaun").unwrap();
    // And somebody's editor left a slot that is not TOML, and a file that is no slot.
    fs::write(folder.join("settings.toml"), "loud = \n").unwrap();
    fs::write(folder.join("Notes.toml"), "a = 1\n").unwrap();
    let mut session = kept_in(&folder);
    let problems = session.save_problems();
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(
        problems[0].starts_with("E0451: the save \"Notes\" in ")
            && problems[0].contains("cannot be a slot's name"),
        "{}",
        problems[0]
    );
    assert!(
        problems[1].starts_with("E0451: the save \"settings\" in ")
            && problems[1].contains("is left unread: it is not valid TOML: "),
        "{}",
        problems[1]
    );
    assert_eq!(session.save_problems(), Vec::<String>::new(), "said once");
    assert_eq!(board(session), json!({"launches": 2, "best": 5, "score": 0, "loud": true}));
    assert!(!folder.join("profile.toml.tmp").exists());
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_protocol_lists_the_saves_and_sets_them() {
    let mut server = Server::new(Session::load(&tally()).unwrap(), Dialect::Protocol, Trust::Write);
    let listed = call(&mut server, "save.list", json!({}));
    assert_eq!(
        listed["result"],
        json!({"step": 0, "place": null, "slots": {
            "profile": {"best": 12, "launches": 3},
            "settings": {"keys": ["Space", "M"], "loud": false},
        }})
    );
    let set = call(
        &mut server,
        "save.set",
        json!({"slot": "extra", "data": {"levels": [{"stars": 2}], "name": "Ada"}}),
    );
    assert_eq!(set["result"]["slots"]["extra"], json!({"levels": [{"stars": 2}], "name": "Ada"}));
    let emptied = call(&mut server, "save.set", json!({"slot": "settings"}));
    assert_eq!(
        emptied["result"]["slots"].as_object().unwrap().keys().collect::<Vec<_>>(),
        ["extra", "profile"]
    );
    for (params, says) in [
        (
            json!({"slot": "Bad", "data": {}}),
            "E0450: the save was not kept: \"Bad\" cannot be a slot's name.",
        ),
        (json!({"slot": "a", "data": {"x": null}}), "E0450: the save was not kept: `data.x` is null"),
        (json!({"slot": "a", "data": {"x": "y".repeat(70_000)}}), "a slot holds at most 65536 (64 KB)"),
    ] {
        let refused = call(&mut server, "save.set", params);
        let said = refused["error"]["message"].as_str().unwrap_or_default().to_owned();
        assert!(said.contains(says), "{refused}");
    }
    // A connection that may only read cannot set.
    let mut reader = Server::new(Session::load(&tally()).unwrap(), Dialect::Protocol, Trust::Read);
    assert!(call(&mut reader, "save.list", json!({}))["result"]["slots"].is_object());
    let refused = call(&mut reader, "save.set", json!({"slot": "a", "data": {}}));
    assert!(refused["error"]["message"].as_str().unwrap().starts_with("E0417"), "{refused}");
}

/// A check loads a game of its own and calls its `on_scene`, which in the fixture counts
/// a launch and saves it. That game starts from the declared saves and keeps none: the
/// session's folder and the session's own slots are as they were.
#[test]
fn a_check_reads_and_writes_no_save_of_the_session_or_the_folder() {
    let folder = scratch("check");
    let mut server = Server::new(kept_in(&folder), Dialect::Protocol, Trust::Write);
    server.session().settle_saves();
    let before = fs::read_to_string(folder.join("profile.toml")).unwrap();
    assert_eq!(before, "best = 0\nlaunches = 1\n");
    let slots = call(&mut server, "save.list", json!({}))["result"]["slots"].clone();
    for _ in 0..3 {
        let checked = call(&mut server, "game.check", json!({}));
        assert_eq!(checked["result"]["problems"], json!([]), "{checked}");
    }
    call(&mut server, "game.step", json!({"steps": 2}));
    server.session().settle_saves();
    assert_eq!(fs::read_to_string(folder.join("profile.toml")).unwrap(), before);
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1, "only the launch's own slot");
    assert_eq!(call(&mut server, "save.list", json!({}))["result"]["slots"], slots);
    fs::remove_dir_all(&folder).unwrap();
}

/// A debugger and a place together: a reset under an attached debugger is one more
/// launch of what the folder holds, a seek plays from the declared saves and leaves
/// the folder alone, and the debugger is still attached with its breakpoint after both.
#[cfg(feature = "debug")]
#[test]
fn a_debugged_session_resets_from_its_folder_and_seeks_from_the_declared_saves() {
    let folder = scratch("debugged");
    let mut server = Server::new(kept_in(&folder), Dialect::Protocol, Trust::Trusted);
    let attached = call(&mut server, "debug.attach", json!({}));
    assert_eq!(attached["result"]["attached"], true, "{attached}");
    // A line no step of this test reaches: the mute toggle.
    let set = call(&mut server, "debug.breakpoints", json!({"file": "tally.luau", "lines": [45]}));
    assert!(set["error"].is_null(), "{set}");
    let launches = |server: &mut Server| {
        let board = call(server, "world.get", json!({"entity": "board"}));
        board["result"]["components"]["Board"]["launches"].clone()
    };
    let in_folder = |server: &mut Server| {
        server.session().settle_saves();
        fs::read_to_string(folder.join("profile.toml")).unwrap()
    };
    let debugged = |server: &mut Server| {
        let state = call(server, "debug.state", json!({}));
        assert_eq!(state["result"]["attached"], true, "{state}");
        let lines = call(server, "debug.breakpoints", json!({"file": "tally.luau", "lines": [45]}));
        assert!(lines["error"].is_null(), "{lines}");
    };

    let before = launches(&mut server).as_u64().unwrap();
    assert_eq!(in_folder(&mut server), format!("best = 0\nlaunches = {before}\n"));
    let reset = call(&mut server, "game.reset", json!({}));
    assert!(reset["error"].is_null(), "{reset}");
    assert_eq!(launches(&mut server), json!(before + 1), "a reset is a launch from the folder");
    let held = in_folder(&mut server);
    assert_eq!(held, format!("best = 0\nlaunches = {}\n", before + 1));
    debugged(&mut server);

    let sought = call(&mut server, "game.seek", json!({"step": 5}));
    assert!(sought["error"].is_null(), "{sought}");
    assert_eq!(launches(&mut server), json!(3), "the declared saves say two launches before this one");
    assert_eq!(in_folder(&mut server), held, "a replay writes nothing to the folder");
    debugged(&mut server);
    fs::remove_dir_all(&folder).unwrap();
}

/// A save that could not be written is a warning a protocol client reads in `log.since`,
/// once, though nobody reads the server's standard error.
#[test]
fn a_save_that_could_not_be_written_is_a_warning_in_the_log_once() {
    let folder = scratch("logged");
    fs::create_dir_all(&folder).unwrap();
    // A file where the folder should be: every write is refused.
    fs::write(folder.join("saves"), "in the way").unwrap();
    let script = "local n = 0\nfunction step(dt) n += 1 save.set(\"profile\", { n = n }) end";
    let session = game_in(script, Some(&folder.join("saves")));
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    call(&mut server, "game.step", json!({"steps": 5}));
    server.session().settle_saves();
    let warned = |server: &mut Server| {
        let log = call(server, "log.since", json!({}));
        let lines = log["result"]["lines"].as_array().unwrap_or_else(|| panic!("{log}")).clone();
        let saves = lines.iter().filter(|line| line["kind"] == "warning");
        saves.map(|line| line["text"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    let first = warned(&mut server);
    assert_eq!(first.len(), 1, "five refused writes, one warning: {first:?}");
    assert!(
        first[0].starts_with("E0604: the save in ") && first[0].contains("/saves/profile.toml"),
        "{first:?}"
    );
    call(&mut server, "game.step", json!({"steps": 5}));
    server.session().settle_saves();
    assert_eq!(warned(&mut server), first, "and it is not said again while it goes on failing");
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_check_warns_of_a_local_outside_the_functions_that_a_function_writes() {
    let project = "scene = \"s.toml\"\nscripts = [\"kept.luau\"]\nlibraries = [\"lib/count.luau\"]\n";
    let kept = "local count = library(\"lib/count.luau\")\nlocal speed = 3\nlocal turns = 0\n\nfunction step(dt)\n    turns += 1\n    state.x = (state.x or 0) + speed * count.next()\nend\n";
    let library = "local count = {}\nlocal seen = {}\ncount.first = 1\n\nfunction count.next()\n    seen.n = (seen.n or count.first) + 1\n    return seen.n\nend\n\nreturn count\n";
    let files = |kept: &str, library: &str| {
        vec![
            ("game.toml".to_owned(), project.to_owned()),
            ("s.toml".to_owned(), String::new()),
            ("kept.luau".to_owned(), kept.to_owned()),
            ("lib/count.luau".to_owned(), library.to_owned()),
        ]
    };
    let problems = |kept: &str, library: &str| {
        Session::from_files(Path::new("game.toml"), files(kept, library)).unwrap().problems()
    };
    let found = problems(kept, library);
    let places: Vec<_> = found
        .iter()
        .map(|problem| (problem.error, problem.code.as_str(), problem.file_in(Path::new("")), problem.line))
        .collect();
    // The script's counter, at the line that writes it, and the table the library
    // fills in a function. What is only read (`speed`, `count`) and what is written as
    // the file loads (`count.first`) is not there.
    let warned = |file: &str, line| (false, "W0309", Some(file.to_owned()), Some(line));
    assert_eq!(places, [warned("kept.luau", 6), warned("lib/count.luau", 6)]);
    assert!(
        found[0].message.starts_with(
            "W0309 kept.luau: line 6: a function writes `turns`, a `local` declared outside the script's functions (line 3). A snapshot does not hold it"
        ) && found[0].message.ends_with("Move it into `state` (`state.turns`), which a snapshot holds, or, for a cache built from `state`, empty it in the script's `on_restore()`. See `frost reference state`."),
        "{}",
        found[0].message
    );
    assert!(found[1].message.contains("a function writes into the table in `seen`"), "{}", found[1].message);
    // Kept in `state`, there is nothing to say. (A library has no `state` of its own:
    // the script hands it its own, or the check's first second fails, E0302.)
    let moved = "local count = library(\"lib/count.luau\")\nlocal speed = 3\n\nfunction step(dt)\n    state.turns = (state.turns or 0) + 1\n    state.x = (state.x or 0) + speed * count.next(state)\nend\n";
    let stated = "local count = {}\ncount.first = 1\n\nfunction count.next(state)\n    state.n = (state.n or count.first) + 1\n    return state.n\nend\n\nreturn count\n";
    assert_eq!(problems(moved, stated), []);
}
