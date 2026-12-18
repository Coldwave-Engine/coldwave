//! A client for Chrome's DevTools protocol, for the web tests that drive a page with real
//! input (touch today; keys and pads through the same door next). It is as small as the
//! tests need, with nothing but `std`: a WebSocket's opening handshake, masked text frames
//! out, unmasked text frames in, and the close; anything else the browser sends is refused
//! with a message that says what it was. Chrome is started with `--remote-debugging-port=0`
//! and prints the port it took on its standard error: [`port_in`] reads it from that line,
//! [`page_socket`] finds the page among the browser's targets, and [`DevTools`] calls
//! methods on it. Nothing here retries: a browser that does not answer fails the test with
//! the reason.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde_json::{json, Value};

/// How long one answer may take before the test fails.
const WAIT: Duration = Duration::from_secs(20);

/// The port in Chrome's line "DevTools listening on ws://127.0.0.1:PORT/devtools/browser/…",
/// or `None` for any other line.
pub fn port_in(line: &str) -> Option<u16> {
    let rest = line.split_once("DevTools listening on ws://")?.1;
    let host_port = rest.split('/').next()?;
    host_port.rsplit_once(':')?.1.parse().ok()
}

/// The WebSocket address of the page whose address starts with `url`, from the browser's
/// list of targets (`GET /json/list`).
pub fn page_socket(port: u16, url: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("the DevTools port takes a connection");
    stream.set_read_timeout(Some(WAIT)).unwrap();
    write!(stream, "GET /json/list HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").unwrap();
    // The answer's head, then exactly as many bytes as it says: Chrome keeps the
    // connection open after it, so reading to the end would wait for nothing.
    let mut reader = BufReader::new(stream);
    let mut length = None;
    let mut answer = String::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).expect("the DevTools port answers /json/list");
        answer.push_str(&line);
        if line == "\r\n" || line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse::<usize>().ok();
            }
        }
    }
    let length = length.unwrap_or_else(|| panic!("/json/list came with no length: {answer}"));
    let mut bytes = vec![0u8; length];
    reader.read_exact(&mut bytes).expect("the DevTools port sends the list it announced");
    let body = String::from_utf8(bytes).expect("the list is text");
    let body = body.as_str();
    let targets: Value = serde_json::from_str(body)
        .unwrap_or_else(|error| panic!("/json/list is not JSON ({error}): {answer}"));
    targets
        .as_array()
        .and_then(|targets| {
            targets.iter().find(|target| {
                target["type"] == "page" && target["url"].as_str().is_some_and(|at| at.starts_with(url))
            })
        })
        .and_then(|page| page["webSocketDebuggerUrl"].as_str())
        .unwrap_or_else(|| panic!("no page at {url} among the browser's targets: {body}"))
        .to_owned()
}

/// One page's DevTools connection.
pub struct DevTools {
    stream: TcpStream,
    next: u64,
}

impl DevTools {
    /// Opens the WebSocket at `ws` (`ws://127.0.0.1:PORT/devtools/page/ID`).
    pub fn connect(ws: &str) -> Self {
        let rest = ws.strip_prefix("ws://").unwrap_or_else(|| panic!("not a ws:// address: {ws}"));
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        let mut stream = TcpStream::connect(host).unwrap_or_else(|error| panic!("{ws}: {error}"));
        stream.set_read_timeout(Some(WAIT)).unwrap();
        // The key is any 16 bytes in base64; the browser's accept line is not checked
        // beyond its status, which is all a test needs to know.
        write!(
            stream,
            "GET /{path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Key: dmVuZGV0dGEtdGVzdHMtLQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
        )
        .unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut status = String::new();
        reader.read_line(&mut status).unwrap();
        assert!(status.starts_with("HTTP/1.1 101"), "the page refused the WebSocket: {status}");
        loop {
            let mut header = String::new();
            reader.read_line(&mut header).unwrap();
            if header == "\r\n" || header.is_empty() {
                break;
            }
        }
        assert!(reader.buffer().is_empty(), "the browser spoke before it was asked");
        Self { stream, next: 1 }
    }

    /// Calls `method` with `params` and returns its `result`, passing over the events the
    /// page sends meanwhile. An error answer fails the test.
    pub fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let message = json!({ "id": id, "method": method, "params": params }).to_string();
        self.stream.write_all(&text_frame(message.as_bytes(), [0x5e, 0x1d, 0xa7, 0x09])).unwrap();
        loop {
            let frame = read_frame(&mut self.stream);
            let answer: Value = serde_json::from_slice(&frame)
                .unwrap_or_else(|error| panic!("the page sent what is not JSON ({error})"));
            if answer["id"] == id {
                if let Some(error) = answer.get("error") {
                    panic!("{method} failed: {error}");
                }
                return answer["result"].clone();
            }
        }
    }
}

impl Drop for DevTools {
    fn drop(&mut self) {
        // A close frame with no reason, masked as a client's must be.
        let _ = self.stream.write_all(&[0x88, 0x80, 0, 0, 0, 0]);
    }
}

/// A client's text frame: final, masked with `mask`, its length in the shortest form.
pub fn text_frame(payload: &[u8], mask: [u8; 4]) -> Vec<u8> {
    let mut frame = vec![0x81];
    match payload.len() {
        n @ 0..=125 => frame.push(0x80 | n as u8),
        n @ 126..=0xffff => {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    frame.extend_from_slice(&mask);
    frame.extend(payload.iter().enumerate().map(|(at, byte)| byte ^ mask[at % 4]));
    frame
}

/// The payload of the next frame from the browser: a final, unmasked text frame. A close,
/// a fragment, a binary frame or a masked one is refused, saying which.
pub fn read_frame(from: &mut impl Read) -> Vec<u8> {
    let mut head = [0u8; 2];
    from.read_exact(&mut head).expect("the browser sends a frame within the wait");
    let (fin, opcode, masked) = (head[0] & 0x80 != 0, head[0] & 0x0f, head[1] & 0x80 != 0);
    assert!(opcode != 0x8, "the browser closed the connection");
    assert!(fin && opcode == 0x1, "a frame these tests do not read: opcode {opcode}, final {fin}");
    assert!(!masked, "a browser's frames are never masked");
    let length = match head[1] & 0x7f {
        126 => {
            let mut n = [0u8; 2];
            from.read_exact(&mut n).unwrap();
            u64::from(u16::from_be_bytes(n))
        }
        127 => {
            let mut n = [0u8; 8];
            from.read_exact(&mut n).unwrap();
            u64::from_be_bytes(n)
        }
        n => u64::from(n),
    };
    let mut payload = vec![0u8; usize::try_from(length).expect("a frame that fits in memory")];
    from.read_exact(&mut payload).unwrap();
    payload
}

#[test]
fn the_frame_coder_writes_and_reads_the_rfcs_own_frames() {
    // RFC 6455 section 5.7: "Hello", masked with 37 fa 21 3d, and unmasked.
    assert_eq!(
        text_frame(b"Hello", [0x37, 0xfa, 0x21, 0x3d]),
        [0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58]
    );
    assert_eq!(read_frame(&mut &[0x81u8, 0x05, 0x48, 0x65, 0x6c, 0x6c, 0x6f][..]), b"Hello");
    // A 256-byte frame: the 16-bit length.
    let long = vec![b'a'; 256];
    let frame = text_frame(&long, [0; 4]);
    assert_eq!(frame[..4], [0x81, 0x80 | 126, 0x01, 0x00]);
    let mut unmasked = vec![0x81u8, 126, 0x01, 0x00];
    unmasked.extend_from_slice(&long);
    assert_eq!(read_frame(&mut &unmasked[..]), long);
    assert_eq!(port_in("DevTools listening on ws://127.0.0.1:53211/devtools/browser/0b1c"), Some(53211));
    assert_eq!(port_in("[123:INFO:CONSOLE:1] \"hello\""), None);
}

#[test]
#[should_panic(expected = "the browser closed the connection")]
fn a_close_frame_is_refused_with_its_reason() {
    read_frame(&mut &[0x88u8, 0x00][..]);
}
