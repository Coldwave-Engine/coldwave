//! The engine a debug adapter talks to: a `frost dev` or `frost serve` on a local port,
//! one that is running already or one started here.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::Duration;

use serde_json::{json, Value};

/// How long the engine has to answer one command. A step of a game is far shorter; a
/// reload of every script of a large one is not.
const ANSWER: Duration = Duration::from_secs(30);

/// A connection to an engine's protocol port: one command out, one answer in.
pub(crate) struct Engine {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    sent: u64,
}

impl Engine {
    /// Connects to the port on this machine and sends the token.
    pub(crate) fn connect(port: u16, token: &str) -> Result<Self, String> {
        let refused = |error: std::io::Error| {
            format!("no engine answers on 127.0.0.1:{port}: {error}. Start one with `frost dev GAME.toml`; it prints its port and token.")
        };
        let writer = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).map_err(refused)?;
        writer.set_read_timeout(Some(ANSWER)).map_err(refused)?;
        let _ = writer.set_nodelay(true);
        let reader = BufReader::new(writer.try_clone().map_err(refused)?);
        let mut engine = Self { reader, writer, sent: 0 };
        engine.call("auth", &json!({"token": token}))?;
        Ok(engine)
    }

    /// Sends one command and returns its result, or the engine's error message.
    pub(crate) fn call(&mut self, method: &str, params: &Value) -> Result<Value, String> {
        self.sent += 1;
        let request = json!({"jsonrpc": "2.0", "id": self.sent, "method": method, "params": params});
        let gone = |error: std::io::Error| format!("the engine is gone: {error}");
        writeln!(self.writer, "{request}").map_err(gone)?;
        let mut line = String::new();
        if self.reader.read_line(&mut line).map_err(gone)? == 0 {
            return Err("the engine is gone: it closed the connection".to_owned());
        }
        let mut reply: Value = serde_json::from_str(&line)
            .map_err(|error| format!("the engine sent what is not JSON: {error}"))?;
        match reply.get("error") {
            Some(error) => Err(error["message"].as_str().unwrap_or("an error with no message").to_owned()),
            None => Ok(reply["result"].take()),
        }
    }
}

/// Starts an engine for `game` on a port of its choosing and returns it with its port,
/// its token and the rest of what it prints. `window` opens the game in a window that
/// runs by itself (`frost dev`); without it the game is served with nothing stepping it
/// (`frost serve`).
pub(crate) fn start(
    game: &Path,
    window: bool,
) -> Result<(Child, u16, String, BufReader<ChildStdout>), String> {
    let verb = if window { "dev" } else { "serve" };
    let failed = |reason: String| format!("`frost {verb}` did not start: {reason}");
    let program = std::env::current_exe().map_err(|error| failed(error.to_string()))?;
    let mut command = Command::new(program);
    command.arg(verb).arg(game).args(["--port", "0"]);
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|error| failed(error.to_string()))?;
    let mut printed = BufReader::new(child.stdout.take().ok_or_else(|| failed("it has no output".into()))?);
    // Away from a terminal the address is the first line an engine prints.
    let mut line = String::new();
    let _ = printed.read_line(&mut line);
    let mut words = line.split_whitespace();
    let address = match (words.next(), words.next(), words.next(), words.next(), words.next()) {
        (Some("listening"), Some("on"), Some(address), Some("token"), Some(token)) => {
            address.rsplit(':').next().and_then(|port| port.parse::<u16>().ok()).zip(Some(token.to_owned()))
        }
        _ => None,
    };
    let Some((port, token)) = address else {
        // It ended instead: why is the last line of its standard error.
        let _ = child.kill();
        let said = child.wait_with_output().map(|output| output.stderr).unwrap_or_default();
        let said = String::from_utf8_lossy(&said);
        let why = said.lines().rev().find(|line| !line.trim().is_empty() && !line.starts_with('{'));
        return Err(failed(why.unwrap_or("it printed no address").trim().to_owned()));
    };
    Ok((child, port, token, printed))
}
