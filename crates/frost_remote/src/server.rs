//! Transports: lines in, lines out, over any reader and writer, standard streams, one
//! local TCP client at a time, or standard streams with TCP clients beside them. Blocking `std` I/O only; there is no async runtime.

use std::hash::{BuildHasher, RandomState};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::catalogue::{self, Trust};
use crate::copies::{self, There, Way};
use crate::error::RemoteError;
use crate::hands::{Came, Connection, Given};
use crate::session::Session;
use crate::{mcp, rpc};

/// The longest line a server reads: far more than any command with a whole script in
/// it, far less than a way to fill memory. A longer one is refused (`E0425`) and ends the
/// connection, because what follows it cannot be told from its tail.
pub const LINE_MAX: usize = 8 << 20;
/// The longest first line a TCP client may send: the token's line and nothing more.
const HELLO_MAX: usize = 4 << 10;

/// How long a TCP client has to send its first line.
const HELLO_WAIT: Duration = Duration::from_secs(5);

/// Ends a connection so that what was last written to it arrives. Closing a socket
/// with bytes still unread makes the system reset it, and a reset can throw away the
/// refusal on its way to the client; so writing is ended first and what the client is
/// still sending is read and dropped, for a moment and up to a megabyte.
fn part(stream: &TcpStream) {
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let _ = io::copy(&mut stream.take(1 << 20), &mut io::sink());
}

/// The next connection's number. Every connection of the process has its own, so a
/// session knows which hand asks whatever transport it came by.
static CONNECTIONS: AtomicU64 = AtomicU64::new(1);

fn connection() -> Connection {
    CONNECTIONS.fetch_add(1, Ordering::Relaxed)
}

/// What reading one line gave.
enum Line {
    /// A line, without its line break.
    Text(String),
    /// More than the limit came before a line break. Nothing more is read.
    TooLong,
    /// The other side closed, or the bytes were not UTF-8.
    End,
}

/// Reads one line of `limit` bytes at most, never holding more than that in memory.
fn read_line(reader: &mut impl BufRead, limit: usize) -> io::Result<Line> {
    let mut bytes = Vec::new();
    reader.by_ref().take(limit as u64 + 1).read_until(b'\n', &mut bytes)?;
    if bytes.is_empty() {
        return Ok(Line::End);
    }
    if bytes.last() != Some(&b'\n') && bytes.len() > limit {
        return Ok(Line::TooLong);
    }
    while matches!(bytes.last(), Some(b'\n' | b'\r')) {
        bytes.pop();
    }
    Ok(String::from_utf8(bytes).map_or(Line::End, Line::Text))
}

/// One error as a reply line to a request whose id is not known.
fn refusal(error: &RemoteError, folder: &std::path::Path) -> String {
    serde_json::json!({"jsonrpc": "2.0", "id": null, "error": rpc::error_object(error, folder)}).to_string()
}

fn write_line(writer: &mut impl Write, line: &str) -> io::Result<()> {
    writer.write_all(line.as_bytes())?;
    writer.write_all(b"\n")?;
    writer.flush()
}

/// Which protocol a server speaks. Both are JSON-RPC 2.0, one message per line, and both
/// run the same catalogue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    /// The engine protocol: a method is a command name, such as `game.step`.
    Protocol,
    /// The Model Context Protocol: commands are tools, called through `tools/call`.
    Mcp,
}

/// A session being served: the game, the dialect spoken, and the trust class granted to
/// whoever connects.
pub struct Server {
    session: Session,
    dialect: Dialect,
    granted: Trust,
    /// Requests waiting to be answered: a `profile.spikes` with `wait_ms`, until a spike
    /// goes on past its `since` or the wait is over.
    parked: Vec<Parked>,
    /// Whether the game's saved files are taken in before each command
    /// ([`Server::taking_in`]).
    takes_in: bool,
    /// Whether the graphics device is still to be opened and its pipelines begun
    /// ([`Server::warming`]).
    warms: bool,
}

/// A request answered later, when what it waits for has come.
struct Parked {
    request: Request,
    since: u64,
    until: Instant,
    /// The profiler's news when it was last looked at for it.
    news: u64,
}

impl Server {
    /// Serves a session. Every command above `granted` is refused with `E0417`.
    pub fn new(session: Session, dialect: Dialect, granted: Trust) -> Self {
        Self { session, dialect, granted, parked: Vec::new(), takes_in: false, warms: false }
    }

    /// Opens the graphics device and begins the game's pipelines once the first request is
    /// answered ([`Session::warm`]): `frost serve`, whose first picture then waits for
    /// what is not built yet and no more, while `game.warm` says how far they are. A
    /// machine with no device is told so when a picture is asked for, as it was.
    pub fn warming(mut self) -> Self {
        self.warms = true;
        self
    }

    fn warm(&mut self) {
        if std::mem::take(&mut self.warms) {
            let _ = self.session.warm();
        }
    }

    /// Takes in the game's saved files before each command the session answers, as a
    /// copy takes in its folder's (`Session::take_in`): `frost serve`, where nothing else
    /// watches the files. A program that watches them itself (`frost dev`) leaves it off.
    pub fn taking_in(mut self) -> Self {
        self.takes_in = true;
        self
    }

    /// Answers one line. `None` means the line asks for no reply: a notification.
    ///
    /// Whatever the line holds, the server stays usable: a line that is not JSON, an
    /// unknown method, bad parameters and a command that fails are all answered with a
    /// JSON-RPC error.
    pub fn handle(&mut self, line: &str) -> Option<String> {
        self.handle_from(0, Came::Writes, line)
    }

    /// Answers one line of a connection: what it writes names the hand that connection
    /// said it is (`session.hello`).
    /// `came` is the token the connection sent first: the listener's, its read-only one,
    /// or a hand's own.
    fn handle_from(&mut self, connection: Connection, came: Came, line: &str) -> Option<String> {
        match self.answer(connection, came, line) {
            Ok(reply) => reply,
            // A copy answers on its own thread; this waits for it.
            Err(there) => {
                let (reply, answered) = mpsc::channel();
                there.send(self.dialect, self.granted, reply);
                answered.recv().ok().flatten()
            }
        }
    }

    /// Answers one line of a connection here, or says which copy is to answer it
    /// (`copies.rs`).
    fn answer(&mut self, connection: Connection, came: Came, line: &str) -> Result<Option<String>, There> {
        self.session.hands.enter(connection, came);
        match copies::way(&mut self.session, self.dialect, line) {
            Way::Here => {
                if self.takes_in {
                    self.session.take_in();
                }
            }
            Way::There(there) => return Err(there),
            Way::Refused(error) => {
                return Ok(rpc::answer(line, self.session.folder(), |_| Err(error)));
            }
        }
        let (session, granted) = (&mut self.session, self.granted);
        // What is asked of the picture is asked of the frame, not of this window.
        session.game.interface.in_place(&mut session.game.world);
        let folder = session.folder().to_owned();
        Ok(match self.dialect {
            Dialect::Protocol => rpc::answer(line, &folder, |request| {
                catalogue::call(session, granted, &request.method, &request.params)
            }),
            Dialect::Mcp => mcp::reply(rpc::answer(line, &folder, |request| {
                mcp::route(&mut mcp::Local { session, granted }, request)
            })),
        })
    }

    /// Carries out one queued request, or forgets a connection that closed. Says whether
    /// a request was answered.
    fn carry_out(&mut self, (connection, came, line, reply): Request) -> bool {
        // A long poll: kept, and answered by `wake` once there is something to say. Only
        // here, where the game goes on between requests; one served on its own streams
        // alone is answered at once.
        if let Some((since, wait)) = line.as_deref().and_then(crate::profiling::waits) {
            if !crate::profiling::spiked_since(since) {
                let until = Instant::now() + wait;
                let news = frost_profile::spike_news();
                self.parked.push(Parked { request: (connection, came, line, reply), since, until, news });
                return false;
            }
        }
        match line {
            Some(line) => {
                match self.answer(connection, came, &line) {
                    // The client may have gone; its reply is then dropped with its thread.
                    Ok(answer) => {
                        let _ = reply.send(answer);
                    }
                    // A copy answers it on its own thread, and the next request is
                    // taken here meanwhile.
                    Err(there) => there.send(self.dialect, self.granted, reply),
                }
                true
            }
            None => {
                self.session.hands.leave(connection);
                false
            }
        }
    }

    /// Answers the requests that were waiting and need wait no longer: a spike came, the
    /// wait is over, or the client went. Returns how many were answered.
    pub fn wake(&mut self) -> usize {
        if self.parked.is_empty() {
            return 0;
        }
        let (now, news) = (Instant::now(), frost_profile::spike_news());
        let mut ready = Vec::new();
        let mut at = 0;
        while at < self.parked.len() {
            let parked = &mut self.parked[at];
            let spiked = parked.news != news && crate::profiling::spiked_since(parked.since);
            parked.news = news;
            if spiked || now >= parked.until {
                ready.push(self.parked.swap_remove(at).request);
            } else {
                at += 1;
            }
        }
        let answered = ready.len();
        for (connection, came, line, reply) in ready {
            if let Some(line) = line {
                if let Ok(answer) = self.answer(connection, came, &line) {
                    let _ = reply.send(answer);
                }
            }
        }
        answered
    }

    /// The session it serves, to read.
    pub fn session_ref(&self) -> &Session {
        &self.session
    }

    /// The session being served.
    pub fn session(&mut self) -> &mut Session {
        &mut self.session
    }

    /// Where `session.token` writes a hand's join file: beside `beside` (the session's
    /// own join file), as `NAME.handN`, holding `said` (an object: the address, the game,
    /// the engine, the process) with the hand's token, tag and number. Each is written
    /// for this user alone and removed when the session is dropped. Until this is called
    /// `session.token` is refused in a sentence.
    pub fn hand_files(&mut self, beside: &std::path::Path, said: &serde_json::Value) {
        self.session.hands.files(beside, said);
    }

    /// Reads lines until the reader ends, writing one reply line for each request. Blank
    /// lines are skipped. Returns when the other side closes, or with the I/O error that
    /// broke the connection.
    ///
    /// A line longer than [`LINE_MAX`] is answered with `E0425` and ends the serving:
    /// it is never held in memory whole.
    pub fn serve(&mut self, reader: impl BufRead, writer: impl Write) -> io::Result<()> {
        let connection = connection();
        let served = self.serve_as(connection, Came::Writes, reader, writer);
        self.session.hands.leave(connection);
        served
    }

    fn serve_as(
        &mut self,
        connection: Connection,
        came: Came,
        mut reader: impl BufRead,
        mut writer: impl Write,
    ) -> io::Result<()> {
        loop {
            let line = match read_line(&mut reader, LINE_MAX)? {
                Line::Text(line) => line,
                Line::TooLong => {
                    let error = RemoteError::TooLong { limit: LINE_MAX };
                    return write_line(&mut writer, &refusal(&error, self.session.folder()));
                }
                Line::End => return Ok(()),
            };
            if line.trim().is_empty() {
                continue;
            }
            let reply = self.handle_from(connection, came, &line);
            // Nothing else marks time here, so one request is one profiler frame.
            frost_profile::end_frame();
            if let Some(reply) = reply {
                write_line(&mut writer, &reply)?;
            }
            self.warm();
        }
    }

    /// Serves standard input and output until input ends.
    pub fn serve_stdio(&mut self) -> io::Result<()> {
        let connection = connection();
        // The program that started this one: the editor, which alone sets a hand's mode.
        self.session.hands.editor(connection);
        let served = self.serve_as(connection, Came::Writes, io::stdin().lock(), io::stdout().lock());
        self.session.hands.leave(connection);
        served
    }

    /// Serves standard input and output and, beside them, any number of clients of
    /// `listener`, until input ends: for a program that started this one and talks to
    /// it on its streams, and lets another (a debug adapter) join the same game by the
    /// port. Every request is carried out here, on the thread that owns the session,
    /// one at a time in the order they arrive; each client's own are answered in order.
    pub fn serve_stdio_beside(&mut self, listener: Listener) -> io::Result<()> {
        let (requests, queue) = mpsc::channel::<Request>();
        self.session.hands.link(&listener.given);
        let streams = {
            let (requests, folder) = (requests.clone(), self.session.folder().to_owned());
            let streams = connection();
            self.session.hands.editor(streams);
            thread::spawn(move || {
                let (mut reader, mut writer) = (io::stdin().lock(), io::stdout());
                loop {
                    let line = match read_line(&mut reader, LINE_MAX)? {
                        Line::Text(line) => line,
                        Line::TooLong => {
                            let error = RemoteError::TooLong { limit: LINE_MAX };
                            return write_line(&mut writer, &refusal(&error, &folder));
                        }
                        Line::End => return Ok(()),
                    };
                    if line.trim().is_empty() {
                        continue;
                    }
                    let (reply, answered) = mpsc::channel();
                    if requests.send((streams, Came::Writes, Some(line), reply)).is_err() {
                        return Ok(());
                    }
                    if let Ok(Some(reply)) = answered.recv() {
                        write_line(&mut writer, &reply)?;
                    }
                }
            })
        };
        thread::spawn(move || {
            for stream in listener.socket.incoming().flatten() {
                let (requests, tokens) = (requests.clone(), listener.tokens());
                thread::spawn(move || forward(stream, &requests, &tokens));
            }
        });
        // Input ending is looked for between requests: this often, when none come.
        const LOOK: Duration = Duration::from_millis(20);
        while !streams.is_finished() {
            if let Ok(request) = queue.recv_timeout(LOOK) {
                if self.carry_out(request) {
                    frost_profile::end_frame();
                }
                self.warm();
            }
            self.wake();
        }
        streams.join().unwrap_or(Ok(()))
    }
}

/// A TCP port on this machine only. It is bound to 127.0.0.1 and there is no way to
/// bind it anywhere else.
///
/// The port is not enough to keep a web page out: a page open in a browser on this
/// machine can send bytes to any local port. So a listener has a token, made anew each
/// time one is opened and kept nowhere, and the first line of every connection must be
///
/// ```json
/// {"jsonrpc":"2.0","id":1,"method":"auth","params":{"token":"..."}}
/// ```
///
/// which is answered with `{"jsonrpc":"2.0","id":1,"result":{}}` (`{"read_only":true}` for
/// the read-only token, below). Any other first line
/// (a wrong token, a command, an HTTP request) is answered with `E0424` and the
/// connection is closed with nothing carried out. `auth` belongs to this transport, not
/// to the catalogue: standard streams have no token, because whoever holds them started
/// the server.
///
/// A listener has a second token, the read-only one: a connection that sends it instead
/// reads the game and changes nothing in it, whatever name or mode it says, until the
/// editor lets its hand (`session.mode`). An editor hands an agent that plans this one,
/// and the first only to one it lets change the game.
///
/// And the session gives each hand the editor asks one for a token of its own
/// (`session.token`): a connection that sends it is that hand, whatever it says next,
/// and changes the game or only reads it as the editor last set that hand's mode. The
/// answer to it is `{"hand":N}`. A token of that kind this session never gave (another
/// game's, or a session's that ended) is refused with `E0458`.
pub struct Listener {
    socket: TcpListener,
    token: String,
    read_token: String,
    /// The tokens the session it serves gave its hands.
    given: Given,
}

/// A listener's tokens: the one that may change the game, the read-only one, and each
/// hand's own.
#[derive(Clone)]
struct Tokens {
    write: String,
    read: String,
    hands: Given,
}

/// What every hand's token starts with: by it a token that is no hand's of this session
/// is told from a line that is no token at all.
const HAND: &str = "hand-";

/// A token for one hand of a session.
pub(crate) fn hand_token() -> String {
    format!("{HAND}{}", new_token())
}

impl Listener {
    /// Opens a port on 127.0.0.1. Port 0 asks the operating system for a free one.
    pub fn bind(port: u16) -> Result<Self, RemoteError> {
        let listen = |error: io::Error| RemoteError::Listen { port, reason: error.to_string() };
        let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(listen)?;
        Ok(Self { socket, token: new_token(), read_token: new_token(), given: Given::default() })
    }

    /// The port that was opened.
    pub fn port(&self) -> io::Result<u16> {
        Ok(self.socket.local_addr()?.port())
    }

    /// The token a client must send first: 32 hex digits, different for every listener.
    /// Whoever starts the server prints it beside the port.
    pub fn token(&self) -> &str {
        &self.token
    }

    /// The read-only token: a connection that sends it first changes nothing in the
    /// game (`E0447`) until the editor lets its hand. Different from [`Self::token`].
    pub fn read_token(&self) -> &str {
        &self.read_token
    }

    fn tokens(&self) -> Tokens {
        Tokens { write: self.token.clone(), read: self.read_token.clone(), hands: self.given.clone() }
    }

    /// Waits for one client and serves it until it disconnects. One client is served at
    /// a time; the game keeps its state between clients. A client that does not send the
    /// token first is refused and this returns.
    pub fn serve_next(&self, server: &mut Server) -> io::Result<()> {
        let (stream, _) = self.socket.accept()?;
        let mut reader = BufReader::new(stream.try_clone()?);
        server.session.hands.link(&self.given);
        let served = match admit(&stream, &mut reader, &self.tokens()) {
            Some(came) => {
                let connection = connection();
                let served = server.serve_as(connection, came, &mut reader, &stream);
                server.session.hands.leave(connection);
                served
            }
            None => Ok(()),
        };
        part(&stream);
        served
    }

    /// Accepts clients on a thread of its own and queues their requests, for a server
    /// whose loop has other work: a game running in a window. The thread only reads and
    /// writes lines; every request is carried out by [`Inbox::answer`], on the thread
    /// that owns the session. Any number of clients may be connected.
    pub fn into_inbox(self) -> Inbox {
        let (requests, queue) = mpsc::channel();
        let given = self.given.clone();
        thread::spawn(move || {
            for stream in self.socket.incoming().flatten() {
                let (requests, tokens) = (requests.clone(), self.tokens());
                // A client that breaks its connection ends its own thread and nothing else.
                thread::spawn(move || forward(stream, &requests, &tokens));
            }
        });
        Inbox { queue, given }
    }
}

/// One line from a client's connection, the token it came with, and where its reply
/// goes; no line when the connection closed.
type Request = (Connection, Came, Option<String>, Sender<Option<String>>);

/// Reads a client's lines one at a time: each is queued, and the next is read only when
/// its reply has been written, so one client's requests are answered in order.
/// The client must have sent the token first; a line over [`LINE_MAX`] is refused and
/// ends the connection.
fn forward(stream: TcpStream, requests: &Sender<Request>, tokens: &Tokens) {
    let connection = connection();
    forward_as(connection, stream, requests, tokens);
    // Whatever ended it, the session hears that this connection is gone.
    let _ = requests.send((connection, Came::Writes, None, mpsc::channel().0));
}

fn forward_as(
    connection: Connection,
    stream: TcpStream,
    requests: &Sender<Request>,
    tokens: &Tokens,
) -> Option<()> {
    let mut writer = stream.try_clone().ok()?;
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let Some(came) = admit(&stream, &mut reader, tokens) else {
        part(&stream);
        return None;
    };
    loop {
        let line = match read_line(&mut reader, LINE_MAX).ok()? {
            Line::Text(line) => line,
            Line::TooLong => {
                let error = RemoteError::TooLong { limit: LINE_MAX };
                let _ = write_line(&mut writer, &refusal(&error, std::path::Path::new("")));
                part(&stream);
                return None;
            }
            Line::End => return Some(()),
        };
        if line.trim().is_empty() {
            continue;
        }
        let (reply, answered) = mpsc::channel();
        requests.send((connection, came, Some(line), reply)).ok()?;
        if let Some(reply) = answered.recv().ok()? {
            write_line(&mut writer, &reply).ok()?;
        }
    }
}

/// A token for one listener: 128 bits as hex. `std` hands out no random bytes, but each
/// `RandomState` is keyed from the operating system's, so its hash of anything is as
/// hard to guess as the key.
fn new_token() -> String {
    let part = |salt: u8| RandomState::new().hash_one((salt, std::process::id(), Instant::now()));
    format!("{:016x}{:016x}", part(1), part(2))
}

/// Whether two texts are equal, in time that does not depend on where they first differ.
fn same(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    let mut differs = left.len() ^ right.len();
    for at in 0..left.len().max(right.len()) {
        differs |= usize::from(left.get(at).copied().unwrap_or(0) ^ right.get(at).copied().unwrap_or(0));
    }
    differs == 0
}

/// Reads a connection's first line and answers it: `Some` when it was `auth` with a
/// token, and the connection may go on, as the token it sent lets it.
/// Otherwise the refusal has been written and the connection is to be dropped.
///
/// The first line has five seconds to arrive: a client that connects and says nothing
/// does not hold a server that serves one client at a time.
fn admit(stream: &TcpStream, reader: &mut impl BufRead, tokens: &Tokens) -> Option<Came> {
    let mut writer = stream;
    let writer = &mut writer;
    let _ = stream.set_read_timeout(Some(HELLO_WAIT));
    let line = match read_line(reader, HELLO_MAX) {
        Ok(Line::Text(line)) => line,
        Ok(Line::TooLong | Line::End) | Err(_) => String::new(),
    };
    let _ = stream.set_read_timeout(None);
    let message: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
    let sent = message["params"]["token"].as_str();
    // Both are compared, so the time taken does not say which one was sent.
    let (write, read) =
        sent.map_or((false, false), |sent| (same(sent, &tokens.write), same(sent, &tokens.read)));
    // Every hand's is compared too, each whole: the hand whose token it is, if any.
    let hand = sent.and_then(|sent| {
        let given = tokens.hands.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        given.iter().fold(None, |found, (token, hand)| if same(sent, token) { Some(*hand) } else { found })
    });
    let came = match (write, read, hand) {
        (true, ..) => Some(Came::Writes),
        (_, true, _) => Some(Came::Reads),
        (.., Some(hand)) => Some(Came::Hand(hand)),
        _ => None,
    };
    if let Some(came) = came.filter(|_| message["method"] == "auth") {
        let id = &message["id"];
        // The answer to the first is as it always was; the others say what they are.
        let result = match came {
            Came::Writes => serde_json::json!({}),
            Came::Reads => serde_json::json!({"read_only": true}),
            Came::Hand(hand) => serde_json::json!({"hand": hand}),
        };
        let said = serde_json::json!({"jsonrpc": "2.0", "id": id, "result": result});
        return write_line(writer, &said.to_string()).ok().map(|()| came);
    }
    // A hand's token this session never gave is another session's: said apart, because
    // what to do about it is another thing.
    let stale = message["method"] == "auth" && sent.is_some_and(|sent| sent.starts_with(HAND));
    let error = if stale { RemoteError::HandToken } else { RemoteError::Token };
    let _ = write_line(writer, &refusal(&error, std::path::Path::new("")));
    None
}

/// Requests from TCP clients, waiting for the thread that owns the session.
pub struct Inbox {
    queue: Receiver<Request>,
    /// The tokens of the listener's hands, for the session that answers.
    given: Given,
}

impl Inbox {
    /// Answers the requests that are waiting, and returns how many. Having answered one,
    /// it waits a moment for the same client's next, so a client that sends request after
    /// request is not held to one per call; `budget` bounds the whole call. With nothing
    /// waiting it returns at once.
    pub fn answer(&self, server: &mut Server, budget: Duration) -> usize {
        // Longer than a round trip to a local client, far shorter than a frame.
        const NEXT: Duration = Duration::from_micros(300);
        server.session.hands.link(&self.given);
        server.wake();
        let started = Instant::now();
        let mut answered = 0;
        let mut next = self.queue.try_recv().ok();
        while let Some(request) = next {
            answered += usize::from(server.carry_out(request));
            next = match started.elapsed() < budget {
                true => self.queue.recv_timeout(NEXT).ok(),
                false => None,
            };
        }
        answered
    }
}
