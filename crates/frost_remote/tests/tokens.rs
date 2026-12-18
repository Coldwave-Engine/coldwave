//! A token per hand: the right to change the game is the hand's, held by the engine on
//! every connection that came by that hand's token, and only the editor changes it.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use common::{send, served};
use frost_remote::{Dialect, Listener, Trust};
use serde_json::{json, Value};

/// A client of the port: sends a command and waits for its reply.
struct Client {
    stream: TcpStream,
    reader: BufReader<TcpStream>,
}

impl Client {
    /// Connects and sends `token` first: the client, and what the port answered.
    fn with(port: u16, token: &str) -> (Self, Value) {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let auth = json!({"jsonrpc": "2.0", "id": 0, "method": "auth", "params": {"token": token}});
        writeln!(stream, "{auth}").unwrap();
        let mut reply = String::new();
        reader.read_line(&mut reply).unwrap();
        (Self { stream, reader }, serde_json::from_str(&reply).unwrap())
    }

    /// Joins by the token in a join file.
    fn by(port: u16, file: &Value) -> Self {
        let (client, answer) = Self::with(port, file["token"].as_str().unwrap());
        assert_eq!(answer["result"], json!({"hand": file["hand"]}), "{answer}");
        client
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        writeln!(self.stream, "{request}").unwrap();
        let mut reply = String::new();
        self.reader.read_line(&mut reply).unwrap();
        serde_json::from_str(&reply).unwrap()
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        let reply = self.ask(method, params);
        assert!(reply.get("error").is_none(), "{method} failed: {reply}");
        reply["result"].clone()
    }

    /// The command is refused with `code`: its sentence.
    fn refused(&mut self, method: &str, params: Value, code: &str) -> String {
        let reply = self.ask(method, params);
        assert_eq!(reply["error"]["data"]["code"], code, "{method}: {reply}");
        reply["error"]["message"].as_str().unwrap_or_default().to_owned()
    }

    fn x(&mut self) -> Value {
        let got = self.call("world.get", json!({"entity": "platform", "component": "Transform"}));
        got["components"]["Transform"]["x"].clone()
    }
}

fn set(x: f32) -> Value {
    json!({"entity": "platform", "component": "Transform", "field": "x", "value": x})
}

/// The editor: the program that holds the session, asked from the clients' thread.
struct Editor {
    ask: Sender<(&'static str, Value)>,
    said: Receiver<Value>,
}

impl Editor {
    fn ask(&self, method: &'static str, params: Value) -> Value {
        self.ask.send((method, params)).unwrap();
        self.said.recv().unwrap()
    }

    fn call(&self, method: &'static str, params: Value) -> Value {
        let reply = self.ask(method, params);
        assert!(reply.get("error").is_none(), "{method} failed: {reply}");
        reply["result"].clone()
    }

    /// Asks a token for `tag`: the join file written, read.
    fn token(&self, tag: &str, mode: Option<&str>) -> Value {
        let given = self.call("session.token", json!({"tag": tag, "mode": mode.unwrap_or("")}));
        let file: Value =
            serde_json::from_str(&std::fs::read_to_string(given["file"].as_str().unwrap()).unwrap()).unwrap();
        assert_eq!((&file["hand"], &file["tag"]), (&given["hand"], &given["tag"]), "{given} {file}");
        file
    }

    fn mode(&self, hand: &Value, mode: &str) {
        assert_eq!(self.call("session.mode", json!({"hand": hand, "mode": mode}))["mode"], mode);
    }
}

/// A session agents join, with a folder for its join files, and `clients` run against
/// it on a thread of their own. Returns the folder, emptied of the hands' files or not.
fn session(name: &str, clients: impl FnOnce(u16, &str, &str, Editor) + Send + 'static) -> PathBuf {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_tokens_{name}_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let listener = Listener::bind(0).unwrap();
    let (port, token, read_token) =
        (listener.port().unwrap(), listener.token().to_owned(), listener.read_token().to_owned());
    let inbox = listener.into_inbox();
    let (ask, asked) = channel::<(&'static str, Value)>();
    let (say, said) = channel::<Value>();
    let clients = std::thread::spawn(move || clients(port, &token, &read_token, Editor { ask, said }));
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    let said =
        json!({"address": format!("127.0.0.1:{port}"), "game": "game.toml", "engine": "test", "pid": 1});
    server.hand_files(&folder.join("session.json"), &said);
    while !clients.is_finished() {
        inbox.answer(&mut server, Duration::from_millis(5));
        if let Ok((method, params)) = asked.try_recv() {
            let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
            say.send(send(&mut server, &request.to_string())).unwrap();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    clients.join().unwrap();
    drop(server);
    folder
}

fn files_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_demoted_hand_s_write_is_refused_on_every_connection_and_promoted_it_writes_again() {
    let folder = session("demote", |port, _, _, editor| {
        let file = editor.token("chat 1", None);
        assert_eq!((&file["hand"], &file["read_only"]), (&json!(1), &json!(false)), "{file}");
        assert!(file.get("read_token").is_none(), "a hand's file has its own token alone: {file}");
        assert!(file["token"].as_str().unwrap().starts_with("hand-"), "{file}");
        // Free until the editor says: it writes before it has said who it is.
        let mut live = Client::by(port, &file);
        live.call("world.set", set(300.0));
        assert_eq!(
            live.call("session.hello", json!({"who": "Claude", "kind": "agent"})),
            json!({"hand": 1, "who": "Claude", "kind": "agent", "mode": "free"})
        );
        live.call("world.set", set(301.0));

        // (a) Demoted: the connection it holds is refused on its next call, with the
        // sentence and the data a planning hand always got.
        editor.mode(&file["hand"], "plan");
        let said = live.refused("world.set", set(302.0), "E0447");
        assert!(
            said.starts_with(
                "E0447: world.set with entity \"platform\", component \"Transform\", field \"x\", value 302.0 is refused: this hand is planning: it reads and does not change the game."
            ),
            "{said}"
        );
        let data = live.ask("game.seek", json!({"step": 240}))["error"]["data"].clone();
        assert_eq!(data, json!({"code": "E0447", "command": "game.seek", "tried": {"step": 240}}));
        for (method, params) in [
            ("game.step", json!({"steps": 1})),
            ("game.snapshot", json!({})),
            ("world.spawn", json!({"components": {"Transform": {"x": 1}}})),
            ("script.reload", json!({"name": "demo.luau", "source": "function step(dt) end"})),
        ] {
            live.refused(method, params, "E0447");
        }

        // (d) The token it read before it was demoted is no way round: on a connection
        // opened after, before any hello and under any name, tag or mode.
        let mut back = Client::by(port, &file);
        back.refused("world.set", set(303.0), "E0447");
        let other = json!({"who": "Somebody else", "kind": "person", "tag": "chat 9"});
        assert_eq!(back.call("session.hello", other)["hand"], 1, "its token is its hand");
        back.refused("world.set", set(304.0), "E0447");
        back.refused("session.hello", json!({"who": "Claude", "kind": "agent", "mode": "free"}), "E0448");
        back.refused("session.mode", json!({"hand": 1, "mode": "free"}), "E0448");
        back.refused("game.step", json!({"steps": 1}), "E0447");

        // (f) Its reads stay open.
        assert_eq!(back.x(), 301.0);
        assert_eq!(back.call("game.info", json!({}))["step"], 0);
        back.call("events.since", json!({"step": 0}));
        let hands = back.call("session.hands", json!({}))["hands"].clone();
        assert_eq!(
            (&hands[0]["mode"], &hands[0]["tag"], &hands[0]["connected"]),
            (&json!("plan"), &json!("chat 1"), &json!(true)),
            "{hands}"
        );

        // (b) Promoted, both connections write again, as the one hand.
        editor.mode(&file["hand"], "trial");
        live.call("world.set", set(305.0));
        back.call("world.set", set(306.0));
        assert_eq!(live.x(), 306.0);
        assert_eq!(live.call("session.hands", json!({}))["hands"].as_array().unwrap().len(), 1);
    });
    assert!(files_in(&folder).is_empty(), "a hand's file goes with the session: {:?}", files_in(&folder));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn one_hand_s_token_never_speaks_for_another_hand() {
    let folder = session("apart", |port, token, read_token, editor| {
        let (writer, planner) = (editor.token("writer", None), editor.token("planner", Some("plan")));
        assert_eq!((&writer["hand"], &planner["hand"]), (&json!(1), &json!(2)));
        assert_ne!(writer["token"], planner["token"]);
        // Asked again, a tag has the hand and the token it had.
        assert_eq!(editor.token("writer", None), writer);
        let (mut writes, mut plans) = (Client::by(port, &writer), Client::by(port, &planner));
        writes.call("session.hello", json!({"who": "Claude", "kind": "agent"}));
        writes.call("world.set", set(300.0));

        // The planner says it is the writer, by its name and by its tag: it is hand 2.
        let hello = json!({"who": "Claude", "kind": "agent", "tag": "writer"});
        let said = plans.call("session.hello", hello);
        assert_eq!((&said["hand"], &said["mode"]), (&json!(2), &json!("plan")), "{said}");
        plans.refused("world.set", set(1.0), "E0447");
        let hands = plans.call("session.hands", json!({}))["hands"].clone();
        assert_eq!((&hands[0]["tag"], &hands[1]["tag"]), (&json!("writer"), &json!("planner")), "{hands}");
        assert_eq!((&hands[0]["writes"], &hands[1]["writes"]), (&json!(1), &json!(0)), "{hands}");

        // Demoting one leaves the other as it was, and the other way round.
        editor.mode(&writer["hand"], "plan");
        editor.mode(&planner["hand"], "free");
        writes.refused("world.set", set(2.0), "E0447");
        plans.call("world.set", set(310.0));
        editor.mode(&writer["hand"], "free");
        editor.mode(&planner["hand"], "plan");

        // A connection with the read-only token that names a free hand is not let by it.
        let (mut reader, _) = Client::with(port, read_token);
        let said = reader.call("session.hello", json!({"who": "Claude", "kind": "agent"}));
        assert_eq!((&said["hand"], &said["mode"]), (&json!(3), &json!("plan")), "{said}");
        reader.refused("world.set", set(3.0), "E0447");
        // And a name on the session's own token is a hand of its own, never a token's.
        let (mut own, _) = Client::with(port, token);
        assert_eq!(own.call("session.hello", json!({"who": "planner", "kind": "agent"}))["hand"], 4);
        assert_eq!(writes.x(), 310.0);

        // Nobody but the editor gives a token, and the tag must be one.
        let said = writes.refused("session.token", json!({"tag": "mine"}), "E0448");
        assert!(said.contains("only the editor gives a hand its token"), "{said}");
        let reply = editor.ask("session.token", json!({"tag": " "}));
        assert_eq!(reply["error"]["data"]["code"], "E0413", "{reply}");

        // A hand's token of a session that is not this one is said apart from no token.
        let (_, stale) = Client::with(port, "hand-00000000000000000000000000000000");
        assert_eq!(stale["error"]["data"]["code"], "E0458", "{stale}");
        let said = stale["error"]["message"].as_str().unwrap();
        assert!(
            said.contains("of another game or of a session that ended") && said.contains("session.token")
        );
        let (_, wrong) = Client::with(port, "0000");
        assert_eq!(wrong["error"]["data"]["code"], "E0424", "{wrong}");

        #[cfg(unix)]
        for name in ["session.json.hand1", "session.json.hand2"] {
            use std::os::unix::fs::PermissionsExt;
            let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
                .join(format!("frost_tokens_apart_{}", std::process::id()))
                .join(name);
            assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600, "{name}");
        }
    });
    assert!(files_in(&folder).is_empty(), "{:?}", files_in(&folder));
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_restore_a_reload_and_a_reset_keep_each_hand_s_right() {
    let folder = session("kept", |port, _, _, editor| {
        let (writer, planner) = (editor.token("writer", None), editor.token("planner", None));
        let (mut writes, mut plans) = (Client::by(port, &writer), Client::by(port, &planner));
        // A snapshot from when both wrote; then one is demoted.
        let kept = writes.call("game.snapshot", json!({}))["id"].clone();
        plans.call("world.set", set(300.0));
        editor.mode(&planner["hand"], "plan");
        let source = std::fs::read_to_string(common::fixtures().join("demo.luau")).unwrap();
        let moves: [(&str, Value); 4] = [
            ("game.restore", json!({"id": kept})),
            ("script.reload", json!({"name": "demo.luau", "source": source})),
            ("game.step", json!({"steps": 3})),
            ("game.reset", json!({})),
        ];
        for (at, (method, params)) in moves.into_iter().enumerate() {
            writes.call(method, params);
            plans.refused("world.set", set(1.0), "E0447");
            let (mut again, x) = (Client::by(port, &planner), 320.0 + at as f32);
            again.refused("world.set", set(2.0), "E0447");
            writes.call("world.set", set(x));
            assert_eq!(plans.x(), x, "after {method} the planner reads and the writer writes");
        }
        // And the other way: a hand let since the snapshot is not put back into planning.
        let then = writes.call("game.snapshot", json!({}))["id"].clone();
        editor.mode(&planner["hand"], "free");
        writes.call("game.restore", json!({"id": then}));
        plans.call("world.set", set(340.0));
        assert_eq!(writes.x(), 340.0);
    });
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_session_with_no_join_file_gives_no_token_and_says_what_does() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "session.token", "params": {"tag": "chat"}});
    let reply = send(&mut server, &request.to_string());
    assert_eq!(reply["error"]["data"]["code"], "E0413", "{reply}");
    let said = reply["error"]["message"].as_str().unwrap();
    assert!(said.contains("frost serve GAME.toml --join-file PATH"), "{said}");
}
