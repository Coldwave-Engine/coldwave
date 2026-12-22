//! `game.playtest` over the protocol: whether a game can still be won, by the project's
//! `[playtest]`; and, for a project with none, one report of a play on the recording.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::send;
use frost_remote::{Dialect, Problem, Server, Session, Trust};
use serde_json::{json, Value};

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

fn call(server: &mut Server, params: Value) -> Value {
    ask(server, "game.playtest", params)
}

fn report(server: &mut Server, params: Value) -> Value {
    let reply = call(server, params);
    assert!(reply["error"].is_null(), "{reply}");
    reply["result"].clone()
}

fn items<'a>(report: &'a Value, kind: &str) -> Vec<&'a Value> {
    report["items"].as_array().unwrap().iter().filter(|item| item["kind"] == kind).collect()
}

fn line(report: &Value) -> &str {
    report["line"].as_str().unwrap()
}

// A game with a `[playtest]` ---------------------------------------------------------------

/// A walk: the hero goes by `move_x`, a coin lies at 5, the gate at 10 wins the game and the
/// pit at -3 ends it. `dive` is an action no key reaches.
const WALK: &str = r#"
function step()
    local hero, game = find("hero"), find("game")
    local x = get(hero, "Hero", "x") + input.get("move_x") * tuning.speed
    set(hero, "Hero", "x", x)
    if x == 5 then set(game, "Game", "gold", 1) end
    if x >= 10 then set(game, "Game", "mode", "win") end
    if x <= -3 then set(game, "Game", "mode", "over") end
end
"#;

const TABLE: &str = "win = { field = 'Game.mode', value = 'win' }\nlose = { field = 'Game.mode', value = 'over' }\nprogress = [{ field = 'Game.gold' }]\nstuck = 20\npilot = 'pilot.luau'\n";

/// A pilot that holds `held` of `move_x` each step, where `x` is where the hero stands.
fn walks(held: &str) -> String {
    format!("function step()\n    local x = get(find(\"hero\"), \"Hero\", \"x\")\n    input.hold(\"move_x\", {held})\nend\n")
}

/// The walk's files, with this `[playtest]`, `recording` line and pilot.
fn walk(table: &str, recording: &str, game: &str, pilot: &str) -> Vec<(String, Vec<u8>)> {
    let project = format!(
        "scene = 'yard.toml'\nscenes = ['cave.toml']\nscripts = ['main.luau']\n[components]\nGame = {{ mode = 'play', gold = 0 }}\nHero = {{ x = 0.0 }}\nFoe = {{ hp = 3 }}\n[tuning]\nspeed = 1\n[input]\nactions = ['move_x', 'dive']\n{recording}[input.keys]\nmove_x = {{ negative = 'Left', positive = 'Right' }}\n[playtest]\n{table}"
    );
    let files = [
        ("game.toml", project.as_str()),
        ("yard.toml", "[game]\nGame = {}\n[hero]\nHero = {}\n"),
        ("cave.toml", "[game]\nGame = {}\n[boss]\nFoe = {}\n"),
        ("main.luau", game),
        ("pilot.luau", pilot),
    ];
    files.into_iter().map(|(name, text)| (name.to_owned(), text.as_bytes().to_vec())).collect()
}

fn served(files: Vec<(String, Vec<u8>)>) -> Server {
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Write)
}

/// The walk, played by a pilot that holds `held`.
fn walked(held: &str) -> Value {
    report(&mut served(walk(TABLE, "", WALK, &walks(held))), json!({}))
}

/// The code and the message of a refused ask.
fn refused(files: Vec<(String, Vec<u8>)>) -> (String, String) {
    let error = call(&mut served(files), json!({}))["error"].clone();
    (error["data"]["code"].as_str().unwrap_or_default().to_owned(), error["message"].to_string())
}

/// The walk's files in a folder of their own, and the project file's path.
fn on_disk(name: &str, files: Vec<(String, Vec<u8>)>) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("playtest").join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    for (name, bytes) in files {
        fs::write(folder.join(name), bytes).unwrap();
    }
    folder.join("game.toml")
}

#[test]
fn a_game_its_pilot_wins_is_won_at_that_step_with_what_changed_last() {
    let won = walked("1");
    assert_eq!((&won["outcome"], &won["step"]), (&json!("won"), &json!(10)), "{won}");
    assert_eq!(line(&won), "won at step 10: Game.mode is win. pilot.luau played it.");
    assert_eq!(won["played_by"], "pilot.luau");
    assert_eq!(won["progress"], json!([{"read": "Game.gold", "now": 1, "since": 5}]));
    // Where the hero stands changes in every step, which is no news.
    assert_eq!(
        won["changed"],
        json!([
            {"step": 5, "what": "Game.gold", "was": 0, "now": 1},
            {"step": 10, "what": "Game.mode", "was": "play", "now": "win"},
        ])
    );
    assert_eq!(won["next"], json!([]));
    assert_eq!(won["recording"], Value::Null, "a game that is not on disk is given no files");
}

#[test]
fn a_game_its_pilot_loses_is_lost_and_one_that_stands_still_is_stuck_since_when() {
    let lost = walked("-1");
    assert_eq!((&lost["outcome"], &lost["step"]), (&json!("lost"), &json!(3)), "{lost}");
    assert_eq!(
        line(&lost),
        "lost at step 3: Game.mode is over. Game.gold stood at 0 since the start. pilot.luau played it."
    );
    // To the coin and two on, and then to and fro.
    let stuck = walked("if x >= 7 then -1 else 1");
    assert_eq!((&stuck["outcome"], &stuck["step"]), (&json!("stuck"), &json!(25)), "{stuck}");
    assert_eq!(
        line(&stuck),
        "stuck at step 25: nothing of progress changed for 20 steps. Game.gold stood at 1 since step 5. pilot.luau played it."
    );
    assert_eq!(stuck["progress"], json!([{"read": "Game.gold", "now": 1, "since": 5}]));
}

/// The end of the steps is no verdict: a table with no `progress` never says stuck.
#[test]
fn a_play_that_runs_out_of_steps_is_not_called_stuck() {
    let files = |table: &str| walk(table, "", WALK, &walks("if x >= 7 then -1 else 1"));
    let less = report(&mut served(files(TABLE)), json!({"steps": 24}));
    assert_eq!((&less["outcome"], &less["step"]), (&json!("out_of_steps"), &json!(24)), "{less}");
    assert_eq!(
        line(&less),
        "out of steps at step 24: neither won nor lost. Game.gold stood at 1 since step 5. pilot.luau played it."
    );
    let plain = "win = { field = 'Game.mode', value = 'win' }\nsteps = 60\npilot = 'pilot.luau'\n";
    let open = report(&mut served(files(plain)), json!({}));
    assert_eq!((&open["outcome"], &open["step"]), (&json!("out_of_steps"), &json!(60)), "{open}");
    assert!(open["next"][0]["why"].as_str().unwrap().contains("`progress`"), "{open}");
}

#[test]
fn a_step_that_wins_and_loses_at_once_is_lost() {
    let both =
        TABLE.replace("field = 'Game.mode', value = 'over'", "field = 'Hero.x', op = '>=', value = 10");
    let answer = report(&mut served(walk(&both, "", WALK, &walks("1"))), json!({}));
    assert_eq!((&answer["outcome"], &answer["step"]), (&json!("lost"), &json!(10)), "{answer}");
    assert!(line(&answer).starts_with("lost at step 10: Hero.x is 10."), "{answer}");
}

/// A win that would be "won at step 0" whatever the game does: a value written wrong.
#[test]
fn an_end_that_holds_before_the_first_step_is_refused_with_its_value() {
    let wrong = |table: &str| refused(walk(table, "", WALK, &walks("1")));
    let (code, said) = wrong(&TABLE.replace("'Game.mode', value = 'win'", "'Game.gold', value = 0"));
    assert_eq!(code, "E0613", "{said}");
    assert!(
        said.contains("game.toml line 15: `playtest.win` holds before the first step: Game.gold is 0."),
        "{said}"
    );
    let (code, said) = wrong(&TABLE.replace("value = 'over'", "value = 'play'"));
    assert_eq!(code, "E0613", "{said}");
    assert!(
        said.contains("line 16: `playtest.lose` holds before the first step: Game.mode is play."),
        "{said}"
    );
}

/// The table is held to the game it is of, at its own line; a thing of a later scene is one.
#[test]
fn a_table_that_names_what_the_game_has_not_is_refused_at_its_line() {
    let table = |read: &str| TABLE.replace("{ field = 'Game.gold' }", read);
    let (code, said) = refused(walk(&table("{ field = 'Game.silver' }"), "", WALK, &walks("1")));
    assert_eq!(code, "E0408", "{said}");
    assert!(said.contains("game.toml line 17: `Game` has no field"), "{said}");
    let (code, said) = refused(walk(&table("{ field = 'Foe.hp', entity = 'bos' }"), "", WALK, &walks("1")));
    assert_eq!(code, "E0414", "{said}");
    assert!(
        said.contains("line 17: no living entity has the id or scene name") && !said.contains("cave"),
        "{said}"
    );
    let boss = walk(&table("{ field = 'Foe.hp', entity = 'boss' }"), "", WALK, &walks("1"));
    assert_eq!(report(&mut served(boss), json!({}))["progress"][0]["read"], "boss's Foe.hp");
}

/// `frost check` holds the table and the pilot to the game without playing it.
#[test]
fn a_check_of_the_game_finds_what_is_wrong_with_the_table_and_the_pilot() {
    let found = |name: &str, table: &str, pilot: &str| {
        let game = on_disk(name, walk(table, "", WALK, pilot));
        let place = |problem: &Problem| {
            let file = problem.file_in(game.parent().unwrap()).unwrap_or_default();
            format!("{} {} {file}:{}", problem.error, problem.code, problem.line.unwrap_or_default())
        };
        Session::check(&game).0.iter().map(place).collect::<Vec<_>>()
    };
    assert_eq!(found("good", TABLE, &walks("1")), Vec::<String>::new());
    let early = TABLE.replace("value = 'win'", "value = 'play'");
    assert_eq!(found("early", &early, &walks("1")), ["true E0613 game.toml:15"]);
    let mistaken = "function step()\n    input.hold(\"move_x\" 1)\nend\n";
    assert_eq!(found("mistake", TABLE, mistaken), ["true E0614 pilot.luau:2"]);
    let missing = TABLE.replace("pilot.luau", "hand.luau");
    assert_eq!(found("missing", &missing, &walks("1")), ["true E0614 game.toml:19"]);
}

/// A pilot's mistake says nothing of the game, and is not said of it.
#[test]
fn a_pilots_mistake_is_the_pilots_with_its_line_and_no_verdict() {
    let wrong = |pilot: &str| refused(walk(TABLE, "", WALK, pilot));
    let (code, said) = wrong("local seen = 0\nfunction step()\n    seen += 1\n    if seen == 4 then input.hold(\"jump\") end\nend\n");
    assert_eq!(code, "E0614", "{said}");
    assert!(said.contains("pilot.luau line 4: ") && said.contains("(before step 4)"), "{said}");
    assert!(said.contains("The mistake is the pilot's and not the game's"), "{said}");
    // What it printed to be mended by is not lost with it.
    let (_, said) = wrong("function step()\n    print(\"foes\", #each(\"Foe\"))\n    get(each(\"Foe\")[1], \"Foe\", \"hp\")\nend\n");
    assert!(
        said.contains("pilot.luau line 3: ") && said.contains("(before step 1; the last it printed is "),
        "{said}"
    );
    let (code, said) = wrong("function step()\n    set(find(\"game\"), \"Game\", \"mode\", \"win\")\nend\n");
    assert_eq!(code, "E0614", "{said}");
    assert!(said.contains("a pilot has no `set`"), "{said}");
    // A loop that never ends is stopped as a script's is, on no line that anything knows.
    let (code, said) = wrong("function step()\n    while true do end\nend\n");
    assert_eq!(code, "E0614", "{said}");
    assert!(said.contains("pilot.luau: the script did not finish within one step's budget"), "{said}");
    let (code, said) = wrong("local idle = true\n");
    assert_eq!(code, "E0614", "{said}");
    assert!(said.contains("defines no `step`"), "{said}");
}

/// The likely fault then is the pilot, after an edit of the game it reads.
#[test]
fn a_pilot_that_holds_nothing_is_said_to() {
    let never = walked("0");
    assert!(line(&never).contains("stuck at step 20: "), "{never}");
    assert!(line(&never).contains("It held no input at all: look at the pilot first"), "{never}");
    let stopped = walked("if x < 7 then 1 else 0");
    assert_eq!(stopped["step"], 25, "{stopped}");
    assert!(line(&stopped).contains("It held no input since step 7: look at the pilot first"), "{stopped}");
    let alone = WALK.replace("input.get(\"move_x\")", "1");
    let won = report(&mut served(walk(TABLE, "", &alone, &walks("0"))), json!({}));
    assert_eq!(won["outcome"], "won", "{won}");
    assert!(
        line(&won).ends_with("It held no input at all: the game is won with no one playing it."),
        "{won}"
    );
}

#[test]
fn with_no_pilot_the_recording_plays_and_the_answer_says_what_that_is_worth() {
    let table = TABLE.replace("pilot = 'pilot.luau'\n", "");
    let recorded =
        |steps: u32| walk(&table, &format!("recording = [{{ steps = {steps}, move_x = 1 }}]\n"), WALK, "");
    let won = report(&mut served(recorded(12)), json!({}));
    assert_eq!((&won["played_by"], &won["step"]), (&json!("recording"), &json!(10)), "{won}");
    assert_eq!(line(&won), "won at step 10: Game.mode is win. The project's recording played it.");
    let short = report(&mut served(recorded(7)), json!({}));
    assert_eq!((&short["outcome"], &short["step"]), (&json!("out_of_steps"), &json!(7)), "{short}");
    assert!(line(&short).contains("this does not say the game cannot be won: a pilot"), "{short}");
    assert!(short["next"][0]["why"].as_str().unwrap().contains("name a `pilot`"), "{short}");
    // The table's `steps` end a recording's play as they end a pilot's.
    let few = recorded(12).into_iter().map(|(name, bytes)| {
        let text = String::from_utf8(bytes).unwrap().replace("stuck = 20", "stuck = 20\nsteps = 6");
        (name, text.into_bytes())
    });
    let few = report(&mut served(few.collect()), json!({}));
    assert_eq!((&few["outcome"], &few["step"]), (&json!("out_of_steps"), &json!(6)), "{few}");
    assert!(few["next"][0]["why"].as_str().unwrap().contains("more `steps`"), "{few}");
    let (code, said) = refused(walk(&table, "", WALK, ""));
    assert_eq!(code, "E0614", "{said}");
    assert!(said.contains("game.toml line 14: ") && said.contains("no one plays"), "{said}");
}

/// A menu of one button in the middle of the frame, where the pointer rests, and a pilot that
/// presses it and lets go of it. The interface takes the press, so no script of the game reads
/// it: the pilot is answered what it holds itself.
#[test]
fn a_pilot_presses_a_button_of_the_interface_and_lets_go_of_it() {
    let menu = |event: &str| {
        let project = "scene = 's.toml'\nscripts = ['main.luau']\n[window]\nsize = [320, 180]\n[ui]\npress = 'click'\n[components]\nMenu = { chosen = false }\n[input]\nactions = ['x', 'y', 'click']\npointer = { x = 'x', y = 'y' }\n[input.keys]\nclick = ['MouseLeft']\n[playtest]\nwin = { field = 'Menu.chosen', value = true }\nprogress = [{ field = 'Menu.chosen' }]\nstuck = 12\npilot = 'pilot.luau'\n";
        let scene = "[menu]\nMenu = {}\n[button]\nTransform = {}\nScreen = {}\nNode = { w = 60, h = 40 }\nAnchor = { x = 0.5, y = 0.5 }\nRect = {}\nButton = { event = 'choose' }\n";
        let main = format!("function step()\n    for _ in events('{event}') do set(find('menu'), 'Menu', 'chosen', true) end\nend\n");
        let pilot = "function step()\n    local down = input.held('click')\n    assert(input.just_pressed('click') == down)\n    input.hold('click', not down)\nend\n";
        let files = [("game.toml", project), ("s.toml", scene), ("main.luau", &main), ("pilot.luau", pilot)];
        files.into_iter().map(|(name, text)| (name.to_owned(), text.as_bytes().to_vec())).collect()
    };
    let won = report(&mut served(menu("choose")), json!({}));
    assert_eq!(won["outcome"], "won", "{won}");
    // An edit that gave the event another name: the game's fault, and the pilot did hold.
    let stuck = report(&mut served(menu("chosen")), json!({}));
    assert_eq!((&stuck["outcome"], &stuck["step"]), (&json!("stuck"), &json!(12)), "{stuck}");
    assert!(!line(&stuck).contains("held no input"), "{stuck}");
}

/// A key of the game's own script is a row, one it let go of too, and is called by the script's
/// name only among several: what the engine keeps beside it (`frame.background`) is no script.
#[test]
fn what_changed_last_is_of_the_game_s_own_scripts() {
    let near = "state[\"near\" .. x] = true\n    state[\"near\" .. x - 3] = nil\n    if x == 5 then";
    let kept = format!(
        "function on_scene() frame.background(0x102030) end\n{}",
        WALK.replace("if x == 5 then", near)
    );
    let won = report(&mut served(walk(TABLE, "", &kept, &walks("1"))), json!({}));
    assert_eq!(
        won["changed"],
        json!([
            {"step": 9, "what": "state.near9", "was": null, "now": true},
            {"step": 9, "what": "state.near6", "was": true, "now": null},
            {"step": 10, "what": "state.near10", "was": null, "now": true},
            {"step": 10, "what": "state.near7", "was": true, "now": null},
            {"step": 10, "what": "Game.mode", "was": "play", "now": "win"},
        ])
    );
}

#[test]
fn a_failed_step_ends_the_play_at_its_line() {
    let broken = WALK.replace("if x == 5 then", "if x == 6 then error('no floor') end\n    if x == 5 then");
    let game = on_disk("failed", walk(TABLE, "", &broken, &walks("1")));
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Read);
    let failed = report(&mut server, json!({}));
    assert_eq!(
        (&failed["outcome"], &failed["step"], &failed["failed"]),
        (&json!("failed"), &json!(6), &json!(1))
    );
    assert!(
        line(&failed).starts_with("failed at step 6 at main.luau:6 (E0302), which `items` has in full."),
        "{failed}"
    );
    assert!(items(&failed, "failed")[0]["said"].as_str().unwrap().contains("no floor"), "{failed}");
    assert_eq!(failed["checksum"], Value::Null, "the world is part way through a step");
    // Its recording has the input and no run to be held to.
    let kept = fs::read_to_string(failed["recording"].as_str().unwrap()).unwrap();
    assert!(kept.contains("recording = [") && !kept.contains("replay ="), "{kept}");
}

/// The line points at the first failure, so an answer too long is cut elsewhere, and that
/// failure's own words are shortened and not left out.
#[test]
fn a_failure_of_many_words_is_cut_short_and_never_left_out() {
    let broken = WALK.replace(
        "if x == 5 then",
        "if x == 6 then error('no floor ' .. string.rep('\"', 3000)) end\n    if x == 5 then",
    );
    let failed = report(&mut served(walk(TABLE, "", &broken, &walks("1"))), json!({}));
    let said = items(&failed, "failed")[0]["said"].as_str().unwrap().to_owned();
    assert!(said.contains("no floor \"\"") && said.ends_with("(cut short)"), "{failed}");
    assert!(line(&failed).contains("which `items` has"), "{failed}");
    let text = |answer: &Value| {
        let mut answer = answer.clone();
        answer["png"] = Value::Null;
        answer.to_string().len()
    };
    assert!(text(&failed) <= 4096 + 8, "{} bytes", text(&failed));
}

/// What is kept beside a game on disk: the pilot's input as a recording that says the run it
/// comes to, and the picture. What changed the files is the next play.
#[test]
fn a_play_on_disk_keeps_its_recording_and_its_still_and_leaves_the_served_game() {
    let game = on_disk("kept", walk(TABLE, "", WALK, &walks("1")));
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Write);
    ask(&mut server, "game.step", json!({"steps": 3}));
    let won = report(&mut server, json!({}));
    let folder = game.parent().unwrap().join(".frost/playtest");
    assert_eq!(won["recording"].as_str().unwrap(), frost_platform::slashed(&folder.join("game.toml")));
    let kept = fs::read_to_string(folder.join("game.toml")).unwrap();
    let run = format!("replay = {{ steps = 10, checksum = \"{}\" }}\n", won["checksum"].as_str().unwrap());
    assert!(kept.contains(&run) && kept.contains("{ steps = 10, move_x = 1 }"), "{kept}");
    assert_eq!(
        ask(&mut server, "game.info", json!({}))["result"]["step"],
        3,
        "the served game stands where it was"
    );
    // Another project file of the folder keeps its own beside it.
    let second = game.with_file_name("game.two.toml");
    fs::copy(&game, &second).unwrap();
    let mut other = Server::new(Session::load(&second).unwrap(), Dialect::Protocol, Trust::Write);
    let second = report(&mut other, json!({}))["recording"].clone();
    assert!(second.as_str().unwrap().ends_with("/.frost/playtest/game.two.toml"), "{second}");
    // A file that cannot be put in place is not named, and nothing is left of it.
    fs::remove_file(folder.join("game.two.toml")).unwrap();
    fs::create_dir(folder.join("game.two.toml")).unwrap();
    let taken = report(&mut other, json!({}));
    assert_eq!((&taken["outcome"], &taken["recording"]), (&json!("won"), &Value::Null), "{taken}");
    assert!(line(&taken).contains("game.two.toml could not be written ("), "{taken}");
    let left = fs::read_dir(&folder).unwrap().flatten().map(|file| file.file_name());
    assert!(!left.into_iter().any(|name| name.to_string_lossy().ends_with(".making")));
    if won["png"].is_null() {
        assert!(line(&won).contains("There is no still: E0201"), "{won}");
        println!("SKIPPED the still: this machine has no graphics adapter (E0201)");
        return;
    }
    let still = fs::read(won["still"].as_str().unwrap()).unwrap();
    assert_eq!(still, common::unbase64(won["png"].as_str().unwrap()));
    let (wide, high, _) = common::decode(&still);
    assert!(wide.max(high) <= 480, "{wide} by {high}");
}

/// What an MCP client is given: text that is read at a glance, and the picture as one.
#[test]
fn over_mcp_the_answer_is_small_text_with_the_picture_beside_it() {
    let session = Session::from_files(Path::new("game.toml"), walk(TABLE, "", WALK, &walks("1"))).unwrap();
    let mut server = Server::new(session, Dialect::Mcp, Trust::Read);
    let reply = ask(&mut server, "tools/call", json!({"name": "game_playtest", "arguments": {}}));
    let content = reply["result"]["content"].as_array().unwrap();
    let text = content[0]["text"].as_str().unwrap();
    let answer: Value = serde_json::from_str(text).unwrap();
    assert_eq!((&answer["outcome"], &answer["png"]), (&json!("won"), &Value::Null), "{text}");
    assert!(text.len() < 1_024, "{} bytes for a game that is won: {text}", text.len());
    if line(&answer).contains("There is no still: E0201") {
        println!("SKIPPED the still: this machine has no graphics adapter (E0201)");
        return;
    }
    assert_eq!((&content[1]["type"], &content[1]["mimeType"]), (&json!("image"), &json!("image/png")));
}

/// The table and the pilot of the reference's page, word for word, in a game made for them:
/// a title, and a walk with a wall to jump over. With the wall made too high it is stuck there.
#[test]
fn the_pilot_the_reference_starts_from_plays_a_game_to_its_win() {
    let page = frost_remote::reference::read("playtest").unwrap();
    let block = |kind: &str| page.split(&format!("```{kind}\n")).nth(1).unwrap().split("```").next().unwrap();
    let project = format!(
        "scene = 'title.toml'\nscenes = ['level.toml']\nscripts = ['main.luau']\n[components]\nGame = {{ mode = 'play', level = 0, score = 0 }}\n[input]\nactions = ['start', 'move_x', 'jump']\n[input.keys]\nstart = 'Enter'\njump = 'Space'\nmove_x = {{ negative = 'Left', positive = 'Right' }}\n{}",
        block("toml")
    );
    let wall = |high: u32| {
        let game = r#"
function step()
    if scene.name() == "title.toml" then
        if input.just_pressed("start") then scene.load("level.toml") end
        return
    end
    local hero = find("hero")
    local x, y = get(hero, "Transform", "x"), get(hero, "Transform", "y")
    state.up = if y > 0 then state.up - 0.5 elseif input.held("jump") then 4 else 0
    y = math.max(0, y + state.up)
    local on = x + input.get("move_x")
    if y >= HIGH or on <= 40 or on >= 50 then x = on end
    set(hero, "Transform", "x", x)
    set(hero, "Transform", "y", y)
    if x >= 80 then set(find("game"), "Game", "mode", "won") end
end
"#;
        let files = [
            ("game.toml", project.clone()),
            ("title.toml", "[game]\nGame = {}\n".to_owned()),
            ("level.toml", "[game]\nGame = { level = 1 }\n[hero]\nTransform = { x = 20 }\n".to_owned()),
            ("main.luau", game.replace("HIGH", &high.to_string())),
            ("pilot.luau", block("lua").to_owned()),
        ];
        let files = files.into_iter().map(|(name, text)| (name.to_owned(), text.into_bytes())).collect();
        report(&mut served(files), json!({}))
    };
    let won = wall(12);
    assert!(
        line(&won).starts_with("won at step ")
            && line(&won).ends_with("Game.mode is won. pilot.luau played it."),
        "{won}"
    );
    let stuck = wall(20);
    assert_eq!((&stuck["outcome"], &stuck["progress"][0]["now"]), (&json!("stuck"), &json!(1)), "{stuck}");
}

#[test]
fn what_a_pilot_prints_is_in_the_answer_with_its_line_the_last_five() {
    let pilot = "local seen = 0\nfunction step()\n    seen += 1\n    print(\"step\", seen)\n    input.hold(\"move_x\")\nend\n";
    let won = report(&mut served(walk(TABLE, "", WALK, pilot)), json!({}));
    let printed = won["printed"].as_array().unwrap();
    assert_eq!(printed.len(), 5, "{won}");
    assert_eq!(printed[4], json!({"step": 10, "file": "pilot.luau", "line": 4, "text": "step\t10"}));
}

/// An answer that holds back nothing a person would be misled by.
#[test]
fn an_action_no_person_can_give_and_a_number_set_here_are_said() {
    let mut server = served(walk(TABLE, "", WALK, &walks("1)\n    input.hold(\"dive\"")));
    let won = report(&mut server, json!({}));
    assert!(line(&won).contains("It held dive, which no input a person has reaches"), "{won}");
    assert_eq!(items(&won, "action")[0]["recorded"], true, "{won}");
    ask(&mut server, "tuning.set", json!({"name": "speed", "value": 2}));
    let faster = report(&mut server, json!({}));
    assert_eq!(faster["step"], 5, "{faster}");
    assert!(line(&faster).contains("give frost run --set speed=2 to play it again"), "{faster}");
}

/// What an agent reads of any play: 4 KB at most, and what is left out is counted.
#[test]
fn the_answer_is_at_most_4096_bytes_whatever_the_play_met() {
    let noisy = WALK.replace("local hero", "state[\"key\" .. (state.at or 0)] = string.rep(\"long \", 400)\n    state.at = (state.at or 0) + 3\n    local hero");
    let pilot = "function step()\n    print(string.rep(\"a pilot says much \", 100))\n    input.hold(\"move_x\")\nend\n";
    let mut server = served(walk(TABLE, "", &noisy, pilot));
    let goals: Vec<Value> =
        (0..8).map(|at| json!({"state": format!("{}{at}", "never".repeat(30)), "value": 1})).collect();
    let mut answer = report(&mut server, json!({"goals": goals, "budget": 1}));
    answer.as_object_mut().unwrap().remove("png");
    let bytes = answer.to_string().len();
    assert!(bytes <= 4_096, "{bytes} bytes: {answer}");
    assert!(line(&answer).ends_with(" more rows than fit in this answer are left out."), "{answer}");
    assert_eq!(answer["changed"][4]["what"], "Game.mode", "the last change is the last to go: {answer}");
    let twice = [goals.clone(), goals].concat();
    assert_eq!(call(&mut server, json!({"goals": twice}))["error"]["data"]["code"], "E0413");
    // Of characters an answer takes six bytes for, in every name and every sentence.
    let bells = WALK.replace(
        "local hero",
        "for at = 1, 8 do state[string.rep(\"\\7\", 90) .. at] = string.rep(\"\\7\", 99) end\n    local hero",
    );
    let bell = "\\u0007".repeat(90);
    let reads: Vec<String> = (1..=8).map(|at| format!("{{ state = \"{bell}{at}\" }}")).collect();
    let table = TABLE.replace("{ field = 'Game.gold' }", &reads.join(", "));
    let mut answer = report(&mut served(walk(&table, "", &bells, &walks("0"))), json!({}));
    answer.as_object_mut().unwrap().remove("png");
    let bytes = answer.to_string().len();
    assert!(bytes <= 4_096 && answer["outcome"] == "stuck", "{bytes} bytes: {answer}");
}

/// What a pilot asks leaves nothing in the game, whose own physics answers it: the play is
/// the one of a pilot that holds the same and asks nothing.
#[test]
fn a_pilot_that_asks_the_physics_plays_the_same_game() {
    let play = |asks: &str| {
        let project = "scene = 's.toml'\nscripts = ['main.luau']\n[physics]\n[input]\nactions = ['push']\n[input.keys]\npush = 'Space'\n[playtest]\nwin = { state = 'steps', value = 150 }\npilot = 'pilot.luau'\n";
        let scene = "[floor]\nTransform = { y = -100 }\nCollider = { w = 900, h = 20 }\n[crate]\nTransform = {}\nBody = {}\nCollider = {}\n[ball]\nTransform = { x = 9, y = 60 }\nBody = {}\nCollider = { shape = 'circle', bounce = 0.8 }\n";
        let game = "state.steps = 0\nfunction step()\n    state.steps += 1\n    local crate = find('crate')\n    if input.just_pressed('push') then physics.impulse(crate, 0, 200 * physics.mass(crate)) end\nend\n";
        let pilot = format!(
            "local step_now = 0\nfunction step()\n    step_now += 1\n    input.hold('push', step_now % 40 == 0)\n    if step_now == 1 then return end\n    local crate = find('crate')\n    local x, y = get(crate, 'Transform', 'x'), get(crate, 'Transform', 'y')\n{asks}end\n"
        );
        let files = [
            ("game.toml", project.to_owned()),
            ("s.toml", scene.to_owned()),
            ("main.luau", game.to_owned()),
            ("pilot.luau", pilot),
        ];
        let files = files.into_iter().map(|(name, text)| (name.to_owned(), text.into_bytes())).collect();
        report(&mut served(files), json!({}))
    };
    let asks = "    assert(physics.raycast(x, y, 0, -1, 900, nil, crate))\n    assert(#physics.overlap(x, y, 16, 16) > 0)\n    assert(physics.cast(x, y, 8, 8, 0, -900, nil, crate))\n    assert(physics.mass(crate) > 0)\n    assert(placed(crate) == x)\n";
    let (asked, silent) = (play(asks), play(""));
    assert_eq!((&asked["outcome"], &asked["step"]), (&json!("won"), &json!(150)), "{asked}");
    assert_eq!(asked["checksum"], silent["checksum"]);
}

// A game with none ---------------------------------------------------------------------------

/// A sound of `samples` moments at 8,000 a second, every sample at its loudest.
fn loud_wav(samples: u32) -> Vec<u8> {
    let mut file = b"RIFF".to_vec();
    file.extend((36 + samples).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(8000u32.to_le_bytes());
    file.extend(8000u32.to_le_bytes());
    file.extend(b"\x01\0\x08\0data");
    file.extend(samples.to_le_bytes());
    file.extend(vec![255; samples as usize]);
    file
}

/// `jump` bound to Space and `wave` to nothing (the recording holds it from step 3); the
/// script fails at step 5 and plays two loud sounds at once at step 7 when `loud`; it
/// is `won` once jump has been held.
fn plain(loud: bool, recording: &str) -> Server {
    let project = format!(
        "scene = 's.toml'\nscripts = ['play.luau']\nsounds = ['a.wav']\n[input]\nactions = ['jump', 'wave']\n{recording}[input.keys]\njump = ['Space']\n"
    );
    let script = format!(
        "function step(dt)\n  state.n = (state.n or 0) + 1\n  if state.n == 5 then error('boom') end\n  if {loud} and state.n == 7 then sound.play('a.wav') sound.play('a.wav') end\n  if input.get('jump') > 0 then state.won = true end\nend\n"
    );
    served(vec![
        ("game.toml".to_owned(), project.into_bytes()),
        ("s.toml".to_owned(), Vec::new()),
        ("play.luau".to_owned(), script.into_bytes()),
        ("a.wav".to_owned(), loud_wav(80)),
    ])
}

const RECORDING: &str = "recording = [{ steps = 2 }, { steps = 10, wave = 1 }]\n";

#[test]
fn a_play_reports_its_failed_step_its_loud_sound_and_the_action_no_input_reaches() {
    let report = report(&mut plain(true, RECORDING), json!({}));
    // Nothing says whether it was won, and the answer says how to have that said.
    assert_eq!((&report["outcome"], &report["step"]), (&Value::Null, &json!(12)), "{report}");
    assert!(line(&report).contains("has no `[playtest]`"), "{report}");
    assert!(report["next"][0]["why"].as_str().unwrap().contains("pilot = \"pilot.luau\""), "{report}");
    assert_eq!(report["next"][1]["args"], json!({"name": "playtest"}));
    assert_eq!((&report["recording"], &report["png"]), (&Value::Null, &Value::Null), "nothing is kept");
    assert_eq!(report["failed"], 1, "the failing step is counted and the play goes on");
    let failed = items(&report, "failed");
    assert_eq!(failed.len(), 1, "{report}");
    assert_eq!(
        (failed[0]["step"].clone(), failed[0]["file"].clone(), failed[0]["line"].clone()),
        (json!(5), json!("play.luau"), json!(3))
    );
    assert!(failed[0]["said"].as_str().unwrap().contains("boom"), "{report}");
    assert_eq!(
        failed[0]["next"],
        json!({"tool": "game_seek", "args": {"step": 4}, "why": failed[0]["next"]["why"]})
    );
    let sound = items(&report, "sound");
    assert_eq!((sound[0]["what"].clone(), sound[0]["step"].clone()), (json!("over"), json!(7)), "{report}");
    assert!(sound[0]["said"].as_str().unwrap().starts_with("W0438"), "{report}");
    let action = items(&report, "action");
    assert_eq!(action.len(), 1, "jump is bound: {report}");
    assert_eq!(
        (action[0]["action"].clone(), action[0]["recorded"].clone(), action[0]["step"].clone()),
        (json!("wave"), json!(true), json!(3))
    );
    assert!(
        action[0]["next"]["tool"].is_null()
            && action[0]["next"]["why"].as_str().unwrap().contains("[input.keys]")
    );
}

#[test]
fn a_game_with_sounds_that_makes_none_is_silent_and_a_quiet_good_one_reports_no_sound() {
    let report = report(&mut plain(false, RECORDING), json!({"steps": 4}));
    assert_eq!((report["step"].clone(), report["failed"].clone()), (json!(4), json!(0)), "{report}");
    let sound = items(&report, "sound");
    assert_eq!((sound[0]["what"].clone(), sound[0]["step"].clone()), (json!("silent"), json!(4)), "{report}");
    assert_eq!(items(&report, "failed"), Vec::<&Value>::new());
}

#[test]
fn a_goal_the_recording_misses_is_searched_for_and_one_no_try_reaches_is_reported() {
    let goals = json!([{"state": "won", "value": true}, {"state": "n", "op": ">", "value": 1000}]);
    let report = report(&mut plain(false, RECORDING), json!({"steps": 4, "goals": goals, "budget": 3}));
    let found = report["goals"].as_array().unwrap();
    assert_eq!(
        (found[0]["reached"].clone(), found[0]["by"].clone()),
        (json!(true), json!("search")),
        "{report}"
    );
    assert_eq!(found[0]["inputs"], json!([{"steps": 3, "jump": 1}]));
    assert_eq!(found[1]["reached"], false);
    let unreached = items(&report, "goal");
    assert_eq!(unreached.len(), 1, "{report}");
    assert_eq!(
        (unreached[0]["tried"].clone(), unreached[0]["at_end"].clone()),
        (json!(3), json!(4)),
        "{report}"
    );
    assert_eq!(unreached[0]["next"]["tool"], "game_try");
    // Reached on the recording itself, the goal says so and searches nothing.
    let held = goals_of(
        &mut plain(false, "recording = [{ steps = 3, jump = 1 }]\n"),
        json!([{"state": "won", "value": true}]),
    );
    assert_eq!((held[0]["by"].clone(), held[0]["step"].clone()), (json!("recording"), json!(1)));
}

fn goals_of(server: &mut Server, goals: Value) -> Vec<Value> {
    report(server, json!({"goals": goals}))["goals"].as_array().unwrap().clone()
}

#[test]
fn a_goal_naming_what_the_game_has_not_and_a_budget_out_of_range_are_refused() {
    let mut server = plain(false, RECORDING);
    let refused = call(&mut server, json!({"goals": [{"scene": "nowhere"}]}));
    assert_eq!(refused["error"]["data"]["code"], "E0423", "{refused}");
    let refused = call(&mut server, json!({"budget": 0}));
    assert_eq!(refused["error"]["data"]["code"], "E0413", "{refused}");
}
