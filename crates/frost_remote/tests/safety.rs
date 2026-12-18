//! What keeps a local port safe, over real sockets: this machine only, the token first,
//! and bounded lines. A web page open in a browser on the same machine can send bytes to
//! any local port, so each test also plays that page.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, UdpSocket};
use std::time::Duration;

use frost_remote::{Dialect, Listener, Server, Session, Trust, LINE_MAX};
use serde_json::{json, Value};

fn game() -> Server {
    let session = Session::load(&common::fixtures().join("game.toml")).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Trusted)
}

const STEP: &str = r#"{"jsonrpc":"2.0","id":7,"method":"game.step","params":{"steps":5}}"#;

/// Connects, sends `bytes` and returns every line the server wrote before it closed.
fn said_to(port: u16, bytes: &[u8]) -> Vec<Value> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    // The server may close before all of it is written: that is a refusal too.
    let _ = stream.write_all(bytes);
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let mut replies = String::new();
    let _ = stream.read_to_string(&mut replies);
    replies.lines().map(|line| serde_json::from_str(line).expect("the server writes JSON lines")).collect()
}

#[test]
fn a_port_carries_out_nothing_for_a_client_that_does_not_send_the_token_first() {
    let listener = Listener::bind(0).unwrap();
    let (port, token) = (listener.port().unwrap(), listener.token().to_owned());
    assert_eq!(token.len(), 32);
    assert!(token.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_ne!(token, Listener::bind(0).unwrap().token(), "every listener has its own");

    let auth = |token: &str| json!({"jsonrpc": "2.0", "id": 1, "method": "auth", "params": {"token": token}});
    let page = format!(
        "POST / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://example.com\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{STEP}\n",
        STEP.len() + 1
    );
    let mut wrong = token.clone();
    wrong.replace_range(31.., if token.ends_with('0') { "1" } else { "0" });
    let refused: Vec<Vec<u8>> = vec![
        format!("{STEP}\n").into_bytes(),                   // a command with no token
        format!("{}\n{STEP}\n", auth(&wrong)).into_bytes(), // a token one digit off
        format!("{}\n{STEP}\n", auth(&token[..31])).into_bytes(), // a token cut short
        format!("{}\n{STEP}\n", json!({"jsonrpc": "2.0", "id": 1, "method": "auth"})).into_bytes(),
        page.into_bytes(),    // a web page's request
        vec![b'x'; 64 << 10], // a first line with no end
        Vec::new(),           // nothing at all
    ];
    let clients = std::thread::spawn(move || {
        let mut all = Vec::new();
        for bytes in &refused {
            all.push(said_to(port, bytes));
        }
        // And the one that does it properly.
        all.push(said_to(port, format!("{}\n{STEP}\n", auth(&token)).as_bytes()));
        all
    });
    let mut server = game();
    (0..8).for_each(|_| listener.serve_next(&mut server).unwrap());
    let step = server.session().steps();
    let all = clients.join().unwrap();
    for replies in &all[..7] {
        assert_eq!(replies.len(), 1, "one refusal and then the connection is closed: {replies:?}");
        assert_eq!(replies[0]["error"]["data"]["code"], "E0424");
        assert!(replies[0]["id"].is_null());
    }
    assert_eq!(all[7][0], json!({"jsonrpc": "2.0", "id": 1, "result": {}}));
    assert_eq!(all[7][1]["result"]["step"], 5);
    assert_eq!(step, 5, "only the client with the token moved the game");
}

#[test]
fn an_inbox_asks_for_the_token_too_and_a_line_past_the_limit_ends_the_connection() {
    let listener = Listener::bind(0).unwrap();
    let (port, token) = (listener.port().unwrap(), listener.token().to_owned());
    let inbox = listener.into_inbox();
    let mut server = game();

    assert_eq!(said_to(port, format!("{STEP}\n").as_bytes())[0]["error"]["data"]["code"], "E0424");
    assert_eq!(inbox.answer(&mut server, Duration::from_millis(50)), 0, "nothing reached the game");

    // With the token: a request, then a line that never ends. It is refused when the
    // limit is passed, not when the client stops sending, and the connection is closed.
    let client = std::thread::spawn(move || {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        common::auth(&mut stream, &mut reader, &token);
        stream.write_all(format!("{STEP}\n").as_bytes()).unwrap();
        let mut reply = String::new();
        reader.read_line(&mut reply).unwrap();
        let chunk = vec![b'{'; 1 << 20];
        let mut sent = 0;
        while stream.write_all(&chunk).is_ok() && sent < 4 * LINE_MAX {
            sent += chunk.len();
        }
        let mut refusal = String::new();
        let _ = reader.read_line(&mut refusal);
        (reply, refusal, sent)
    });
    while !client.is_finished() {
        inbox.answer(&mut server, Duration::from_millis(2));
        std::thread::yield_now();
    }
    let (reply, refusal, sent) = client.join().unwrap();
    assert_eq!(serde_json::from_str::<Value>(&reply).unwrap()["result"]["step"], 5);
    assert!(sent < 4 * LINE_MAX, "the server stopped reading: the client could send only {sent} bytes");
    if !refusal.is_empty() {
        let refusal: Value = serde_json::from_str(&refusal).unwrap();
        assert_eq!(
            (&refusal["error"]["data"]["code"], &refusal["error"]["code"]),
            (&json!("E0425"), &json!(-32600))
        );
    }
    assert_eq!(server.session().steps(), 5);
}

#[test]
fn a_line_past_the_limit_on_any_stream_is_refused_without_being_held() {
    let mut server = game();
    let mut input = format!("{STEP}\n").into_bytes();
    input.resize(input.len() + LINE_MAX + 1, b'x');
    input.extend_from_slice(format!("\n{STEP}\n").as_bytes());
    let mut output = Vec::new();
    server.serve(&input[..], &mut output).unwrap();
    let replies: Vec<Value> =
        String::from_utf8(output).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(replies.len(), 2, "the request before it, the refusal, and nothing after");
    assert_eq!(replies[1]["error"]["data"]["code"], "E0425");
    assert_eq!(server.session().steps(), 5);

    // A line of exactly the limit is a line like any other.
    let mut line = br#"{"jsonrpc":"2.0","id":1,"method":"game.info","params":{"pad":""#.to_vec();
    line.resize(LINE_MAX - 3, b'a');
    line.extend_from_slice(b"\"}}\n");
    assert_eq!(line.len(), LINE_MAX + 1, "the limit, and its line break");
    let mut output = Vec::new();
    server.serve(&line[..], &mut output).unwrap();
    let reply: Value = serde_json::from_slice(&output).unwrap();
    assert_ne!(reply["error"]["data"]["code"], "E0425", "{reply}");
}

#[test]
fn the_port_cannot_be_reached_over_the_machine_s_network_address() {
    let listener = Listener::bind(0).unwrap();
    let port = listener.port().unwrap();
    // The address this machine has on its network, found without sending anything: the
    // one a datagram to a far address would leave from.
    let own = UdpSocket::bind("0.0.0.0:0").and_then(|socket| {
        socket.connect("192.0.2.1:9")?;
        socket.local_addr()
    });
    let Ok(own) = own.map(|address| address.ip()) else {
        eprintln!("NOT RUN: this machine has no network address to try the port from");
        return;
    };
    if own.is_loopback() || own.is_unspecified() {
        eprintln!("NOT RUN: this machine has no network address to try the port from");
        return;
    }
    let reached = TcpStream::connect_timeout(&(own, port).into(), Duration::from_secs(2));
    assert!(reached.is_err(), "127.0.0.1:{port} answered on {own}");
    assert!(TcpStream::connect(("127.0.0.1", port)).is_ok(), "and it is there on the loopback address");
}
