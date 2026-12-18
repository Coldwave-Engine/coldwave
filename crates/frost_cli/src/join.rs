//! `frost mcp --join`: MCP for a game another program serves. The agent's tools act on
//! the game that program shows (an editor's `frost serve --port 0 --stdio`, or `frost dev`),
//! not on a copy of its own: one game for the person and the agent.
//!
//! This process loads no game. It answers MCP on its standard streams as `frost mcp` does,
//! with the same tools and the same answers, and carries out each tool call as one
//! protocol request on the session's port, under the agent's hand: the first thing it
//! sends after the token is `session.hello`, so every write the agent makes names it.
//! When the session ends, it says so on standard error and exits (`E0522`).

use std::io::{self, BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use frost_remote::McpTools;
use serde_json::{json, Map, Value};

use crate::run::RunError;

/// Who an agent is when neither `--who` nor its `initialize` says.
const NOBODY: &str = "an agent";

/// The session joined: requests out, reply lines in.
struct Joined {
    address: String,
    writer: TcpStream,
    /// Reply lines, in order; `None` once the session closed the connection.
    replies: Receiver<Option<String>>,
    /// Whether a request waits for its reply: the session ending then ends that request.
    waiting: Arc<AtomicBool>,
    sent: u64,
    /// Who the agent is, once said; `--who` says it before anything else can.
    said: bool,
    named: bool,
    /// The session ended under a request.
    ended: bool,
    /// The editor's name for the agent's task: `--tag`, or `FROST_HAND_TAG`.
    tag: Option<String>,
    /// The editor's mode for the agent: `--mode`, said with every hello.
    mode: Option<String>,
    /// The groups of tools the client opened beyond the core (`tools_more`).
    opened: std::collections::BTreeSet<String>,
}

impl Joined {
    /// One request on the session's port, and its reply: the result, or the refusal's
    /// message and data.
    fn request(&mut self, method: &str, params: &Value) -> Result<Value, (String, Value)> {
        self.sent += 1;
        let line = json!({"jsonrpc": "2.0", "id": self.sent, "method": method, "params": params});
        let ended = |address: &str| {
            let message = RunError::Ended(address.to_owned()).to_string();
            (message, json!({"code": "E0522"}))
        };
        self.waiting.store(true, Ordering::SeqCst);
        let written = writeln!(self.writer, "{line}").and_then(|()| self.writer.flush());
        let reply = written.ok().and_then(|()| self.replies.recv().ok().flatten());
        self.waiting.store(false, Ordering::SeqCst);
        let Some(reply) = reply else {
            self.ended = true;
            return Err(ended(&self.address));
        };
        let mut reply: Value = serde_json::from_str(&reply).unwrap_or_default();
        match reply.get_mut("error") {
            Some(error) => {
                let message =
                    error["message"].as_str().unwrap_or("the session refused with no message").to_owned();
                Err((message, error["data"].take()))
            }
            None => Ok(reply["result"].take()),
        }
    }

    /// Says who the agent is. A name the session refuses leaves it as it was.
    fn say(&mut self, who: &str, model: Option<&str>) {
        let mut hello = json!({"who": who, "kind": "agent"});
        if let Some(model) = model {
            hello["model"] = json!(model);
        }
        if let Some(tag) = &self.tag {
            hello["tag"] = json!(tag);
        }
        if let Some(mode) = &self.mode {
            hello["mode"] = json!(mode);
        }
        self.said |= self.request("session.hello", &hello).is_ok();
    }
}

impl McpTools for Joined {
    fn call(&mut self, command: &str, arguments: &Map<String, Value>) -> Result<Value, (String, Value)> {
        if !self.said {
            self.say(NOBODY, None);
        }
        // An agent started to plan acts only as a hand the session holds to it.
        if !self.said && self.mode.as_deref() == Some("plan") {
            let message = format!("E0447: {command} is not sent: this agent was started to plan, and the session did not take its mode (an engine older than session modes), so nothing that could change the game goes to it.");
            return Err((message, json!({"code": "E0447"})));
        }
        self.request(command, &Value::Object(arguments.clone()))
    }

    fn opened(&mut self) -> &mut std::collections::BTreeSet<String> {
        &mut self.opened
    }

    fn hello(&mut self, who: &str, model: Option<&str>) {
        // A name given on the command line is not overridden by the client's own.
        if !self.named {
            self.say(who, model);
        }
    }
}

/// The port of an address on this machine: `127.0.0.1:PORT`, `localhost:PORT` or
/// `PORT`. A session listens on 127.0.0.1 only, so no other host is one.
fn port_of(address: &str) -> Result<u16, String> {
    let (host, port) = address.rsplit_once(':').unwrap_or(("127.0.0.1", address));
    if !matches!(host, "127.0.0.1" | "localhost") {
        return Err(format!("`{host}` is not this machine: a session listens on 127.0.0.1 only"));
    }
    port.parse().map_err(|_| format!("`{port}` is not a port number"))
}

/// Where the session to join is: an address with the file its token is in, or the one
/// file a session wrote with both (`frost serve --join-file`), whose name stays the same
/// from one start of the game to the next.
#[derive(Debug)]
pub(crate) enum Session {
    At { address: String, token_file: PathBuf },
    File(PathBuf),
}

/// How long a join waits for a session's file to be written: the editor may start the
/// agent while the game is still loading.
const FILE_WAIT: Duration = Duration::from_secs(10);

/// The address and token a session's file holds, waiting for it to be written.
fn from_file(file: &Path) -> Result<(String, String), String> {
    let named = frost_platform::slashed(file);
    let started = Instant::now();
    loop {
        match std::fs::read_to_string(file) {
            Ok(text) => {
                let said: Value = serde_json::from_str(&text)
                    .map_err(|_| format!("{named} is not a file `frost serve --join-file` wrote"))?;
                let (Some(address), Some(token)) = (said["address"].as_str(), said["token"].as_str()) else {
                    return Err(format!(
                        "{named} names no address and token: it is not a file `frost serve --join-file` wrote"
                    ));
                };
                return Ok((address.to_owned(), token.to_owned()));
            }
            Err(_) if started.elapsed() < FILE_WAIT => thread::sleep(Duration::from_millis(100)),
            Err(error) => {
                return Err(format!(
                    "{named} is not there after {} seconds ({error}): no session is running that writes it",
                    FILE_WAIT.as_secs()
                ))
            }
        }
    }
}

/// Connects, sends the token and reads its answer. `from` says where the token came from.
fn connect(address: &str, token: &str, from: &str) -> Result<(TcpStream, BufReader<TcpStream>), String> {
    let port = port_of(address)?;
    let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
        .map_err(|error| format!("no session answers on 127.0.0.1:{port} ({error})"))?;
    let _ = stream.set_nodelay(true);
    let mut reader = BufReader::new(stream.try_clone().map_err(|error| error.to_string())?);
    let auth = json!({"jsonrpc": "2.0", "id": 0, "method": "auth", "params": {"token": token.trim()}});
    let mut writer = &stream;
    writeln!(writer, "{auth}").map_err(|error| format!("the session closed the connection ({error})"))?;
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|error| error.to_string())?;
    let answer: Value = serde_json::from_str(&line).unwrap_or_default();
    match answer.get("result") {
        Some(_) => Ok((stream, reader)),
        None => Err(format!(
            "the session refused the token in {from} ({})",
            answer["error"]["message"].as_str().unwrap_or("it closed the connection")
        )),
    }
}

/// `frost mcp --join ADDRESS --token-file PATH [--who NAME]`: serves MCP on the standard
/// streams for the session at `address` until the client closes them or the session ends.
pub(crate) fn join(
    session: &Session,
    who: Option<&str>,
    tag: Option<String>,
    mode: Option<String>,
) -> Result<(), RunError> {
    let (address, token, from) = match session {
        Session::At { address, token_file } => {
            let token = std::fs::read_to_string(token_file).map_err(|error| {
                let named = frost_platform::slashed(token_file);
                RunError::Join(address.clone(), format!("cannot read the token file {named} ({error})"))
            })?;
            (address.clone(), token.trim().to_owned(), frost_platform::slashed(token_file))
        }
        Session::File(file) => {
            let named = frost_platform::slashed(file);
            let (address, token) = from_file(file).map_err(|reason| RunError::Join(named.clone(), reason))?;
            (address, token, named)
        }
    };
    let address = address.as_str();
    let (writer, mut reader) = connect(address, &token, &from).map_err(|reason| match session {
        // A session's file that outlived it: said as what it is.
        Session::File(_) if reason.starts_with("no session answers") => RunError::Join(
            from.clone(),
            format!(
                "the session that wrote it is gone: {reason}. Start the game again; it writes the file anew"
            ),
        ),
        _ => RunError::Join(address.to_owned(), reason),
    })?;
    let (replies, queue) = mpsc::channel();
    let waiting = Arc::new(AtomicBool::new(false));
    {
        let (waiting, address) = (Arc::clone(&waiting), address.to_owned());
        thread::spawn(move || loop {
            let mut line = String::new();
            if !matches!(reader.read_line(&mut line), Ok(read) if read > 0) {
                // Nobody waits for a reply: nothing else would notice that the game is
                // gone until the agent next calls, so say it and go now.
                if !waiting.load(Ordering::SeqCst) {
                    eprintln!("frost mcp: {}", RunError::Ended(address));
                    // The status every error of `frost` exits with.
                    std::process::exit(2);
                }
                let _ = replies.send(None);
                return;
            }
            if replies.send(Some(line)).is_err() {
                return;
            }
        });
    }
    let mut joined = Joined {
        address: address.to_owned(),
        writer,
        replies: queue,
        waiting,
        sent: 0,
        said: false,
        named: who.is_some(),
        ended: false,
        tag: tag.or_else(|| std::env::var("FROST_HAND_TAG").ok()).filter(|tag| !tag.is_empty()),
        mode,
        opened: Default::default(),
    };
    if let Some(who) = who {
        joined.say(who, None);
    }
    let broke = |error: io::Error| RunError::Connection(error.to_string());
    let (stdin, mut stdout) = (io::stdin().lock(), io::stdout().lock());
    for line in stdin.lines() {
        let line = line.map_err(broke)?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = frost_remote::mcp_answer(&line, &mut joined) {
            writeln!(stdout, "{reply}").and_then(|()| stdout.flush()).map_err(broke)?;
        }
        if joined.ended {
            return Err(RunError::Ended(joined.address));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_joined_on_this_machine_only() {
        assert_eq!(port_of("127.0.0.1:4100"), Ok(4100));
        assert_eq!(port_of("localhost:4100"), Ok(4100));
        assert_eq!(port_of("4100"), Ok(4100));
        assert!(port_of("10.0.0.2:4100").unwrap_err().contains("not this machine"));
        assert!(port_of("127.0.0.1:http").unwrap_err().contains("not a port"));
    }
}
