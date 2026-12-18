//! Hands: who is connected to one game, and blame naming each of them.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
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
    /// A client of the port with the listener's read-only token.
    fn reading(port: u16, read_token: &str) -> Self {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let auth = json!({"jsonrpc": "2.0", "id": 0, "method": "auth", "params": {"token": read_token}});
        writeln!(stream, "{auth}").unwrap();
        let mut reply = String::new();
        reader.read_line(&mut reply).unwrap();
        assert_eq!(reply.trim(), r#"{"id":0,"jsonrpc":"2.0","result":{"read_only":true}}"#);
        Self { stream, reader }
    }

    fn join(port: u16, token: &str) -> Self {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        common::auth(&mut stream, &mut reader, token);
        Self { stream, reader }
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
}

fn set(x: f32) -> Value {
    json!({"entity": "platform", "component": "Transform", "field": "x", "value": x})
}

fn platform_x() -> Value {
    json!({"entity": "platform", "component": "Transform", "field": "x"})
}

#[test]
fn two_clients_say_who_they_are_and_blame_names_each_one_s_writes() {
    let listener = Listener::bind(0).unwrap();
    let (port, token) = (listener.port().unwrap(), listener.token().to_owned());
    let inbox = listener.into_inbox();
    let clients = std::thread::spawn(move || {
        let (mut claude, mut ana) = (Client::join(port, &token), Client::join(port, &token));
        let hello = claude.call("session.hello", json!({"who": "Claude", "kind": "agent", "model": "opus"}));
        assert_eq!(hello, json!({"hand": 1, "who": "Claude", "kind": "agent", "mode": "free"}));
        assert_eq!(ana.call("session.hello", json!({"who": "Ana", "kind": "person"}))["hand"], 2);
        ana.call("blame.on", json!({"on": true}));

        claude.call("world.set", set(300.0));
        let writer = ana.call("blame.value", platform_x())["writer"].clone();
        assert_eq!(
            (&writer["kind"], &writer["hand"], &writer["who"], &writer["agent"], &writer["trust"]),
            (&json!("client"), &json!(1), &json!("Claude"), &json!(true), &json!("trusted-project-only"))
        );
        ana.call("world.set", set(310.0));
        let writer = claude.call("blame.value", platform_x())["writer"].clone();
        assert_eq!((&writer["who"], &writer["agent"]), (&json!("Ana"), &json!(false)));

        // A connection that never says is hand 0, a client, as before there were hands.
        let mut nobody = Client::join(port, &token);
        nobody.call("world.set", set(320.0));
        let writer = nobody.call("blame.value", platform_x())["writer"].clone();
        assert_eq!(
            (&writer["hand"], &writer["who"], &writer["agent"]),
            (&json!(0), &json!("a client"), &json!(false))
        );

        // Claude goes and comes back: the same name is the same hand, so blame stays true.
        drop(claude);
        let mut again = Client::join(port, &token);
        let listed = |client: &mut Client| client.call("session.hands", json!({}))["hands"].clone();
        let hands = (0..100)
            .map(|_| {
                std::thread::sleep(Duration::from_millis(5));
                listed(&mut again)
            })
            .find(|hands| hands[0]["connected"] == false)
            .expect("the session hears that a connection closed");
        assert_eq!(
            (&hands[0]["who"], &hands[0]["model"], &hands[0]["writes"]),
            (&json!("Claude"), &json!("opus"), &json!(1))
        );
        assert_eq!(again.call("session.hello", json!({"who": "Claude", "kind": "agent"}))["hand"], 1);
        again.call("world.spawn", json!({"name": "lamp", "components": {"Transform": {"x": 1}}}));

        let hands = listed(&mut ana);
        assert_eq!(hands.as_array().unwrap().len(), 2, "hand 0 is no hand: {hands}");
        assert_eq!((&hands[0]["connected"], &hands[1]["connected"]), (&json!(true), &json!(true)));
        let (first, second) = (&hands[0], &hands[1]);
        assert_eq!(
            second["last_write"],
            json!({"entity": "platform", "component": "Transform", "field": "x", "step": 0})
        );
        assert_eq!(
            (&second["last_change"]["what"], &second["last_change"]["name"]),
            (&json!("world.set"), &json!("platform"))
        );
        assert_eq!(first["last_change"]["what"], "world.spawn");
        assert_eq!(first["last_change"]["name"], "lamp");
        assert!(
            first["last_change"]["n"].as_u64() > second["last_change"]["n"].as_u64(),
            "n puts changes in order"
        );
        assert_eq!(
            first["last_write"]["field"], "x",
            "a spawn writes no one field: the last world.set stays"
        );

        // One clock: the later seek wins, and says whose it was.
        ana.call("game.step", json!({"steps": 3}));
        again.call("game.step", json!({"steps": 2}));
        let clock = ana.call("session.hands", json!({}))["clock"].clone();
        assert_eq!(
            (&clock["hand"], &clock["what"], &clock["step"]),
            (&json!(1), &json!("game.step"), &json!(5))
        );
    });
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    while !clients.is_finished() {
        inbox.answer(&mut server, Duration::from_millis(5));
        std::thread::sleep(Duration::from_millis(1));
    }
    clients.join().unwrap();
}

#[test]
fn a_hello_without_a_name_or_a_kind_is_refused_in_a_sentence() {
    let mut server = served(Dialect::Protocol, Trust::Read);
    let mut refused = |params: Value| {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": "session.hello", "params": params});
        let reply = send(&mut server, &request.to_string());
        (
            reply["error"]["data"]["code"].as_str().unwrap().to_owned(),
            reply["error"]["message"].as_str().unwrap().to_owned(),
        )
    };
    let (code, message) = refused(json!({"who": "  ", "kind": "agent"}));
    assert_eq!(code, "E0413");
    assert!(message.contains("\"who\" is empty"), "{message}");
    let (_, message) = refused(json!({"who": "x".repeat(65), "kind": "agent"}));
    assert!(message.contains("longer than 64 characters"), "{message}");
    let (_, message) = refused(json!({"who": "Claude", "kind": "robot"}));
    assert!(message.contains("\"kind\" is \"robot\""), "{message}");
}

#[test]
fn an_mcp_client_is_named_by_its_initialize_and_its_writes_by_that() {
    let mut server = served(Dialect::Mcp, Trust::Trusted);
    let initialize = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "Claude Code", "version": "2.1"}}});
    send(&mut server, &initialize.to_string());
    let tool = |id: u32, name: &str, arguments: Value| {
        json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": arguments}})
            .to_string()
    };
    send(&mut server, &tool(2, "blame_on", json!({"on": true})));
    send(&mut server, &tool(3, "world_set", set(200.0)));
    let reply = send(&mut server, &tool(4, "blame_value", platform_x()));
    let writer = &reply["result"]["structuredContent"]["writer"];
    assert_eq!(
        (&writer["hand"], &writer["who"], &writer["agent"]),
        (&json!(1), &json!("Claude Code"), &json!(true))
    );
    let reply = send(&mut server, &tool(5, "session_hands", json!({})));
    assert_eq!(reply["result"]["structuredContent"]["hands"][0]["model"], "2.1");
}

/// Asks one command of a server on its standard streams, which must answer it.
fn ask(server: &mut frost_remote::Server, method: &str, params: Value) -> Value {
    let reply =
        send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string());
    assert!(reply.get("error").is_none(), "{method} failed: {reply}");
    reply["result"].clone()
}

fn first_hand(server: &mut frost_remote::Server) -> Value {
    ask(server, "session.hands", json!({}))["hands"][0].clone()
}

#[test]
fn a_run_to_the_end_is_held_to_the_project_s_checksum_when_only_the_recording_moved_it() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    ask(&mut server, "session.hello", json!({"who": "Claude", "kind": "agent", "tag": "chat 7"}));
    assert_eq!(first_hand(&mut server)["tag"], "chat 7");
    assert_eq!(first_hand(&mut server)["last_run"], Value::Null);

    // Sought to the end of the recording: the run is the one the project records.
    ask(&mut server, "game.seek", json!({"step": 150}));
    let run = first_hand(&mut server)["last_run"].clone();
    assert_eq!((&run["to_step"], &run["matches_replay"]), (&json!(150), &json!(true)), "{run}");

    // Stepped there on held input: played, with nothing to compare.
    ask(&mut server, "game.reset", json!({}));
    ask(&mut server, "game.step", json!({"steps": 150}));
    let stepped = first_hand(&mut server)["last_run"].clone();
    assert_eq!((&stepped["to_step"], &stepped["matches_replay"]), (&json!(150), &Value::Null), "{stepped}");
    assert!(stepped["n"].as_u64() > run["n"].as_u64());

    // A change of the code: its first changed line, and the run after it differs.
    let file = common::fixtures().join("demo.luau");
    let source = std::fs::read_to_string(&file).unwrap();
    let faster = source.replace("run_speed = 240", "run_speed = 300");
    let changed_line = source.lines().position(|line| line.contains("run_speed = 240")).unwrap() + 1;
    ask(&mut server, "script.reload", json!({"name": "demo.luau", "source": faster}));
    let change = first_hand(&mut server)["last_change"].clone();
    assert_eq!(
        (&change["what"], &change["line"]),
        (&json!("script.reload"), &json!(changed_line)),
        "{change}"
    );
    // Against the code the last reload gave, not the file's.
    let slower = faster.replace("gravity = 1800", "gravity = 1700");
    let gravity_line = source.lines().position(|line| line.contains("gravity = 1800")).unwrap() + 1;
    ask(&mut server, "script.reload", json!({"name": "demo.luau", "source": slower}));
    assert_eq!(first_hand(&mut server)["last_change"]["line"], gravity_line);
}

/// A run's checksum is the one its step answered; past the recording's end, a step that
/// left its checksum out leaves the run's out too (it is not worked out at every request
/// of a client that only shows the game); at the end itself it is always kept, since the
/// run is held to the project's by it.
#[test]
fn a_run_past_the_end_keeps_the_checksum_its_step_answered_or_none_when_left_out() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    ask(&mut server, "session.hello", json!({"who": "Claude", "kind": "agent"}));
    // To the end on held input, the checksum left out: kept all the same.
    ask(&mut server, "game.seek", json!({"step": 149}));
    let at_end = ask(&mut server, "game.step", json!({"checksum": false}));
    assert_eq!((&at_end["step"], &at_end["checksum"]), (&json!(150), &Value::Null));
    let run = first_hand(&mut server)["last_run"].clone();
    let world = ask(&mut server, "world.checksum", json!({}));
    assert_eq!((&run["to_step"], &run["checksum"]), (&json!(150), &world["checksum"]), "{run}");
    // Sought there, the seek's own, held to the project's.
    let seek = ask(&mut server, "game.seek", json!({"step": 150}));
    let run = first_hand(&mut server)["last_run"].clone();
    assert_eq!((&run["checksum"], &run["matches_replay"]), (&seek["checksum"], &json!(true)), "{run}");
    // Past it, asked: the step's own.
    let stepped = ask(&mut server, "game.step", json!({"steps": 3}));
    let run = first_hand(&mut server)["last_run"].clone();
    assert_eq!((&run["to_step"], &run["checksum"]), (&json!(153), &stepped["checksum"]), "{run}");
    // Past it, left out: none, and none held.
    ask(&mut server, "game.step", json!({"steps": 2, "checksum": false}));
    let run = first_hand(&mut server)["last_run"].clone();
    assert_eq!(
        (&run["to_step"], &run["checksum"], &run["matches_replay"]),
        (&json!(155), &Value::Null, &Value::Null)
    );
}

#[test]
fn a_run_of_changed_files_that_differs_from_the_recorded_one_is_told_so() {
    let folder = common::fixtures();
    let files = ["game.toml", "demo.toml", "demo.luau"].map(|name| {
        let text = std::fs::read_to_string(folder.join(name)).unwrap();
        let text =
            if name == "demo.luau" { text.replace("run_speed = 240", "run_speed = 300") } else { text };
        (name.to_owned(), text)
    });
    let session = frost_remote::Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
    let mut server = frost_remote::Server::new(session, Dialect::Protocol, Trust::Trusted);
    ask(&mut server, "session.hello", json!({"who": "Claude", "kind": "agent"}));
    ask(&mut server, "game.seek", json!({"step": 150}));
    assert_eq!(first_hand(&mut server)["last_run"]["matches_replay"], false);
}

#[test]
fn every_change_of_two_hands_since_an_ask_is_listed_in_order_and_none_is_lost() {
    let listener = Listener::bind(0).unwrap();
    let (port, token) = (listener.port().unwrap(), listener.token().to_owned());
    let inbox = listener.into_inbox();
    let clients = std::thread::spawn(move || {
        let (mut claude, mut ana) = (Client::join(port, &token), Client::join(port, &token));
        claude.call("session.hello", json!({"who": "Claude", "kind": "agent"}));
        ana.call("session.hello", json!({"who": "Ana", "kind": "person"}));
        let first = ana.call("session.writes", json!({}));
        assert_eq!(
            (&first["writes"], &first["missed"], &first["kept"]),
            (&json!([]), &Value::Null, &json!(4096))
        );

        // Between two asks: two writes of one hand and one of the other.
        claude.call("world.set", set(300.0));
        ana.call("world.spawn", json!({"name": "lamp", "components": {"Transform": {"x": 1}}}));
        claude.call("world.set", set(310.0));
        let since = ana.call("session.writes", json!({"since": first["next"]}));
        let seen: Vec<(u64, &str, &str)> = since["writes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|change| {
                (
                    change["hand"].as_u64().unwrap(),
                    change["what"].as_str().unwrap(),
                    change["name"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            seen,
            [(1, "world.set", "platform"), (2, "world.spawn", "lamp"), (1, "world.set", "platform")]
        );
        let numbers: Vec<u64> =
            since["writes"].as_array().unwrap().iter().map(|change| change["n"].as_u64().unwrap()).collect();
        assert!(numbers.windows(2).all(|pair| pair[0] < pair[1]), "{since}");
        assert!(since["writes"][0]["at_ms"].as_f64().unwrap() >= 0.0);
        // One hand's only; and nothing new since the last ask.
        let claude_only = ana.call("session.writes", json!({"since": first["next"], "hand": 1}));
        assert_eq!(claude_only["writes"].as_array().unwrap().len(), 2);
        let nothing = ana.call("session.writes", json!({"since": since["next"]}));
        assert_eq!(nothing["writes"], json!([]));
    });
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    while !clients.is_finished() {
        inbox.answer(&mut server, Duration::from_millis(5));
        std::thread::sleep(Duration::from_millis(1));
    }
    clients.join().unwrap();
}

#[test]
fn the_latest_changes_are_kept_and_an_ask_from_before_them_is_told_what_it_missed() {
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    ask(&mut server, "session.hello", json!({"who": "Claude", "kind": "agent"}));
    let first = ask(&mut server, "session.writes", json!({}))["next"].clone();
    for at in 0..4100 {
        ask(&mut server, "world.set", set(at as f32));
    }
    let answer = ask(&mut server, "session.writes", json!({"since": first}));
    assert_eq!(answer["writes"].as_array().unwrap().len(), 4096);
    assert_eq!(answer["missed"], 4, "{}", answer["missed"]);
}

#[test]
fn a_planning_hand_reads_and_only_the_editor_lets_it_change_the_game() {
    let listener = Listener::bind(0).unwrap();
    let (port, token) = (listener.port().unwrap(), listener.token().to_owned());
    let inbox = listener.into_inbox();
    // The editor is the program that holds the session: this thread.
    let (ask_editor, editor_asked) = std::sync::mpsc::channel::<Value>();
    let (editor_said, heard) = std::sync::mpsc::channel::<Value>();
    let clients = std::thread::spawn(move || {
        let refused = |client: &mut Client, method: &str, params: Value, code: &str| {
            let reply = client.ask(method, params);
            assert_eq!(reply["error"]["data"]["code"], code, "{method}: {reply}");
            reply["error"]["message"].as_str().unwrap_or_default().to_owned()
        };
        let mut agent = Client::join(port, &token);
        let hello = json!({"who": "Claude", "kind": "agent", "mode": "plan"});
        assert_eq!(
            agent.call("session.hello", hello),
            json!({"hand": 1, "who": "Claude", "kind": "agent", "mode": "plan"})
        );
        // It reads...
        agent.call("world.get", json!({"entity": "platform"}));
        agent.call("game.info", json!({}));
        // ...and nothing that changes the game is done.
        let said = refused(&mut agent, "world.set", set(300.0), "E0447");
        assert!(
            said.starts_with(
                "E0447: world.set with entity \"platform\", component \"Transform\", field \"x\", value 300.0 is refused: this hand is planning: it reads and does not change the game."
            ),
            "{said}"
        );
        // What was tried is in the data too, for a client that words it itself.
        let data = agent.ask("game.seek", json!({"step": 240}))["error"]["data"].clone();
        assert_eq!(data, json!({"code": "E0447", "command": "game.seek", "tried": {"step": 240}}));
        let spawn = json!({"components": {"Transform": {"x": 1}}});
        for (method, params) in [
            ("game.step", json!({"steps": 1})),
            ("game.seek", json!({"step": 2})),
            ("game.snapshot", json!({})),
            ("world.spawn", spawn),
        ] {
            refused(&mut agent, method, params, "E0447");
        }
        assert_eq!(agent.call("game.info", json!({}))["step"], 0);
        // It does not lift it itself: by asking another mode, by another name, or by its
        // name on a new connection.
        refused(
            &mut agent,
            "session.hello",
            json!({"who": "Claude", "kind": "agent", "mode": "free"}),
            "E0448",
        );
        assert_eq!(agent.call("session.hello", json!({"who": "Other", "kind": "agent"}))["mode"], "plan");
        refused(&mut agent, "world.set", set(1.0), "E0447");
        let mut back = Client::join(port, &token);
        assert_eq!(back.call("session.hello", json!({"who": "Claude", "kind": "agent"}))["mode"], "plan");
        refused(&mut back, "session.mode", json!({"hand": 1, "mode": "free"}), "E0448");
        // The editor does.
        ask_editor.send(json!({"hand": 1, "mode": "trial"})).unwrap();
        assert_eq!(heard.recv().unwrap()["result"], json!({"hand": 1, "who": "Claude", "mode": "trial"}));
        back.call("world.set", set(300.0));
        let writes = back.call("session.writes", json!({"hand": 1}))["writes"].clone();
        assert_eq!(writes[0]["mode"], "trial", "a change says the mode it was made in: {writes}");
        let hands = back.call("session.hands", json!({}))["hands"].clone();
        assert_eq!((&hands[0]["mode"], &hands[1]["mode"]), (&json!("trial"), &json!("plan")));
    });
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    while !clients.is_finished() {
        inbox.answer(&mut server, Duration::from_millis(5));
        if let Ok(params) = editor_asked.try_recv() {
            let request = json!({"jsonrpc": "2.0", "id": 1, "method": "session.mode", "params": params});
            editor_said.send(send(&mut server, &request.to_string())).unwrap();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    clients.join().unwrap();
}

#[test]
fn a_connection_with_the_read_only_token_changes_nothing_under_any_name_until_the_editor_lets_its_hand() {
    let listener = Listener::bind(0).unwrap();
    let (port, token, read_token) =
        (listener.port().unwrap(), listener.token().to_owned(), listener.read_token().to_owned());
    assert_ne!(token, read_token);
    let inbox = listener.into_inbox();
    let (ask_editor, editor_asked) = std::sync::mpsc::channel::<Value>();
    let (editor_said, heard) = std::sync::mpsc::channel::<Value>();
    let clients = std::thread::spawn(move || {
        let refused = |client: &mut Client, method: &str, params: Value, code: &str| {
            let reply = client.ask(method, params);
            assert_eq!(reply["error"]["data"]["code"], code, "{method}: {reply}");
        };
        // Before it says who it is, and whatever it says: it reads, and writes nothing.
        let mut agent = Client::reading(port, &read_token);
        agent.call("game.info", json!({}));
        refused(&mut agent, "world.set", set(300.0), "E0447");
        refused(
            &mut agent,
            "session.hello",
            json!({"who": "Claude", "kind": "agent", "mode": "free"}),
            "E0448",
        );
        let hello = agent.call("session.hello", json!({"who": "Claude", "kind": "agent"}));
        assert_eq!(hello["mode"], "plan", "{hello}");
        refused(&mut agent, "game.step", json!({"steps": 1}), "E0447");
        refused(&mut agent, "session.mode", json!({"hand": 1, "mode": "free"}), "E0448");
        // A hand of the write token that the agent names is no way out either.
        let mut ana = Client::join(port, &token);
        ana.call("session.hello", json!({"who": "Ana", "kind": "person"}));
        ana.call("world.set", set(310.0));
        let named = agent.call("session.hello", json!({"who": "Ana", "kind": "person"}));
        assert_eq!((&named["hand"], &named["mode"]), (&json!(2), &json!("plan")), "{named}");
        refused(&mut agent, "world.set", set(1.0), "E0447");
        // The token holds the agent, not the hand: Ana's own connection still writes.
        assert_eq!(ana.call("session.hands", json!({}))["hands"][1]["mode"], "free");
        ana.call("world.set", set(315.0));

        // The editor lets the agent's hand: its connection with the read-only token writes.
        ask_editor.send(json!({"hand": 1, "mode": "trial"})).unwrap();
        assert_eq!(heard.recv().unwrap()["result"]["mode"], "trial");
        agent.call("session.hello", json!({"who": "Claude", "kind": "agent"}));
        agent.call("world.set", set(320.0));
        // Under a name the editor did not let, it is planning again.
        assert_eq!(agent.call("session.hello", json!({"who": "Third", "kind": "agent"}))["mode"], "plan");
        refused(&mut agent, "world.set", set(330.0), "E0447");
        // And the editor can take it back.
        ask_editor.send(json!({"hand": 1, "mode": "plan"})).unwrap();
        heard.recv().unwrap();
        agent.call("session.hello", json!({"who": "Claude", "kind": "agent"}));
        refused(&mut agent, "world.set", set(340.0), "E0447");
        let x = ana.call("world.get", json!({"entity": "platform", "component": "Transform"}));
        assert_eq!(x["components"]["Transform"]["x"], 320.0, "{x}");
    });
    let mut server = served(Dialect::Protocol, Trust::Trusted);
    while !clients.is_finished() {
        inbox.answer(&mut server, Duration::from_millis(5));
        if let Ok(params) = editor_asked.try_recv() {
            let request = json!({"jsonrpc": "2.0", "id": 1, "method": "session.mode", "params": params});
            editor_said.send(send(&mut server, &request.to_string())).unwrap();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    clients.join().unwrap();
}
