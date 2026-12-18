//! Shared by the protocol, MCP and picture tests: the fixture, a served session and its
//! replies. Each test file uses a part of it.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::Value;

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d")
}

pub fn served(dialect: Dialect, granted: Trust) -> Server {
    Server::new(Session::load(&fixtures().join("game.toml")).unwrap(), dialect, granted)
}

/// A discovered game, skipping C# projects only in a test build without its host.
/// With `--features dotnet` these games must load and pass the same checks as Luau.
pub fn load_game(game: &Path) -> Option<Session> {
    match Session::load(game) {
        Ok(session) => Some(session),
        Err(error) if !cfg!(feature = "dotnet") && error.code() == "E0482" => {
            println!("SKIPPED {}: build these tests with --features dotnet", game.display());
            None
        }
        Err(error) => panic!("{}: {error}", game.display()),
    }
}

/// Sends one line and reads the reply as JSON.
pub fn send(server: &mut Server, line: &str) -> Value {
    let reply = server.handle(line).unwrap_or_else(|| panic!("no reply to {line}"));
    assert!(!reply.contains('\n'), "a reply is one line");
    let reply: Value = serde_json::from_str(&reply).unwrap();
    assert_eq!(reply["jsonrpc"], "2.0");
    reply
}

/// Standard base64 back to bytes.
pub fn unbase64(text: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    let (mut group, mut bits) = (0u32, 0);
    for letter in text.bytes().filter(|letter| *letter != b'=') {
        let six = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            other => panic!("{other} is not base64"),
        };
        group = group << 6 | u32::from(six);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((group >> bits) as u8);
        }
    }
    bytes
}

/// Decodes a PNG file held in memory to its size and RGBA pixels.
pub fn decode(png: &[u8]) -> (u32, u32, Vec<u8>) {
    assert_eq!(png[..8], [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a], "the PNG signature");
    // A frame of few colours is written with a palette: read it out as RGBA.
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.color_type, info.bit_depth), (png::ColorType::Rgba, png::BitDepth::Eight));
    pixels.truncate(info.buffer_size());
    (info.width, info.height, pixels)
}

/// Whether a failed capture failed only because this machine has no graphics adapter.
/// Prints the `SKIPPED` line the test should end on.
pub fn no_adapter(test: &str, code: &Value) -> bool {
    let skip = code == "E0201";
    if skip {
        println!("SKIPPED {test}: this machine has no graphics adapter (E0201)");
    }
    skip
}

/// Sends a TCP listener its token, as every connection must first, and reads the answer.
pub fn auth(stream: &mut std::net::TcpStream, reader: &mut impl std::io::BufRead, token: &str) {
    use std::io::Write;
    let hello = serde_json::json!({"jsonrpc": "2.0", "id": 0, "method": "auth", "params": {"token": token}});
    stream.write_all(format!("{hello}\n").as_bytes()).unwrap();
    let mut reply = String::new();
    reader.read_line(&mut reply).unwrap();
    assert_eq!(reply.trim(), r#"{"id":0,"jsonrpc":"2.0","result":{}}"#);
}
