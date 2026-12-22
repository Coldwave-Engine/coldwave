//! `frost playtest` on a whole game: the shooter template, which its pilot plays from the
//! title through four waves and a boss to morning. What the pilot held plays again without
//! it, to the same checksum; and a copy broken as an edit breaks a game is lost or stuck,
//! with the step. The rules of a verdict are held one by one in `frost_remote`'s
//! `tests/playtest.rs`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

/// The shooter in a folder of its own, with `edit` made in its script: the text and what an
/// author wrote for it.
fn shooter(name: &str, edit: Option<(&str, &str)>) -> PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/shooter");
    let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join("playtest").join(name);
    let _ = fs::remove_dir_all(&to);
    copy(&from, &to);
    if let Some((text, instead)) = edit {
        let script = fs::read_to_string(to.join("main.luau")).unwrap();
        assert_eq!(script.matches(text).count(), 1, "`{text}` is in the shooter's script once");
        fs::write(to.join("main.luau"), script.replace(text, instead)).unwrap();
    }
    to
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        match path.is_dir() {
            _ if name.to_string_lossy().starts_with('.') => {}
            true => copy(&path, &to.join(&name)),
            false => drop(fs::copy(&path, to.join(&name)).unwrap()),
        }
    }
}

/// What `frost ARGS` says in `folder` (standard output, then standard error), and its exit
/// status.
fn frost(folder: &Path, args: &[&str]) -> (String, String, i32) {
    let run = Command::new(env!("CARGO_BIN_EXE_frost")).args(args).current_dir(folder).output().unwrap();
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (text(&run.stdout), text(&run.stderr), run.status.code().unwrap())
}

/// `frost playtest --json` in `folder`: the answer, which fits an agent's budget, and the exit
/// status.
fn played(folder: &Path) -> (Value, i32) {
    let (said, wrong, code) = frost(folder, &["playtest", "--json"]);
    assert!(said.len() <= 4_096, "{} bytes: {said}", said.len());
    (serde_json::from_str(&said).unwrap_or_else(|_| panic!("{said}{wrong}")), code)
}

#[test]
fn the_shooter_is_played_to_its_win_and_plays_again_with_no_pilot_to_the_same_checksum() {
    let folder = shooter("won", None);
    let (won, code) = played(&folder);
    assert_eq!((&won["outcome"], code), (&json!("won"), 0), "{won}");
    let (step, checksum) = (won["step"].to_string(), won["checksum"].as_str().unwrap());
    assert_eq!(won["line"], format!("won at step {step}: Game.mode is win. pilot.luau played it."));
    let last = won["changed"].as_array().unwrap().iter().find(|row| row["what"] == "Game.mode").unwrap();
    assert_eq!(
        (last["step"].to_string(), &last["was"], &last["now"]),
        (step.clone(), &json!("play"), &json!("win"))
    );
    // With no pilot there at all: what it held is a recording like any other.
    fs::remove_file(folder.join("pilot.luau")).unwrap();
    let recording = won["recording"].as_str().unwrap();
    let (again, wrong, _) =
        frost(&folder, &["run", "--headless", "--steps", &step, "--input", recording, "game.toml"]);
    assert!(
        again.contains(&format!("world checksum: {checksum}\n")),
        "{checksum} was wanted: {again}{wrong}"
    );
    let (held, wrong, code) = frost(&folder, &["test", "game.toml", "--recordings", ".frost/playtest"]);
    assert_eq!(code, 0, "{held}{wrong}");
    assert!(held.contains("tested 1 recording against game.toml: all passed"), "{held}");
}

/// "The Dusk should come down a little slower": 0.8 a step in place of 1. A hundred taken away
/// by 0.8 at a time never lands on 0, which is when it can be hurt, so it never can. Nothing
/// fails, and every frame of it looks right.
#[test]
fn a_shooter_whose_boss_can_never_be_hurt_is_stuck_at_it() {
    let folder = shooter("stuck", Some(("boss.intro -= 1", "boss.intro -= 0.8")));
    let (stuck, code) = played(&folder);
    assert_eq!((&stuck["outcome"], code), (&json!("stuck"), 1), "{stuck}");
    let rows = stuck["progress"].as_array().unwrap();
    let since = rows.iter().filter_map(|row| row["since"].as_u64()).max().unwrap();
    assert_eq!(stuck["step"].as_u64(), Some(since + 1_800), "half a minute after the last of its progress");
    assert_eq!(
        rows[2],
        json!({"read": "Game.boss_hp", "now": 110, "since": since}),
        "it came, and was never hurt"
    );
    assert!(
        stuck["line"].as_str().unwrap().contains(&format!("Game.boss_hp at 110 since step {since}")),
        "{stuck}"
    );
    // The next ask it names is one that works: what the script keeps has the reason in it.
    let next = stuck["next"][0]["why"].as_str().unwrap().split('`').nth(1).unwrap();
    let words: Vec<&str> = next.split(' ').skip(1).collect();
    let (state, wrong, _) = frost(&folder, &words);
    assert!(state.contains("\"intro\":-0.7999999999997787"), "frost {words:?}: {state}{wrong}");
}

/// "One heart is enough": the lamplighter starts with one, and a pilot that lost three of five
/// does not see the morning.
#[test]
fn a_shooter_made_too_hard_is_lost_at_the_step_the_light_goes_out() {
    let folder = shooter("lost", Some(("hero_hp = 5,", "hero_hp = 1,")));
    let (lost, code) = played(&folder);
    assert_eq!((&lost["outcome"], code), (&json!("lost"), 1), "{lost}");
    let hurt = lost["changed"].as_array().unwrap().iter().find(|row| row["what"] == "Game.hp").unwrap();
    assert_eq!(hurt, &json!({"step": lost["step"], "what": "Game.hp", "was": 1, "now": 0}));
    // The same for a person, in a few lines, and a command that says who wrote the last heart.
    let (said, _, code) = frost(&folder, &["playtest"]);
    assert_eq!(code, 1, "{said}");
    assert!(said.starts_with(&format!("lost at step {}: Game.mode is over. ", lost["step"])), "{said}");
    assert!(
        said.contains("  Game.hp 1 -> 0\n") && said.contains("recording  .frost/playtest/game.toml\n"),
        "{said}"
    );
    let next =
        said.lines().find_map(|line| line.strip_prefix("next: `frost blame ")?.split('`').next()).unwrap();
    let words: Vec<&str> = std::iter::once("blame").chain(next.split(' ')).collect();
    let (who, wrong, _) = frost(&folder, &words);
    assert!(
        who.contains("game.Game.hp is 0") && who.contains("script main.luau:"),
        "frost {words:?}: {who}{wrong}"
    );
}

/// A game that is over in its first steps, where "two seconds before" is before the start.
#[test]
fn every_command_an_answer_names_is_one_that_works() {
    let project = "scene = 's.toml'\nscripts = ['main.luau']\n[components]\nGame = { mode = 'play', hp = 2 }\n[input]\nactions = ['wait']\n[playtest]\nwin = { field = 'Game.mode', value = 'win' }\nlose = { field = 'Game.mode', value = 'over' }\nprogress = [{ field = 'Game.hp' }]\nstuck = 5\npilot = 'pilot.luau'\n";
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("playtest/short");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let write = |name: &str, text: &str| fs::write(folder.join(name), text).unwrap();
    write("game.toml", project);
    write("s.toml", "[game]\nGame = {}\n");
    write("pilot.luau", "function step() input.hold('wait') end\n");
    let step =
        |does: &str| format!("state.steps = 0\nfunction step()\n    state.steps += 1\n    {does}\nend\n");
    for (does, outcome, commands) in [
        ("if state.steps == 2 then set(find('game'), 'Game', 'hp', 0) elseif state.steps == 3 then set(find('game'), 'Game', 'mode', 'over') end", "lost", 2),
        ("", "stuck", 2),
        ("error('no floor')", "failed", 1),
    ] {
        write("main.luau", &step(does));
        let (answer, _) = played(&folder);
        assert_eq!(answer["outcome"], outcome, "{answer}");
        let next = answer["next"].as_array().unwrap().iter();
        let next = next.chain(answer["items"].as_array().unwrap().iter().map(|item| &item["next"]));
        let whys: Vec<&str> = next.filter_map(|next| next["why"].as_str()).collect();
        let asked: Vec<&str> = whys.iter().flat_map(|why| why.split('`').skip(1).step_by(2)).collect();
        let asked: Vec<&str> = asked.into_iter().filter_map(|ask| ask.strip_prefix("frost ")).collect();
        assert_eq!(asked.len(), commands, "{answer}");
        for ask in asked {
            let (said, wrong, code) = frost(&folder, &ask.split(' ').collect::<Vec<_>>());
            // A machine with no graphics adapter draws no frames, and says so.
            assert!(code == 0 || wrong.contains("E0201"), "frost {ask}: {said}{wrong}");
        }
    }
}

/// A project that says nothing of winning is played on its recording, and is no win.
#[test]
fn with_no_table_the_exit_status_is_1_and_the_answer_says_what_to_write() {
    let folder = shooter("bare", None);
    let project = fs::read_to_string(folder.join("game.toml")).unwrap();
    let bare = frost_remote::shipped_project(&project, true);
    fs::write(folder.join("game.toml"), bare).unwrap();
    let (answer, code) = played(&folder);
    assert_eq!((&answer["outcome"], &answer["played_by"], code), (&Value::Null, &json!("recording"), 1));
    assert!(answer["line"].as_str().unwrap().contains("The project file has no `[playtest]`"), "{answer}");
}

/// 2, and not 1, when nothing was learnt of the game.
#[test]
fn a_mistake_is_exit_status_2_and_names_its_place() {
    let folder = shooter("mistake", None);
    let pilot = fs::read_to_string(folder.join("pilot.luau")).unwrap();
    fs::write(folder.join("pilot.luau"), pilot.replace("game.hero, game.boss", "game.herr, game.boss"))
        .unwrap();
    let (said, wrong, code) = frost(&folder, &["playtest", "game.toml"]);
    assert_eq!((said.as_str(), code), ("", 2), "{wrong}");
    assert!(
        wrong.contains("E0614: pilot.luau line ") && wrong.contains("The mistake is the pilot's"),
        "{wrong}"
    );
    for (args, why) in [
        (vec!["playtest", "--step", "5"], "unknown option `--step`"),
        (vec!["playtest", "--steps", "none"], "`--steps` needs a whole number"),
        (vec!["playtest", "game.toml", "other.toml"], "name one game"),
        (vec!["playtest", "--steps", "40000"], "at most 36000"),
    ] {
        let (_, wrong, code) = frost(&folder, &args);
        assert!(code == 2 && wrong.contains(why), "frost {args:?}: {wrong}");
    }
    // Fewer steps than the game takes, for a folder named from elsewhere.
    fs::write(folder.join("pilot.luau"), pilot).unwrap();
    let (said, wrong, code) = frost(folder.parent().unwrap(), &["playtest", "mistake", "--steps", "90"]);
    assert!(code == 1 && said.starts_with("out of steps at step 90: neither won nor lost."), "{said}{wrong}");
    assert!(said.contains("recording  mistake/.frost/playtest/game.toml\n"), "{said}");
}
