//! Hands: who is connected to a session, and what each has done to the game. A
//! connection says who it is once (`session.hello`) and is a hand from then on: every
//! write it makes names that hand, so blame can say "the agent Claude" and not only "a
//! client". A connection that never says is hand 0, "a client", as before there were
//! hands. The session keeps its hands for its whole life, and the same name coming back
//! on a new connection is the same hand again, so what blame says stays true across a
//! reconnect.
//!
//! A name is only what a connection says. A hand the editor asked a token for
//! (`session.token`) is known by that token instead: whoever sends it is that hand,
//! under any name and on any connection, and no other connection is. So the mode the
//! editor sets that hand holds everything that joins by its token, at once.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{json, Map, Value};

use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

/// How many of the hands' changes `session.writes` keeps: the latest.
pub(crate) const WRITES_KEPT: usize = 4096;

/// The longest name a hand may have, in characters.
const LONGEST: usize = 64;

/// The modes a hand can be in, as the editor names them. The engine holds one: a hand
/// that is planning reads and does not change the game. The others are the editor's.
const MODES: [&str; 4] = ["plan", "ask", "trial", "free"];

/// The commands that change what the game is, as `last_change` counts them.
const CHANGES: [&str; 7] =
    ["script.reload", "world.set", "world.spawn", "world.despawn", "scene.load", "tuning.set", "save.set"];

/// The commands that move the game to another step, as `clock` counts them.
const CLOCK: [&str; 5] = ["game.step", "game.seek", "game.reset", "game.try", "game.restore"];

/// The commands that can play the game to the end of its recording, as `last_run`
/// counts them.
const RUNS: [&str; 3] = ["game.step", "game.seek", "game.try"];

/// A connection: 0 is the session's standard streams, the rest are numbered as they
/// connect.
pub type Connection = u64;

/// The token a connection sent first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Came {
    /// The listener's own, or none at all (standard streams): it may change the game.
    Writes,
    /// The listener's read-only one.
    Reads,
    /// A hand's own: the connection is that hand.
    Hand(u32),
}

/// The tokens a session gave its hands, each with its hand: kept where the threads that
/// admit a listener's connections read them.
pub(crate) type Given = Arc<Mutex<Vec<(String, u32)>>>;

/// Where the hands' join files are written, what each says beside its token, and the
/// ones written so far, as written. They go when the session does.
struct Files {
    beside: PathBuf,
    said: Map<String, Value>,
    written: Vec<(PathBuf, String)>,
}

impl Drop for Files {
    fn drop(&mut self) {
        // Gone with the session, unless something else has written it since.
        for (file, text) in &self.written {
            if std::fs::read(file).is_ok_and(|now| now == text.as_bytes()) {
                let _ = std::fs::remove_file(file);
            }
        }
    }
}

/// One hand: someone who said who they are.
struct Hand {
    who: String,
    agent: bool,
    model: Option<String>,
    /// The step it first said hello at.
    since: u64,
    /// How many writing commands it has carried out.
    writes: u64,
    last_write: Option<Value>,
    last_change: Option<Value>,
    /// The editor's own name for what this hand is doing, as it last said.
    tag: Option<String>,
    last_run: Option<Run>,
    /// One of [`MODES`]: "free" until said.
    mode: &'static str,
    /// Whether the editor's `session.mode` last let it change the game: what a connection
    /// with the read-only token needs to.
    lifted: bool,
    /// Whether the editor gave it a token of its own (`session.token`): then only a
    /// connection that sent that token is this hand, and no name is.
    own_token: bool,
}

/// A run to the end of the recording.
struct Run {
    to_step: u64,
    /// The world's checksum there; `None` past the recording's end when the command
    /// that moved the game left its checksum out (`game.step {checksum: false}`).
    checksum: Option<u64>,
    /// Whether only the recording had moved the game, from step 0: then the run can be
    /// held to what the project records.
    pure: bool,
    n: u64,
}

/// What a command did that only the session can tell, for [`Hands::did`].
#[derive(Default)]
pub(crate) struct Done {
    /// The game stands at the end of its recording: the step, the world's checksum, and
    /// whether only the recording moved it there.
    pub(crate) reached: Option<(u64, Option<u64>, bool)>,
    /// For a script's new code: the first line, from 1, that is not as it was.
    pub(crate) line: Option<usize>,
}

/// The hands of a session, and whose request is being carried out now.
#[derive(Default)]
pub(crate) struct Hands {
    /// Hand `n` is `list[n - 1]`.
    list: Vec<Hand>,
    /// The hand of each open connection that said hello.
    of: BTreeMap<Connection, u32>,
    /// The connection whose request is being carried out, and its hand (0 for none).
    connection: Connection,
    hand: u32,
    /// Whether that connection came with the read-only token.
    reads: bool,
    /// Whether it came with a hand's own token: it is that hand whatever it says.
    bound: bool,
    /// The hands' tokens, as the listener that serves this session reads them.
    given: Option<Given>,
    /// Where the hands' join files go, once the program that serves the session said.
    files: Option<Files>,
    /// One count for the session of the changes kept: tells their order.
    n: u64,
    /// Who last moved the game to another step, whatever their hand.
    clock: Option<Value>,
    /// What a run to the end came to, held to the project's checksum, by its step and
    /// world checksum: `None` where that cannot be told.
    verdicts: BTreeMap<(u64, u64), Option<bool>>,
    /// The code a command last gave a script, with the number of that reload: what the
    /// next reload's `line` is told against.
    sources: BTreeMap<String, (u64, String)>,
    /// Every change of every hand, the latest [`WRITES_KEPT`], oldest first: each as
    /// last_change says it, with its hand and when, for `session.writes`.
    writes: std::collections::VecDeque<Value>,
    /// When the first change was kept: what `at_ms` counts from.
    began: Option<std::time::Instant>,
    /// The connection on the session's standard streams, when it is served on them: the
    /// program that started it, the editor. Only it and a program that holds the session
    /// itself (connection 0) change a hand's mode once said.
    editor: Option<Connection>,
    /// The groups of MCP tools each connection opened beyond the core (`tools.more`).
    opened: BTreeMap<Connection, std::collections::BTreeSet<String>>,
}

impl Hands {
    /// The groups of MCP tools the connection being served opened (`tools.more`).
    pub(crate) fn opened(&mut self) -> &mut std::collections::BTreeSet<String> {
        self.opened.entry(self.connection).or_default()
    }

    /// The hand of the request being carried out: 0 when its connection never said.
    pub(crate) fn current(&self) -> u32 {
        self.hand
    }

    /// Who hand `hand` is, and whether an agent: `None` for hand 0 and a hand unknown.
    pub(crate) fn who(&self, hand: u32) -> Option<(&str, bool)> {
        let hand = self.list.get((hand as usize).checked_sub(1)?)?;
        Some((&hand.who, hand.agent))
    }

    /// Whether the request being carried out is a planning hand's: then it may only read.
    pub(crate) fn planning(&self) -> bool {
        self.mode(self.hand) == Some("plan") || (self.reads && !self.lifted(self.hand))
    }

    /// Whether the editor let hand `hand` change the game.
    fn lifted(&self, hand: u32) -> bool {
        (hand as usize).checked_sub(1).and_then(|at| self.list.get(at)).is_some_and(|hand| hand.lifted)
    }

    /// The mode of hand `hand`: `None` for hand 0 and a hand unknown.
    pub(crate) fn mode(&self, hand: u32) -> Option<&'static str> {
        Some(self.list.get((hand as usize).checked_sub(1)?)?.mode)
    }

    /// Hand `hand`, known by its tag until it says who it is, goes by `who` (the name its copy
    /// kept for it from an earlier session).
    pub(crate) fn known_as(&mut self, hand: u32, who: &str) {
        let Some(hand) = (hand as usize).checked_sub(1).and_then(|at| self.list.get_mut(at)) else { return };
        if hand.tag.as_deref() == Some(hand.who.as_str()) {
            who.clone_into(&mut hand.who);
        }
    }

    /// The hand given a token of its own for `tag` (`session.token`, `copy.make {for}`).
    pub(crate) fn tagged(&self, tag: &str) -> Option<u32> {
        let at = self.list.iter().position(|hand| hand.own_token && hand.tag.as_deref() == Some(tag))?;
        Some(at as u32 + 1)
    }

    /// The session's join files, its own and each hand's: what a copy never takes from
    /// the game's folder, nor a landing or a rebase from one to the other (`copies.rs`).
    pub(crate) fn join_files(&self) -> Vec<PathBuf> {
        let Some(files) = &self.files else { return Vec::new() };
        std::iter::once(files.beside.clone())
            .chain(files.written.iter().map(|(file, _)| file.clone()))
            .collect()
    }

    /// Whether the request being carried out is the owner's: it came by the session's
    /// own token (or the standard streams), not the read-only one or a hand's own. The
    /// owner makes, names and drops copies (`copies.rs`).
    pub(crate) fn owner(&self) -> bool {
        !self.reads && !self.bound
    }

    /// In a copy's session: the request being carried out is hand `hand`'s of the game's
    /// session, `who` it said it is there, so that what it writes in the copy names it.
    pub(crate) fn stand_in(&mut self, hand: u32, who: Option<(&str, bool)>) {
        (self.connection, self.reads, self.bound, self.hand) = (1, false, hand > 0, hand);
        let Some(at) = (hand as usize).checked_sub(1) else { return };
        while self.list.len() <= at {
            self.list.push(Hand {
                who: String::new(),
                agent: false,
                model: None,
                since: 0,
                writes: 0,
                last_write: None,
                last_change: None,
                tag: None,
                last_run: None,
                mode: "free",
                lifted: false,
                own_token: true,
            });
        }
        if let Some((who, agent)) = who {
            who.clone_into(&mut self.list[at].who);
            self.list[at].agent = agent;
        }
    }

    /// The session is served on its standard streams as `connection`.
    pub(crate) fn editor(&mut self, connection: Connection) {
        self.editor = Some(connection);
    }

    /// Whether the request being carried out is the editor's.
    fn editors(&self) -> bool {
        self.connection == 0 || self.editor == Some(self.connection)
    }

    /// Before a request of `connection` is carried out; `came` is the token it sent.
    pub(crate) fn enter(&mut self, connection: Connection, came: Came) {
        self.connection = connection;
        self.reads = came == Came::Reads;
        // A hand's token is the hand, before it says anything and whatever it says.
        let own = match came {
            Came::Hand(hand) if self.list.len() >= hand as usize && hand > 0 => Some(hand),
            _ => None,
        };
        self.bound = own.is_some();
        if let Some(hand) = own {
            self.of.insert(connection, hand);
        }
        self.hand = self.of.get(&connection).copied().unwrap_or(0);
    }

    /// The listener that serves this session keeps the hands' tokens in `given`. Tokens
    /// given while another listener served it are known to this one too.
    pub(crate) fn link(&mut self, given: &Given) {
        if self.given.as_ref().is_some_and(|linked| Arc::ptr_eq(linked, given)) {
            return;
        }
        if let Some(before) = self.given.replace(given.clone()) {
            let before = before.lock().unwrap_or_else(PoisonError::into_inner).clone();
            given.lock().unwrap_or_else(PoisonError::into_inner).extend(before);
        }
    }

    /// Where `session.token` writes a hand's join file: see `Server::hand_files`.
    pub(crate) fn files(&mut self, beside: &Path, said: &Value) {
        let said = said.as_object().cloned().unwrap_or_default();
        self.files = Some(Files { beside: beside.to_owned(), said, written: Vec::new() });
    }

    /// The hand a name said on a connection is: never one with a token of its own.
    fn named(&self, who: &str) -> Option<u32> {
        self.list.iter().position(|hand| !hand.own_token && hand.who == who).map(|at| at as u32 + 1)
    }

    /// A connection closed: its hand stays, no longer connected through it.
    pub(crate) fn leave(&mut self, connection: Connection) {
        self.of.remove(&connection);
        self.opened.remove(&connection);
    }

    /// The connection being served says who it is: the hand that name already has, or a
    /// new one. Says nothing of whether the arguments are good: see [`hello`].
    pub(crate) fn say(
        &mut self,
        who: &str,
        agent: bool,
        model: Option<&str>,
        tag: Option<&str>,
        mode: Option<&'static str>,
        step: u64,
    ) -> u32 {
        // A connection that came with a hand's token names that hand, and no other.
        let known = if self.bound { Some(self.hand) } else { self.named(who) };
        let hand =
            match known.and_then(|hand| Some((hand, self.list.get_mut((hand as usize).checked_sub(1)?)?))) {
                Some((number, hand)) => {
                    hand.agent = agent;
                    hand.mode = mode.unwrap_or(hand.mode);
                    hand.model = model.map(str::to_owned).or(hand.model.take());
                    if hand.own_token {
                        // Its tag is the one its token was given for.
                        who.clone_into(&mut hand.who);
                    } else {
                        hand.tag = tag.map(str::to_owned).or(hand.tag.take());
                    }
                    number
                }
                None => {
                    let (model, tag) = (model.map(str::to_owned), tag.map(str::to_owned));
                    let (writes, last_write, last_change, last_run) = (0, None, None, None);
                    self.list.push(Hand {
                        who: who.to_owned(),
                        agent,
                        model,
                        since: step,
                        writes,
                        last_write,
                        last_change,
                        tag,
                        last_run,
                        mode: mode.unwrap_or("free"),
                        lifted: false,
                        own_token: false,
                    });
                    self.list.len() as u32
                }
            };
        self.of.insert(self.connection, hand);
        self.hand = hand;
        hand
    }

    /// After a command of the current hand succeeded: counts a write, and keeps what it
    /// changed. `params` are the command's, `result` its answer.
    pub(crate) fn did(
        &mut self,
        command: &str,
        writes: bool,
        params: &Map<String, Value>,
        result: &Value,
        step: u64,
        done: Done,
    ) {
        if CLOCK.contains(&command) {
            self.n += 1;
            let to = result.get("step").cloned().unwrap_or(json!(step));
            self.clock = Some(json!({"hand": self.hand, "what": command, "step": to, "n": self.n}));
        }
        let Some(hand) = (self.hand as usize).checked_sub(1).and_then(|at| self.list.get_mut(at)) else {
            return;
        };
        if let Some((to_step, checksum, pure)) = done.reached.filter(|_| RUNS.contains(&command)) {
            self.n += 1;
            hand.last_run = Some(Run { to_step, checksum, pure, n: self.n });
        }
        if !writes {
            return;
        }
        hand.writes += 1;
        if command == "world.set" {
            // As the client named them: an entity by its name when it gave one.
            let part = |key: &str| params.get(key).or(result.get(key)).cloned().unwrap_or(Value::Null);
            hand.last_write = Some(json!({
                "entity": part("entity"), "component": part("component"), "field": part("field"), "step": step,
            }));
        }
        if CHANGES.contains(&command) {
            // What it changed, by the name a person knows it by.
            let name = ["name", "entity", "slot"].iter().find_map(|key| params.get(*key));
            // An entity made without a name is known by its id.
            let named = name.filter(|name| name.as_str() != Some(""));
            let name = match command {
                "world.spawn" => named.or(result.get("entity")),
                _ => name,
            };
            self.n += 1;
            let name = name.cloned().unwrap_or(Value::Null);
            let change = json!({"what": command, "name": name, "line": done.line, "step": step, "n": self.n, "mode": hand.mode});
            let began = *self.began.get_or_insert_with(std::time::Instant::now);
            let mut kept = change.clone();
            kept["hand"] = json!(self.hand);
            kept["at_ms"] = json!(began.elapsed().as_secs_f64() * 1000.0);
            if self.writes.len() == WRITES_KEPT {
                self.writes.pop_front();
            }
            self.writes.push_back(kept);
            hand.last_change = Some(change);
        }
    }

    fn connected(&self, hand: u32) -> bool {
        self.of.values().any(|of| *of == hand)
    }
}

/// `session.hello`.
pub(crate) fn hello(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let refuse = |problem: String| RemoteError::BadParams { command: "session.hello".into(), problem };
    let who = args.text("who").trim();
    if who.is_empty() {
        return Err(refuse(
            "\"who\" is empty: send the name a person knows this client by, such as \"Claude\" or \"Ana\"."
                .into(),
        ));
    }
    if who.chars().count() > LONGEST {
        return Err(refuse(format!(
            "\"who\" is longer than {LONGEST} characters: send a name, not a sentence."
        )));
    }
    let agent = match args.text("kind") {
        "agent" => true,
        "person" => false,
        other => {
            return Err(refuse(format!(
                "\"kind\" is \"{other}\": send \"person\" for someone at the editor or \"agent\" for a program that acts for one."
            )))
        }
    };
    let model = Some(args.text("model")).filter(|model| !model.is_empty());
    let tag = Some(args.text("tag")).filter(|tag| !tag.is_empty());
    if tag.is_some_and(|tag| tag.chars().count() > LONGEST) {
        return Err(refuse(format!(
            "\"tag\" is longer than {LONGEST} characters: send the editor's short name for the task."
        )));
    }
    let mode = match args.text("mode") {
        "" => None,
        said => Some(*MODES.iter().find(|mode| **mode == said).ok_or_else(|| {
            refuse(format!("\"mode\" is \"{said}\": send \"plan\", \"ask\", \"trial\" or \"free\"."))
        })?),
    };
    // A planning hand stays planning, whatever name its connection says next or whoever
    // comes back under its name, until the editor changes it (session.mode). A connection
    // with the read-only token plans under any name the editor has not let, and leaves the
    // mode of a hand it names as it is: the token holds it, not the hand.
    let hands = &session.hands;
    let named = if hands.bound { Some(hands.hand) } else { hands.named(who) };
    let reading = hands.reads && !named.is_some_and(|hand| hands.lifted(hand));
    let held = hands.planning() && !hands.reads || named.is_some_and(|hand| hands.mode(hand) == Some("plan"));
    let held = (held || reading) && !hands.editors();
    if held && mode.is_some_and(|mode| mode != "plan") {
        return Err(RemoteError::ModeHeld { asked: "session.hello".into() });
    }
    let mode = mode.or((held && !reading).then_some("plan"));
    let step = session.steps();
    let hand = session.hands.say(who, agent, model, tag, mode, step);
    crate::copies::said_who(session, hand, who);
    // The mode it acts in on this connection.
    let mode = if session.hands.planning() { Some("plan") } else { session.hands.mode(hand) };
    Ok(json!({"hand": hand, "who": who, "kind": if agent { "agent" } else { "person" }, "mode": mode}))
}

/// `session.mode`: the editor sets a hand's mode.
pub(crate) fn mode(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    if !session.hands.editors() {
        return Err(RemoteError::ModeHeld { asked: "session.mode".into() });
    }
    let refuse = |problem: String| RemoteError::BadParams { command: "session.mode".into(), problem };
    let number = args.get("hand").and_then(Value::as_u64).unwrap_or_default();
    let known = session.hands.list.len();
    let Some(hand) = (number as usize).checked_sub(1).and_then(|at| session.hands.list.get_mut(at)) else {
        return Err(refuse(format!(
            "no hand {number}: {known} have said who they are; session.hands lists them, from 1."
        )));
    };
    let said = args.text("mode");
    hand.mode = MODES.iter().find(|mode| **mode == said).ok_or_else(|| {
        refuse(format!("\"mode\" is \"{said}\": send \"plan\", \"ask\", \"trial\" or \"free\"."))
    })?;
    hand.lifted = hand.mode != "plan";
    Ok(json!({"hand": number, "who": hand.who, "mode": hand.mode}))
}

/// `session.token`: the editor gives the hand of a tag a token of its own, in a join file.
pub(crate) fn token(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    if !session.hands.editors() {
        return Err(RemoteError::ModeHeld { asked: "session.token".into() });
    }
    let refuse = |problem: String| RemoteError::BadParams { command: "session.token".into(), problem };
    let tag = args.text("tag").trim();
    if tag.is_empty() || tag.chars().count() > LONGEST {
        return Err(refuse(format!(
            "\"tag\" is empty or longer than {LONGEST} characters: send the editor's short name for the conversation or task this hand is."
        )));
    }
    let mode = mode_said(args, "session.token")?;
    // A tag given a copy works in that copy or nowhere, whichever session of the game it asks;
    // the answer says which world the token acts on (`copy`, null for the game).
    let held = Some(args.text("copy")).filter(|copy| !copy.is_empty());
    let (number, file, copy) = match crate::copies::token_for(session, tag, held, mode)? {
        Some((number, file, copy)) => (number, file, Some(copy)),
        None => {
            let (number, file) = give(session, tag, mode, "session.token")?;
            (number, file, None)
        }
    };
    let mode = session.hands.mode(number);
    Ok(json!({"tag": tag, "hand": number, "mode": mode, "file": file, "copy": copy}))
}

/// The mode a command's `mode` names: `None` when it was left out, refused when it is
/// none of [`MODES`].
pub(crate) fn mode_said(args: &Args, command: &str) -> Result<Option<&'static str>, RemoteError> {
    match args.text("mode") {
        "" => Ok(None),
        said => MODES.iter().find(|mode| **mode == said).copied().map(Some).ok_or_else(|| {
            RemoteError::BadParams {
                command: command.into(),
                problem: format!("\"mode\" is \"{said}\": send \"plan\", \"ask\", \"trial\" or \"free\"."),
            }
        }),
    }
}

/// Gives the hand of `tag` a token of its own, made the first time and the same after,
/// in its mode `mode` when one is said, and writes its join file beside the session's:
/// the hand's number and the file, as named. What `session.token` and `copy.make
/// {for}` do; `command` is which, for a refusal to name.
pub(crate) fn give(
    session: &mut Session,
    tag: &str,
    mode: Option<&'static str>,
    command: &str,
) -> Result<(u32, String), RemoteError> {
    let refuse = |problem: String| RemoteError::BadParams { command: command.into(), problem };
    let step = session.steps();
    let hands = &mut session.hands;
    let (Some(given), Some(files)) = (hands.given.clone(), hands.files.as_mut()) else {
        return Err(refuse(
            "this session writes no join files: a hand's token is given by a session agents join, started with `frost serve GAME.toml --join-file PATH`.".into(),
        ));
    };
    let known = hands.list.iter().position(|hand| hand.own_token && hand.tag.as_deref() == Some(tag));
    let number = match known {
        Some(at) => at as u32 + 1,
        None => {
            // Known by its tag until it says who it is.
            hands.list.push(Hand {
                who: tag.to_owned(),
                agent: true,
                model: None,
                since: step,
                writes: 0,
                last_write: None,
                last_change: None,
                tag: Some(tag.to_owned()),
                last_run: None,
                mode: "free",
                lifted: false,
                own_token: true,
            });
            let number = hands.list.len() as u32;
            given.lock().unwrap_or_else(PoisonError::into_inner).push((crate::server::hand_token(), number));
            number
        }
    };
    let hand = &mut hands.list[number as usize - 1];
    hand.mode = mode.unwrap_or(hand.mode);
    let token = given
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|(_, of)| *of == number)
        .map(|(token, _)| token.clone());
    // The session's own file says both of its tokens; a hand's says its one.
    let mut said = files.said.clone();
    said.remove("read_token");
    said.extend([
        ("token".to_owned(), json!(token)),
        ("read_only".to_owned(), json!(false)),
        ("tag".to_owned(), json!(tag)),
        ("hand".to_owned(), json!(number)),
    ]);
    let name = files.beside.file_name().and_then(|name| name.to_str()).unwrap_or("session");
    let file = files.beside.with_file_name(format!("{name}.hand{number}"));
    let text = Value::Object(said).to_string() + "\n";
    let named = frost_platform::slashed(&file);
    frost_platform::write_private(&file, text.as_bytes()).map_err(|error| {
        refuse(format!("the hand's join file {named} could not be written ({error}): nothing was given; ask again once the folder can be written."))
    })?;
    files.written.retain(|(written, _)| *written != file);
    files.written.push((file, text));
    Ok((number, named))
}

/// `session.hands`.
pub(crate) fn hands(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    // A run to the end that only the recording moved is held to the project's checksum
    // once, the first time it is asked about.
    let asked: Vec<(u64, u64)> = session
        .hands
        .list
        .iter()
        .filter_map(|hand| hand.last_run.as_ref().filter(|run| run.pure))
        .filter_map(|run| Some((run.to_step, run.checksum?)))
        .filter(|key| !session.hands.verdicts.contains_key(key))
        .collect();
    for (to_step, checksum) in asked {
        let verdict = held(session, to_step, checksum);
        session.hands.verdicts.insert((to_step, checksum), verdict);
    }
    let hands = &session.hands;
    let listed: Vec<Value> = hands
        .list
        .iter()
        .enumerate()
        .map(|(at, hand)| {
            let number = at as u32 + 1;
            json!({
                "hand": number,
                "who": hand.who,
                "kind": if hand.agent { "agent" } else { "person" },
                "model": hand.model,
                "connected": hands.connected(number),
                "since": hand.since,
                "writes": hand.writes,
                "last_write": hand.last_write,
                "last_change": hand.last_change,
                "tag": hand.tag,
                "mode": hand.mode,
                "last_run": hand.last_run.as_ref().map(|run| {
                    let matches = match (run.pure, run.checksum) {
                        (true, Some(checksum)) => hands.verdicts.get(&(run.to_step, checksum)).copied().flatten(),
                        _ => None,
                    };
                    let checksum = run.checksum.map(|checksum| format!("{checksum:016x}"));
                    json!({"to_step": run.to_step, "checksum": checksum, "matches_replay": matches, "n": run.n})
                }),
            })
        })
        .collect();
    Ok(json!({"step": session.steps(), "hands": listed, "clock": hands.clock}))
}

/// `session.writes`.
pub(crate) fn writes(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let hands = &session.hands;
    let only = args.get("hand").and_then(Value::as_u64);
    let since = args.get("since").and_then(Value::as_u64).unwrap_or(0);
    let first = hands.writes.front().and_then(|change| change["n"].as_u64());
    let listed: Vec<&Value> = hands
        .writes
        .iter()
        .filter(|change| change["n"].as_u64() >= Some(since))
        .filter(|change| only.is_none_or(|only| change["hand"].as_u64() == Some(only)))
        .collect();
    // Changes older than the ones kept that the asker had not seen are gone.
    let missed = first.filter(|first| since > 0 && since < *first).map(|first| first - since);
    Ok(json!({
        "step": session.steps(),
        "writes": listed,
        "next": hands.n + 1,
        "kept": WRITES_KEPT,
        "missed": missed,
    }))
}

/// Whether a run that only the recording moved, standing at `to_step` with world
/// checksum `world`, comes to the run checksum the project records: `None` when that
/// cannot be told (no `replay`, another step, or the game's files changed since, so
/// that playing it again makes another run).
fn held(session: &Session, to_step: u64, world: u64) -> Option<bool> {
    let replay = session.replay()?.clone();
    if to_step != replay.steps {
        return None;
    }
    // A project from before runs were summed records its last world alone.
    if replay.checkpoints.is_none() {
        return Some(world == replay.checksum);
    }
    // The session folds no run checksum as it plays (a seek starts from a keyframe): the
    // run is played again aside, from the files, and must come to the same world.
    let mut aside = session.aside(false).ok()?;
    let mut run = crate::RunSum::new();
    run.add(aside.checksum());
    while aside.steps() < to_step {
        aside.step_recorded().ok()?;
        run.add(aside.checksum());
    }
    (aside.checksum() == world).then(|| run.get() == replay.checksum)
}

impl Session {
    /// Where the random source stands: two games whose sources stand at `a` and `b` drew
    /// `(b - a) * 0x9E37_79B9_7F4A_7C15⁻¹` numbers apart (`frost_core::Rng`'s steps), modulo
    /// 2^64. What a test of a change counts draws with.
    pub fn random_stands(&self) -> u64 {
        self.game.world.rng_state()
    }
}

/// The last step of the game's recording: its `replay`'s, or where its recorded input
/// ends.
fn last_step(session: &Session) -> u64 {
    session.replay().map_or_else(|| session.game.recorded_end(), |replay| replay.steps)
}

/// What only the session can tell of a command that succeeded, for [`Hands::did`]:
/// whether it left the game at the end of its recording, and for a script's new code
/// the first line that is not as `before`, the code it replaced. `result` is the
/// command's answer, when there is one to read.
///
/// The world's checksum at the run's end is the one the answer gave, when it gave one,
/// so the whole world is not read twice. A client that played on past the end and left
/// the step's checksum out (`game.step {checksum: false}`, a client that only shows the
/// game) does not have it worked out here either, at every request: only at the
/// recording's last step itself, which is what a run is held to the project by.
pub(crate) fn done(
    session: &Session,
    command: &str,
    params: &Map<String, Value>,
    result: Option<&Value>,
    before: Option<String>,
) -> Done {
    let end = last_step(session);
    let at = session.steps();
    let reached = (RUNS.contains(&command) && end > 0 && at >= end).then(|| {
        let given = result.and_then(|result| result.get("checksum")).and_then(Value::as_str);
        let left_out = params.get("checksum") == Some(&Value::Bool(false)) && at > end;
        let checksum = match given.and_then(|hex| u64::from_str_radix(hex, 16).ok()) {
            Some(given) => Some(given),
            None if left_out => None,
            None => Some(session.checksum()),
        };
        (at, checksum, !session.game.strayed)
    });
    let new = params.get("source").and_then(Value::as_str);
    let line = before.zip(new).and_then(|(old, new)| first_line(&old, new));
    Done { reached, line }
}

/// After a script.reload that succeeded: keeps the code given, for the next one.
pub(crate) fn kept(session: &mut Session, params: &Map<String, Value>) {
    let (Some(name), Some(source)) =
        (params.get("name").and_then(Value::as_str), params.get("source").and_then(Value::as_str))
    else {
        return;
    };
    let last = session
        .reloads
        .iter()
        .rev()
        .find(|reload| reload.script == name && reload.error.is_none() && !reload.from_file);
    if let Some(number) = last.map(|reload| reload.number) {
        session.hands.sources.insert(name.to_owned(), (number, source.to_owned()));
    }
}

/// The code a script runs now, when that is known: its file's while no reload swapped
/// it since the game was loaded or the last swap was from the file, else the code the
/// last reload by a command gave it.
pub(crate) fn running(session: &Session, name: &str) -> Option<String> {
    let swaps = session.game.code.iter().find(|(script, _)| script == name).map_or(0, |(_, swaps)| *swaps);
    let from_file = || {
        let at = session.game.script_names.iter().position(|script| script == name)?;
        session.source.read(session.game.files.get(session.game.scripts_at + at)?).ok()
    };
    if swaps == 0 {
        return from_file();
    }
    let last = session.reloads.iter().rev().find(|reload| reload.script == name && reload.error.is_none())?;
    if last.from_file {
        return from_file();
    }
    let (number, source) = session.hands.sources.get(name)?;
    (*number == last.number).then(|| source.clone())
}

/// The first line, from 1, where two texts differ; `None` when they are the same.
fn first_line(old: &str, new: &str) -> Option<usize> {
    let (mut old, mut new) = (old.lines(), new.lines());
    let mut line = 1;
    loop {
        match (old.next(), new.next()) {
            (None, None) => return None,
            (was, now) if was != now => return Some(line),
            _ => line += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_comes_back_is_the_same_hand_and_a_silent_connection_none() {
        let mut hands = Hands::default();
        hands.enter(1, Came::Writes);
        assert_eq!(hands.current(), 0);
        assert_eq!(hands.say("Claude", true, Some("opus"), Some("task 1"), None, 10), 1);
        hands.enter(2, Came::Writes);
        assert_eq!(hands.say("Ana", false, None, None, None, 12), 2);
        hands.enter(1, Came::Writes);
        assert_eq!(hands.current(), 1);
        hands.leave(1);
        assert!(!hands.connected(1));
        hands.enter(3, Came::Writes);
        assert_eq!(hands.current(), 0, "a new connection is nobody until it says");
        assert_eq!(
            hands.say("Claude", true, None, Some("task 2"), None, 40),
            1,
            "the same name, the same hand"
        );
        assert_eq!(hands.list[0].tag.as_deref(), Some("task 2"), "the tag shows the latest");
        assert!(hands.connected(1));
        assert_eq!(hands.who(1), Some(("Claude", true)));
        assert_eq!(
            hands.list[0].model.as_deref(),
            Some("opus"),
            "a hello without a model keeps the one said"
        );
        assert_eq!(hands.who(0), None);
    }

    #[test]
    fn the_line_told_is_the_first_that_is_not_as_it_was() {
        assert_eq!(first_line("a\nb\nc\n", "a\nb\nc\n"), None);
        assert_eq!(first_line("a\nb\nc", "a\nB\nc"), Some(2));
        assert_eq!(first_line("a\nb", "a\nb\nc"), Some(3), "a line added at the end");
        assert_eq!(first_line("a\nb\nc", "a\nb"), Some(3), "a line taken off the end");
    }
}
