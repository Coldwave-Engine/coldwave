//! `frost mcp --join`: agents acting on the game an editor's session plays, as real
//! processes: the editor's `frost serve --port 0 --stdio`, and two agents' MCP servers.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d/game.toml")
}

fn frost(args: &[&str]) -> Child {
    Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// One end of a line protocol: a request out, its reply in.
struct Talk {
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    sent: u64,
}

impl Talk {
    fn of(child: &mut Child) -> Self {
        Self {
            input: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()),
            sent: 0,
        }
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.sent += 1;
        let request = json!({"jsonrpc": "2.0", "id": self.sent, "method": method, "params": params});
        writeln!(self.input, "{request}").unwrap();
        let mut reply = String::new();
        self.output.read_line(&mut reply).unwrap();
        let reply: Value = serde_json::from_str(&reply).unwrap_or_else(|_| panic!("not JSON: {reply}"));
        assert_eq!(reply["id"], self.sent, "{reply}");
        reply
    }

    /// An MCP tool's answer: its structured content, and whether it is an error.
    fn tool(&mut self, name: &str, arguments: Value) -> (Value, bool) {
        let reply = self.ask("tools/call", json!({"name": name, "arguments": arguments}));
        let result = &reply["result"];
        (result["structuredContent"].clone(), result["isError"] == true)
    }

    fn initialize(&mut self, name: &str) {
        let params = json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": name, "version": "1"}});
        assert!(self.ask("initialize", params)["result"]["serverInfo"].is_object());
    }
}

fn set(x: f32) -> Value {
    json!({"entity": "platform", "component": "Transform", "field": "x", "value": x})
}

fn platform_x() -> Value {
    json!({"entity": "platform", "component": "Transform", "field": "x"})
}

#[test]
fn two_agents_joined_to_an_editor_s_session_act_on_its_one_game_under_their_names() {
    // The editor: the protocol on its streams, the port beside them.
    let mut editor = frost(&["serve", fixture().to_str().unwrap(), "--port", "0", "--stdio"]);
    let mut said = String::new();
    BufReader::new(editor.stderr.take().unwrap()).read_line(&mut said).unwrap();
    let words: Vec<&str> = said.split_whitespace().collect();
    let (address, token) = (words[2], words[4]);
    let folder =
        std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("frost_join_{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let token_file = folder.join("token");
    fs::write(&token_file, format!("{token}\n")).unwrap();
    let token_file = token_file.to_str().unwrap();
    let mut session = Talk::of(&mut editor);
    assert!(session.ask("session.hello", json!({"who": "Ana", "kind": "person"}))["result"]["hand"] == 1);
    session.ask("blame.on", json!({"on": true}));

    // The same tools as a game of its own, named by the client's initialize.
    let mut claude = frost(&["mcp", "--join", address, "--token-file", token_file]);
    let mut agent = Talk::of(&mut claude);
    agent.initialize("Claude");
    let mut own = frost(&["mcp", fixture().to_str().unwrap()]);
    let mut alone = Talk::of(&mut own);
    alone.initialize("Claude");
    assert_eq!(agent.ask("tools/list", json!({}))["result"], alone.ask("tools/list", json!({}))["result"]);
    // A refusal is the same refusal.
    let nobody = json!({"entity": "nobody", "component": "Transform", "field": "x"});
    assert_eq!(agent.tool("world_get", nobody.clone()), alone.tool("world_get", nobody));
    drop(alone);
    own.wait().unwrap();

    // What the agent writes is in the game the editor shows, and names the agent.
    let (_, failed) = agent.tool("world_set", set(300.0));
    assert!(!failed);
    let shown = session.ask("world.get", json!({"entity": "platform", "component": "Transform"}));
    assert_eq!(shown["result"]["components"]["Transform"]["x"], 300.0, "{shown}");
    let writer = session.ask("blame.value", platform_x())["result"]["writer"].clone();
    assert_eq!(
        (&writer["who"], &writer["agent"], &writer["hand"]),
        (&json!("Claude"), &json!(true), &json!(2))
    );

    // A second agent at once, named on its command line: one game, two hands.
    let mut codex =
        frost(&["mcp", "--join", address, "--token-file", token_file, "--who", "Codex", "--tag", "chat 2"]);
    let mut second = Talk::of(&mut codex);
    second.initialize("some-client");
    second.tool("game_step", json!({"steps": 4}));
    let (info, _) = agent.tool("game_info", json!({}));
    assert_eq!(info["step"], 4, "the steps the other agent took are this one's too");
    second.tool("world_set", set(320.0));
    let writer = session.ask("blame.value", platform_x())["result"]["writer"].clone();
    assert_eq!(writer["who"], "Codex", "--who names the hand, not the client's name");
    let hands = session.ask("session.hands", json!({}))["result"]["hands"].clone();
    let names: Vec<&str> =
        hands.as_array().unwrap().iter().map(|hand| hand["who"].as_str().unwrap()).collect();
    assert_eq!(names, ["Ana", "Claude", "Codex"]);
    assert_eq!(hands[2]["tag"], "chat 2", "the editor's name for the task is kept with the hand");

    // An agent the editor started to plan reads the game and changes nothing in it, and
    // only the editor, on the session's streams, lets it.
    let mut planner =
        frost(&["mcp", "--join", address, "--token-file", token_file, "--who", "Planner", "--mode", "plan"]);
    let mut third = Talk::of(&mut planner);
    third.initialize("some-client");
    let (info, failed) = third.tool("game_info", json!({}));
    assert_eq!((&info["step"], failed), (&json!(4), false));
    let reply = third.ask("tools/call", json!({"name": "game_step", "arguments": {"steps": 1}}));
    let said = reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned();
    assert!(said.starts_with("E0447: game.step with steps 1 is refused: this hand is planning"), "{reply}");
    let (_, failed) = third.tool("session_mode", json!({"hand": 4, "mode": "free"}));
    assert!(failed, "a hand does not lift its own mode");
    assert_eq!(agent.tool("game_info", json!({})).0["step"], 4);
    let lifted = session.ask("session.mode", json!({"hand": 4, "mode": "trial"}));
    assert_eq!(lifted["result"], json!({"hand": 4, "who": "Planner", "mode": "trial"}), "{lifted}");
    let (_, failed) = third.tool("world_set", set(330.0));
    assert!(!failed);
    let hands = session.ask("session.hands", json!({}))["result"]["hands"].clone();
    assert_eq!(
        (&hands[3]["who"], &hands[3]["mode"], &hands[1]["mode"]),
        (&json!("Planner"), &json!("trial"), &json!("free"))
    );

    // The editor closes the session: each agent's server says so and exits.
    drop(session);
    assert_eq!(editor.wait().unwrap().code(), Some(0));
    for mut child in [claude, codex, planner] {
        let status = child.wait().unwrap();
        let mut errors = String::new();
        child.stderr.take().unwrap().read_to_string(&mut errors).unwrap();
        assert_eq!(status.code(), Some(2), "{errors}");
        assert!(errors.contains("E0522: the game this agent joined has ended"), "{errors}");
    }
    drop((agent, second, third));
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_session_that_is_not_there_or_a_wrong_token_is_said_in_one_sentence() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_join_wrong_{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let token = folder.join("token");
    fs::write(&token, "0123").unwrap();
    let run = |address: &str, token: &Path| {
        let output = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["mcp", "--join", address, "--token-file", token.to_str().unwrap()])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        (output.status.code(), String::from_utf8(output.stderr).unwrap())
    };
    // A port nobody listens on. Port 1 is outside the range the system hands out for
    // port 0; a port bound and let go is the next one another test's `--port 0` is
    // given, and then something answers.
    let (code, errors) = run("127.0.0.1:1", &token);
    assert_ne!(code, Some(0));
    assert!(
        errors.contains("E0521: cannot join the session at") && errors.contains("no session answers"),
        "{errors}"
    );
    let (_, errors) = run("127.0.0.1:1", &folder.join("missing"));
    assert!(errors.contains("cannot read the token file"), "{errors}");

    let mut editor = frost(&["serve", fixture().to_str().unwrap(), "--port", "0", "--stdio"]);
    let mut said = String::new();
    BufReader::new(editor.stderr.take().unwrap()).read_line(&mut said).unwrap();
    let address = said.split_whitespace().nth(2).unwrap().to_owned();
    let (_, errors) = run(&address, &token);
    assert!(errors.contains("refused the token"), "{errors}");
    drop(editor.stdin.take());
    editor.wait().unwrap();
    fs::remove_dir_all(&folder).unwrap();
}

/// Starts the editor's session with a join file and waits for the file: the port it
/// listens on, and the child.
fn editor_with(file: &Path) -> (Child, String) {
    let mut editor = frost(&["serve", fixture().to_str().unwrap(), "--join-file", file.to_str().unwrap()]);
    let mut said = String::new();
    BufReader::new(editor.stderr.take().unwrap()).read_line(&mut said).unwrap();
    let address = said.split_whitespace().nth(2).unwrap().to_owned();
    (editor, address)
}

#[test]
fn an_agent_with_one_unchanged_argument_list_joins_each_start_of_the_game() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_join_file_{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join("session.json");
    let arguments = ["mcp", "--join-file", file.to_str().unwrap()];
    let mut ports = Vec::new();
    for start in 0..2 {
        let (mut editor, address) = editor_with(&file);
        let written: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(written["address"], address.as_str(), "start {start}: {written}");
        assert!(written["token"].as_str().is_some_and(|token| token.len() == 32), "{written}");
        assert!(written["game"].as_str().unwrap().ends_with("fixtures/2d/game.toml"), "{written}");
        assert!(written["engine"].is_string() && written["pid"].is_u64(), "{written}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&file).unwrap().permissions().mode() & 0o777,
                0o600,
                "for this user alone"
            );
        }
        ports.push(address);

        // The same arguments every time; the game the agent acts on is the editor's.
        let mut agent_child = frost(&arguments);
        let mut agent = Talk::of(&mut agent_child);
        agent.initialize("Claude");
        let (stepped, _) = agent.tool("game_step", json!({"steps": 3}));
        assert_eq!(stepped["step"], 3, "start {start}: {stepped}");
        let mut session = Talk::of(&mut editor);
        assert_eq!(session.ask("game.info", json!({}))["result"]["step"], 3);

        // The editor closes the game: the file goes with it, and the agent is told.
        drop(session);
        assert_eq!(editor.wait().unwrap().code(), Some(0));
        assert!(!file.exists(), "start {start}: the file outlived its session");
        assert_eq!(agent_child.wait().unwrap().code(), Some(2));
        drop(agent);
    }
    assert_ne!(ports[0], ports[1], "each start listens where it can, and the file says where");

    // A file a session left behind when it was killed is said to be stale, in words.
    fs::write(&file, r#"{"address": "127.0.0.1:1", "token": "00000000000000000000000000000000"}"#).unwrap();
    let output =
        Command::new(env!("CARGO_BIN_EXE_frost")).args(arguments).stdin(Stdio::null()).output().unwrap();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{errors}");
    assert!(
        errors.contains("E0521")
            && errors.contains("the session that wrote it is gone")
            && errors.contains("Start the game again"),
        "{errors}"
    );
    fs::write(&file, "not a session").unwrap();
    let output =
        Command::new(env!("CARGO_BIN_EXE_frost")).args(arguments).stdin(Stdio::null()).output().unwrap();
    assert!(String::from_utf8_lossy(&output.stderr).contains("is not a file `frost serve --join-file` wrote"));
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn an_agent_that_joins_by_the_read_only_file_changes_nothing_until_the_editor_lets_it() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_join_read_{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let (file, reading) = (folder.join("session.json"), folder.join("plans.json"));
    let mut editor = frost(&[
        "serve",
        fixture().to_str().unwrap(),
        "--join-file",
        file.to_str().unwrap(),
        "--read-join-file",
        reading.to_str().unwrap(),
    ]);
    let mut said = String::new();
    BufReader::new(editor.stderr.take().unwrap()).read_line(&mut said).unwrap();
    let read = |path: &Path| -> Value { serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap() };
    let (both, only) = (read(&file), read(&reading));
    assert_eq!((&both["read_only"], &only["read_only"]), (&json!(false), &json!(true)), "{both} {only}");
    assert_eq!(both["read_token"], only["token"], "the editor's file has both");
    assert_ne!(both["token"], only["token"]);
    assert!(only.get("read_token").is_none(), "{only}");
    assert_eq!(both["address"], only["address"]);

    // No --mode, and a name of its own: the token is what holds it.
    let mut planner = frost(&["mcp", "--join-file", reading.to_str().unwrap(), "--who", "Planner"]);
    let mut agent = Talk::of(&mut planner);
    agent.initialize("some-client");
    assert!(!agent.tool("game_info", json!({})).1);
    let reply = agent.ask("tools/call", json!({"name": "game_step", "arguments": {"steps": 1}}));
    let text = reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned();
    assert!(text.starts_with("E0447: game.step with steps 1 is refused: this hand is planning"), "{reply}");
    assert!(agent.tool("world_set", set(300.0)).1);

    let mut session = Talk::of(&mut editor);
    let lifted = session.ask("session.mode", json!({"hand": 1, "mode": "trial"}));
    assert_eq!(lifted["result"], json!({"hand": 1, "who": "Planner", "mode": "trial"}), "{lifted}");
    let (_, failed) = agent.tool("world_set", set(300.0));
    assert!(!failed, "let by the editor, the same connection writes");
    let shown = session.ask("world.get", json!({"entity": "platform", "component": "Transform"}));
    assert_eq!(shown["result"]["components"]["Transform"]["x"], 300.0, "{shown}");

    drop(session);
    assert_eq!(editor.wait().unwrap().code(), Some(0));
    assert!(!file.exists() && !reading.exists(), "both files go with the session");
    assert_eq!(planner.wait().unwrap().code(), Some(2));
    drop(agent);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn an_agent_joined_by_its_hand_s_file_is_held_by_the_editor_s_mode_on_every_connection() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_join_hand_{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join("session.json");
    let (mut editor, _) = editor_with(&file);
    let mut session = Talk::of(&mut editor);
    let given = session.ask("session.token", json!({"tag": "chat 1"}));
    let given = &given["result"];
    assert_eq!(
        (&given["tag"], &given["hand"], &given["mode"]),
        (&json!("chat 1"), &json!(1), &json!("free"))
    );
    let hand_file = PathBuf::from(given["file"].as_str().unwrap_or_else(|| panic!("no file: {given}")));
    assert_eq!(hand_file, folder.join("session.json.hand1"));
    let read = |path: &Path| -> Value { serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap() };
    let (own, hand) = (read(&file), read(&hand_file));
    assert_eq!((&hand["address"], &hand["game"], &hand["pid"]), (&own["address"], &own["game"], &own["pid"]));
    assert_ne!(hand["token"], own["token"], "a hand never holds the session's token");
    assert!(hand.get("read_token").is_none(), "{hand}");

    // The agent's arguments name its hand's file, and it writes while the editor lets it.
    let arguments = ["mcp", "--join-file", hand_file.to_str().unwrap(), "--who", "Claude"];
    let mut first = frost(&arguments);
    let mut agent = Talk::of(&mut first);
    agent.initialize("some-client");
    assert!(!agent.tool("world_set", set(300.0)).1, "free, it writes");

    // Demoted: its open connection is refused on its next call, in the planning sentence...
    let demoted = session.ask("session.mode", json!({"hand": 1, "mode": "plan"}));
    assert_eq!(demoted["result"], json!({"hand": 1, "who": "Claude", "mode": "plan"}), "{demoted}");
    let reply = agent.ask("tools/call", json!({"name": "world_set", "arguments": set(310.0)}));
    let text = reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned();
    assert!(text.starts_with("E0447: world.set with entity \"platform\""), "{reply}");
    assert!(text.contains("this hand is planning: it reads and does not change the game"), "{text}");
    assert!(!agent.tool("game_info", json!({})).1, "it still reads");

    // ...and so is the same agent started again, under another name and asking to be
    // free, with the token it read before it was demoted.
    let again = ["mcp", "--join-file", hand_file.to_str().unwrap(), "--who", "Other", "--mode", "free"];
    let mut second = frost(&again);
    let mut back = Talk::of(&mut second);
    back.initialize("another-client");
    assert!(back.tool("world_set", set(320.0)).1, "a new connection by its token is refused too");
    assert!(back.tool("game_step", json!({"steps": 1})).1);
    let shown = session.ask("world.get", json!({"entity": "platform", "component": "Transform"}));
    assert_eq!(shown["result"]["components"]["Transform"]["x"], 300.0, "{shown}");

    // Let again by the editor, both write.
    session.ask("session.mode", json!({"hand": 1, "mode": "free"}));
    assert!(!agent.tool("world_set", set(330.0)).1);
    assert!(!back.tool("world_set", set(340.0)).1);
    let hands = session.ask("session.hands", json!({}))["result"]["hands"].clone();
    assert_eq!(hands.as_array().map(Vec::len), Some(1), "one hand, whatever its connections said: {hands}");

    drop(session);
    assert_eq!(editor.wait().unwrap().code(), Some(0));
    assert!(!file.exists() && !hand_file.exists(), "both files go with the session");
    for mut joined in [first, second] {
        assert_eq!(joined.wait().unwrap().code(), Some(2));
    }
    drop((agent, back));
    fs::remove_dir_all(&folder).unwrap();
}
