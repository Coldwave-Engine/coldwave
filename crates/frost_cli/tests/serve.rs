//! `frost serve`, `frost mcp` and `frost protocol` as real processes.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use frost_platform::slashed;
use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture() -> PathBuf {
    root().join("fixtures/2d/game.toml")
}

fn frost(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_frost"));
    command.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    command
}

/// Runs a server on standard streams, sends the lines, closes input and returns each
/// reply with the exit code.
fn converse(verb: &str, lines: &[&str]) -> (Vec<Value>, Option<i32>) {
    let mut child = frost(&[verb, fixture().to_str().unwrap()]).spawn().unwrap();
    child.stdin.take().unwrap().write_all((lines.join("\n") + "\n").as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let replies =
        text.lines().map(|line| serde_json::from_str(line).expect("only protocol lines on stdout")).collect();
    (replies, output.status.code())
}

#[test]
fn protocol_prints_the_checked_in_surface_and_describes_one_command() {
    let listed = frost(&["protocol"]).output().unwrap();
    let snap = fs::read_to_string(root().join("protocol.snap")).unwrap();
    assert_eq!(String::from_utf8(listed.stdout).unwrap(), snap);

    let one = String::from_utf8(frost(&["protocol", "input.set"]).output().unwrap().stdout).unwrap();
    assert!(
        one.starts_with("input.set {player?: integer, action?: text, value?: number, actions?: record}"),
        "{one}"
    );
    assert!(
        one.contains("\nParameters:\n  player?    integer   The player, counting from 0. Left out: 0.\n"),
        "{one}"
    );

    let unknown = frost(&["protocol", "game.fly"]).output().unwrap();
    assert_eq!(unknown.status.code(), Some(2));
    let errors = String::from_utf8(unknown.stderr).unwrap();
    assert!(errors.starts_with("frost protocol: E0501: there is no command named `game.fly`."), "{errors}");
}

/// The pipelining rule of the protocol reference: requests that come to less than
/// 4 KB may all be written before one reply is read.
#[test]
fn requests_written_ahead_of_their_replies_are_answered_in_order() {
    let lines: Vec<String> = (1..=60)
        .map(|id| format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"game.step","params":{{}}}}"#))
        .collect();
    assert!(lines.iter().map(|line| line.len() + 1).sum::<usize>() < 4096);
    let (replies, code) = converse("serve", &lines.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(code, Some(0));
    assert_eq!(replies.len(), 60);
    for (at, reply) in replies.iter().enumerate() {
        assert_eq!(
            (reply["id"].as_u64(), reply["result"]["step"].as_u64()),
            (Some(at as u64 + 1), Some(at as u64 + 1))
        );
    }
}

#[test]
fn serve_answers_on_standard_streams_and_ends_when_input_ends() {
    let (replies, code) = converse(
        "serve",
        &[
            r#"{"jsonrpc":"2.0","id":1,"method":"game.info"}"#,
            "not json",
            r#"{"jsonrpc":"2.0","id":2,"method":"input.set","params":{"player":0,"action":"move_x","value":1}}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"game.step","params":{"steps":60}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"world.get","params":{"entity":"player","component":"Transform"}}"#,
        ],
    );
    assert_eq!(code, Some(0));
    assert_eq!(replies.len(), 5);
    assert_eq!(replies[0]["result"]["step"], 0);
    assert_eq!(replies[1]["error"]["code"], -32700);
    assert_eq!(replies[3]["result"]["step"], 60);
    assert!(replies[4]["result"]["components"]["Transform"]["x"].as_f64().unwrap() > 300.0, "{}", replies[4]);
}

#[test]
fn a_script_s_print_goes_to_standard_error_and_never_into_the_protocol() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("serve_print");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("game.toml"), "scene = \"scene.toml\"\nscripts = [\"loud.luau\"]\n").unwrap();
    fs::write(folder.join("scene.toml"), "").unwrap();
    fs::write(
        folder.join("loud.luau"),
        "print(\"loading\")\nfunction step(dt)\n  print(\"step\", 1.5, true)\nend\n",
    )
    .unwrap();

    let mut child = frost(&["serve", folder.join("game.toml").to_str().unwrap()]).spawn().unwrap();
    let request = r#"{"jsonrpc":"2.0","id":1,"method":"game.step","params":{"steps":2}}"#;
    child.stdin.take().unwrap().write_all(format!("{request}\n").as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    let out = String::from_utf8(output.stdout).unwrap();
    assert_eq!(out.lines().count(), 1, "one request, one line: {out}");
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap()["result"]["step"], 2);
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "loading\nstep\t1.5\ttrue\nstep\t1.5\ttrue\n");
}

#[test]
fn mcp_answers_discovery_the_tool_list_and_a_call() {
    let meta = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}"#;
    let (replies, code) = converse(
        "mcp",
        &[
            &format!(r#"{{"jsonrpc":"2.0","id":1,"method":"server/discover","params":{{{meta}}}}}"#),
            &format!(r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{{{meta}}}}}"#),
            &format!(
                r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"game_step","arguments":{{"steps":3}},{meta}}}}}"#
            ),
        ],
    );
    assert_eq!(code, Some(0));
    assert_eq!(replies[0]["result"]["supportedVersions"][0], "2026-07-28");
    // The core of the loop is listed first (`tools_more` lists more): counted from it, not pinned.
    assert_eq!(replies[1]["result"]["tools"].as_array().unwrap().len(), frost_remote::CORE.len());
    assert_eq!(replies[2]["result"]["structuredContent"]["step"], 3);
}

/// MCP's `doctor` is `frost doctor GAME.toml --json` for the game served: every check,
/// the game's among them, in 4 KB at most; with `why`, one check explained.
#[test]
fn mcp_doctor_answers_for_the_machine_and_the_game_in_4_kb() {
    let meta = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}"#;
    let (replies, code) = converse(
        "mcp",
        &[
            &format!(
                r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"doctor","arguments":{{}},{meta}}}}}"#
            ),
            &format!(
                r#"{{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{{"name":"doctor","arguments":{{"why":"mcp"}},{meta}}}}}"#
            ),
        ],
    );
    assert_eq!(code, Some(0));
    let answer = &replies[0]["result"];
    assert_eq!(answer["isError"], false, "{answer}");
    let text = answer["content"][0]["text"].as_str().unwrap();
    assert!(text.len() <= frost_remote::profiling::ANSWER_BYTES, "{} bytes", text.len());
    let checks = answer["structuredContent"]["checks"].as_array().unwrap();
    let named = |name: &str| {
        checks.iter().find(|check| check["name"] == name).unwrap_or_else(|| panic!("{name}: {answer}"))
    };
    assert_eq!(named("check")["status"], "ok", "the served game loads: {answer}");
    assert!(["ok", "fix", "warn", "skip"].contains(&named("gpu")["status"].as_str().unwrap()));
    let why = replies[1]["result"]["structuredContent"]["why"].as_str().unwrap();
    assert!(why.starts_with("mcp\n\n") && why.contains(".mcp.json"), "{why}");
}

#[test]
fn serve_with_a_port_listens_on_this_machine_only_and_prints_the_port() {
    let mut child = frost(&["serve", fixture().to_str().unwrap(), "--port", "0"]).spawn().unwrap();
    let mut first = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut first).unwrap();
    let (port, token) = first
        .trim()
        .strip_prefix("listening on 127.0.0.1:")
        .expect(&first)
        .split_once(" token ")
        .expect(&first);
    let (port, token): (u16, String) = (port.parse().unwrap(), token.to_owned());

    // Every connection gives the token first; one that does not is told so and closed.
    let ask = |request: &str| {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let hello = format!(r#"{{"jsonrpc":"2.0","id":0,"method":"auth","params":{{"token":"{token}"}}}}"#);
        stream.write_all(format!("{hello}\n{request}\n").as_bytes()).unwrap();
        let mut reader = BufReader::new(stream);
        let (mut greeted, mut reply) = (String::new(), String::new());
        reader.read_line(&mut greeted).unwrap();
        assert_eq!(greeted.trim(), r#"{"id":0,"jsonrpc":"2.0","result":{}}"#);
        reader.read_line(&mut reply).unwrap();
        serde_json::from_str::<Value>(&reply).unwrap()
    };
    let mut bare = TcpStream::connect(("127.0.0.1", port)).unwrap();
    bare.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"game.step\",\"params\":{\"steps\":7}}\n")
        .unwrap();
    let mut refusal = String::new();
    BufReader::new(bare).read_line(&mut refusal).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&refusal).unwrap()["error"]["data"]["code"], "E0424");
    assert_eq!(
        ask(r#"{"jsonrpc":"2.0","id":1,"method":"game.step","params":{"steps":7}}"#)["result"]["step"],
        7
    );
    assert_eq!(
        ask(r#"{"jsonrpc":"2.0","id":2,"method":"game.info"}"#)["result"]["step"],
        7,
        "a second client"
    );
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn a_server_that_cannot_start_says_why_and_exits_with_2() {
    let missing = root().join("fixtures/2d/gone.toml");
    let cases: [(&[&str], String); 4] = [
        (&["serve"], "frost serve: E0501: which game?".into()),
        (
            &["serve", "a.toml", "--host", "0.0.0.0"],
            "frost serve: E0501: `--host` is not an option here.".into(),
        ),
        (&["mcp", "a.toml", "--port", "1"], "frost mcp: E0501: `--port` is not an option here.".into()),
        (
            &["serve", missing.to_str().unwrap()],
            format!("frost serve: E0401: cannot read {}", slashed(&missing)),
        ),
    ];
    for (args, says) in cases {
        let output = frost(args).output().unwrap();
        let errors = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(errors.starts_with(&says), "{args:?}: {errors}");
        assert!(output.stdout.is_empty(), "nothing on standard output: {args:?}");
    }

    // A game that does not load: after the line for a person, the last line of standard
    // error is what `game.check` would return, for the program that started this one.
    for verb in ["serve", "mcp"] {
        let output = frost(&[verb, missing.to_str().unwrap()]).output().unwrap();
        let errors = String::from_utf8(output.stderr).unwrap();
        let report: Value = serde_json::from_str(errors.lines().last().unwrap()).unwrap();
        assert_eq!((report["errors"].as_u64(), report["warnings"].as_u64()), (Some(1), Some(0)), "{errors}");
        let problem = &report["problems"][0];
        assert_eq!((problem["severity"].as_str(), problem["code"].as_str()), (Some("error"), Some("E0401")));
        assert_eq!((problem["file"].as_str(), problem["line"].as_u64()), (Some("gone.toml"), None));
        assert!(
            errors.starts_with(&format!("frost {verb}: {}", problem["message"].as_str().unwrap())),
            "{errors}"
        );
    }
}

#[test]
fn serve_answers_on_standard_streams_and_a_port_at_once() {
    let mut child = frost(&["serve", fixture().to_str().unwrap(), "--port", "0", "--stdio"]).spawn().unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut errors = BufReader::new(child.stderr.take().unwrap());
    // The address is on standard error: standard output is the protocol's alone.
    let mut line = String::new();
    errors.read_line(&mut line).unwrap();
    let words: Vec<&str> = line.split_whitespace().collect();
    assert_eq!((words[0], words[1], words[3]), ("listening", "on", "token"), "{line}");
    let port = words[2].rsplit(':').next().unwrap().parse::<u16>().unwrap();
    let mut ask = |method: &str, params: &str| -> Value {
        writeln!(input, r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{params}}}"#).unwrap();
        let mut reply = String::new();
        output.read_line(&mut reply).unwrap();
        serde_json::from_str(&reply).unwrap()
    };
    assert_eq!(ask("game.step", r#"{"steps":3}"#)["result"]["step"], 3);

    // Two clients of the port, joined to the same game, with the first still there.
    let join = || {
        let stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut say = move |method: &str, params: Value| -> Value {
            let request = serde_json::json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params});
            writeln!(&stream, "{request}").unwrap();
            let mut reply = String::new();
            reader.read_line(&mut reply).unwrap();
            serde_json::from_str(&reply).unwrap()
        };
        say("auth", serde_json::json!({"token": words[4]}));
        say
    };
    let (mut first, mut second) = (join(), join());
    assert_eq!(first("game.info", serde_json::json!({}))["result"]["step"], 3);
    assert_eq!(second("game.step", serde_json::json!({"steps": 2}))["result"]["step"], 5);
    assert_eq!(ask("game.info", "{}")["result"]["step"], 5, "one game, whoever steps it");
    assert_eq!(first("game.info", serde_json::json!({}))["result"]["step"], 5);

    // It ends when standard input ends, clients of the port or not.
    drop(input);
    assert_eq!(child.wait().unwrap().code(), Some(0));
}

/// `frost serve --progress`: the load told file by file on standard output, phase by
/// phase, then `game.started`, then the protocol as ever. Without the flag the first
/// line is the protocol's (every test above).
#[test]
fn serve_progress_tells_the_load_before_the_protocol_starts() {
    let told = |game: &Path| -> Vec<Value> {
        let mut child = frost(&["serve", game.to_str().unwrap(), "--progress"]).spawn().unwrap();
        let ask = r#"{"jsonrpc":"2.0","id":1,"method":"game.info"}"#;
        child.stdin.take().unwrap().write_all(format!("{ask}\n").as_bytes()).unwrap();
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        // Standard error is no terminal here: nothing is written over in place.
        assert!(!String::from_utf8_lossy(&output.stderr).contains("loading "));
        let text = String::from_utf8(output.stdout).unwrap();
        text.lines().map(|line| serde_json::from_str(line).expect("only JSON lines")).collect()
    };
    let lines = told(&root().join("fixtures/breaker/game.toml"));
    let started = lines.iter().position(|line| line["event"] == "game.started").expect("game.started");
    assert_eq!(lines[started + 1]["id"], 1, "the protocol answers after game.started");
    let events = &lines[..started];
    assert!(events.iter().all(|line| line["event"] == "game.starting"), "{events:?}");
    let phases: Vec<&str> = events.iter().map(|line| line["phase"].as_str().unwrap()).collect();
    let mut order = phases.clone();
    order.dedup();
    assert_eq!(order, ["scene", "scripts", "pictures"], "{phases:?}");
    let first = &events[0];
    assert_eq!(
        (first["done"].as_u64(), first["total"].as_u64(), first["file"].as_str()),
        (Some(1), Some(3), Some("level1.toml"))
    );
    let scripts: Vec<&str> = events
        .iter()
        .filter(|line| line["phase"] == "scripts")
        .map(|line| line["file"].as_str().unwrap())
        .collect();
    assert_eq!(scripts, ["kit.luau", "main.luau"]);
    for line in events {
        assert!(line["done"].as_u64().unwrap() <= line["total"].as_u64().unwrap(), "{line}");
    }
    // A 3D game says its models.
    let lines = told(&root().join("fixtures/embers/game.toml"));
    assert!(lines.iter().any(|line| line["phase"] == "models"), "{lines:?}");
}

/// `frame.show`: another program, this test, finds the picture a served game
/// shows by its id, and it holds the pixels `frame.capture` gives of the same frame.
#[test]
fn another_program_sees_the_frame_frame_show_shares() {
    let mut child = frost(&["serve", fixture().to_str().unwrap()]).spawn().unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut ask = |method: &str| -> Value {
        writeln!(input, r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{{}}}}"#).unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    };
    let shown = ask("frame.show");
    let code = shown["error"]["data"]["code"].as_str();
    if code == Some("E0201") || (code == Some("E0209") && std::env::consts::OS != "macos") {
        println!("SKIPPED: no graphics adapter, or no shared frames off macOS: {shown}");
        drop(ask);
        child.kill().unwrap();
        child.wait().unwrap();
        return;
    }
    let shown = &shown["result"];
    let id = shown["surfaces"][shown["shown"].as_u64().unwrap() as usize].as_u64().unwrap() as u32;
    let (width, height, pixels) = frost_gfx::shared_pixels(id).unwrap();
    let png = unbase64(ask("frame.capture")["result"]["png"].as_str().unwrap());
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().unwrap();
    let mut captured = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut captured).unwrap();
    captured.truncate(info.buffer_size());
    assert_eq!((width, height), (info.width, info.height));
    assert!(pixels == captured, "the shared picture is the captured frame");
    drop(ask);
    child.kill().unwrap();
    child.wait().unwrap();
}

/// Standard base64, as the protocol writes a PNG.
fn unbase64(text: &str) -> Vec<u8> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let digits: Vec<u8> = text.bytes().filter(|&c| c != b'=').map(value).collect();
    let mut bytes = Vec::with_capacity(digits.len() * 3 / 4);
    for chunk in digits.chunks(4) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (at, &d)| n | u32::from(d) << (18 - 6 * at));
        bytes.extend_from_slice(&n.to_be_bytes()[1..chunk.len()]);
    }
    bytes
}
