//! Copies of the game: each agent on a game of its own, in the same engine.
//!
//! A copy is the game's files in a folder of its own (`.frost/copies/NAME/` beside the
//! project file, hidden from the game's own listing as every folder that starts with a
//! dot is) and a game of its own loaded from that folder on a thread of its own
//! (`live.rs`), started from the person's game as it stands or from a step of the
//! recording. A file saved in the folder is taken in at the copy's next command, as a
//! save is under `frost dev`. Nothing a copy does touches the person's game or files.
//!
//! The router ([`way`]) sits where the server takes a request in: a connection that came
//! by a copy's hand's token is in that copy, and each of its commands is answered there
//! with no new parameter; the owner (the standard streams, or the session's own token)
//! names a copy with `copy: NAME` on any command, which is taken off before the command
//! sees it. `copy.*`, `session.*`, `change.test`, `change.prove` and `optimize.try` are the game's session's to answer.
//!
//! Each copy keeps its base: the step and checksum it started at and every file as it
//! was copied (a text whole, anything else by a hash), so `copy.list` says what the copy
//! changed, and `change.test {copy}` plays exactly those changes over the game as it is.
//!
//! A copy is parked (`keep.rs`) when it has been idle ten minutes, when room is made for
//! a seventeenth live one, or at `copy.park`: its game is let go, its folder and one
//! moment kept, and the next command that reaches it wakes it from that moment. Its base
//! and what it last stood at are kept on disk beside its folder, and the landing log in
//! `.frost/landings.json`, so a game served again finds its copies, parked.

mod claims;
mod diff;
mod events;
mod fields;
mod files;
mod keep;
mod land;
#[cfg(test)]
mod listing_tests;
pub(crate) mod live;
mod merge;
pub(crate) mod proved;
mod queue;
mod together;
mod undo;

pub(crate) use claims::claim;
pub(crate) use diff::diff;
pub(crate) use events::events;
pub(crate) use keep::{give, park, said_who, token_for};
pub(crate) use land::{land, landed, landed_parts, overlap, rebase};
pub(crate) use queue::{flush, queue};
pub(crate) use undo::undo;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Instant;

use serde_json::{json, Map, Value};

use crate::catalogue::{self, Args, Trust};
use crate::error::RemoteError;
use crate::server::Dialect;
use crate::session::Session;
use live::{Ask, Own, Seen, Start};

/// Where copies are kept, from the project file's folder.
const KEPT: &str = ".frost/copies";

/// The most rows `copy.list` answers when no `limit` is asked: the rest come after `next`.
const ROWS: usize = 100;

/// The longest name a copy may have, in characters.
const LONGEST: usize = 64;

/// The longest `about` a copy keeps, in characters.
const ABOUT: usize = 200;

/// The copies of one session's game.
#[derive(Default)]
pub(crate) struct Copies {
    /// Every copy, live or parked, in the order they were made (those found again first).
    all: Vec<Copy>,
    /// Each hand given a copy, with the copy's name: kept when the copy is dropped or
    /// given to another hand, so that hand is never taken back into the person's game.
    hands: Vec<(u32, String)>,
    /// The same by tag, which outlives the session: each tag ever given a copy (`copy.make
    /// {for}`, `copy.give`), with that copy, kept on disk beside the copies' records
    /// (`keep::TAGS`). A hand of such a tag is given its copy's token or none (`keep::token_for`).
    tags: std::collections::BTreeMap<String, String>,
    /// The landings, and those held (`land.rs`).
    log: land::Log,
    /// The landings asked for with `copy.queue` and not landed yet, in the order asked.
    queued: Vec<queue::Queued>,
    /// What the party did, in order (`copy.events`).
    events: events::Events,
    /// Who holds what (`copy.claim`).
    claims: claims::Claims,
    /// How many landings' texts are kept, when a test of this crate sets it: else 256
    /// (`diff::landing_texts`).
    texts_kept: Option<u64>,
    /// Together copies dropped because one of their copies changed, each with that copy:
    /// a request for one is refused naming it.
    unmade: std::collections::BTreeMap<String, String>,
    /// The last moment of the game copies were made from, by where the game stood: a copy
    /// made while it stands there still shares it (`born`).
    born: Option<((u64, u64, bool), std::sync::Weak<crate::snapshot::Kept>)>,
    /// Each copy's changes as `copy.list` last read them, with its folder's and its base's
    /// marks then (`changed_of`).
    listed: std::cell::RefCell<std::collections::BTreeMap<String, Listed>>,
    /// Where the copies are kept (`.frost/copies` of the game's folder), once looked at:
    /// the copies and the log there were found again (`keep::look`).
    kept: Option<PathBuf>,
    /// The threads of copies dropped while busy, ending once their command is done.
    going: Vec<JoinHandle<()>>,
    /// Each copy's last passing test, under the key of what it played (`proved.rs`): what
    /// its landing reuses rather than playing the same test again.
    proved: std::collections::BTreeMap<String, (u64, Value)>,
}

/// A copy's changes as `copy.list` last read them: its folder's and its base's marks
/// then, what it changed, and the bytes its folder held.
type Listed = ((u64, u64), Value, u64);

/// One copy.
struct Copy {
    name: String,
    folder: PathBuf,
    hand: Option<u32>,
    /// Whom it was made for (`copy.make {for}`) or last given to (`copy.give`): its hand's
    /// tag, and the name that hand said it goes by. Kept in its record, so a session started
    /// again lists it by them and gives the hand of that tag its copy again (`keep::rejoin`).
    tag: Option<String>,
    who: Option<String>,
    about: String,
    base: files::Base,
    /// Whether its base is known: false for a folder found with no record of one, which
    /// is listed and dropped, never woken, landed or rebased (`E0481`).
    known: bool,
    /// What its last `change.test` said, and what that test came to.
    says: Vec<String>,
    test: Option<Value>,
    /// How many tests of it ran, and how many of those failed.
    tests: (u64, u64),
    /// The copy's count of changes, runs and tests, shared with its thread.
    n: Arc<AtomicU64>,
    /// Whether its thread is busy, and where it last stood: read with no wait.
    seen: Arc<Seen>,
    /// When it was last asked anything.
    used: Instant,
    /// The seconds since 1970 it was made: the order copies found again are listed in.
    made: u64,
    /// The moment of the game it was made from, shared with every copy made from the same
    /// moment: it is parked with this one, not one of its own, while it has not moved.
    born: Option<Arc<crate::snapshot::Kept>>,
    /// For a together copy (`copy.make {of}`): the copies it is of, each with its mark
    /// when it was made (`together.rs`). Empty for any other.
    of: Vec<(String, u64)>,
    /// Its game, on its thread; or parked.
    at: At,
}

/// Where a copy's game is.
enum At {
    /// On its own thread, which answers what `asks` brings.
    Live { asks: Sender<Ask>, thread: JoinHandle<()> },
    /// Let go: one moment of it kept, with whether it had left its recording, and what
    /// the copy knows of itself (`None` for a copy found again from its record: it is
    /// woken at its step, played on the recording).
    Parked { moment: Option<(Arc<crate::snapshot::Kept>, bool)>, own: Option<Own> },
}

impl Copy {
    /// Lets the copy's thread end, and waits for it.
    fn stop(&mut self) {
        let at = std::mem::replace(&mut self.at, At::Parked { moment: None, own: None });
        if let At::Live { asks, thread } = at {
            drop(asks);
            let _ = thread.join();
        }
    }

    fn live(&self) -> bool {
        matches!(self.at, At::Live { .. })
    }

    fn busy(&self) -> bool {
        self.live() && self.seen.busy.load(Ordering::Relaxed)
    }
}

impl Drop for Copies {
    fn drop(&mut self) {
        // The folders stay, and each copy's record says where it last stood: only their
        // games go with the session.
        if let Some(kept) = self.kept.clone() {
            self.all
                .iter()
                .filter(|copy| copy.known && copy.of.is_empty())
                .for_each(|copy| keep::record(&kept, copy));
        }
        self.all.iter_mut().for_each(Copy::stop);
        // A together copy does not outlive the session.
        for copy in self.all.iter().filter(|copy| !copy.of.is_empty()) {
            let _ = std::fs::remove_dir_all(&copy.folder);
        }
        self.going.drain(..).for_each(|thread| {
            let _ = thread.join();
        });
    }
}

impl Copies {
    /// The copy named `name`, or the refusal that names the copies there are.
    fn named(&mut self, name: &str) -> Result<&mut Copy, RemoteError> {
        let there: Vec<&str> = self.all.iter().map(|copy| copy.name.as_str()).collect();
        let dropped = self.hands.iter().any(|(_, of)| of == name);
        let problem = match (there.is_empty(), dropped) {
            (_, true) => format!("the copy \"{name}\" was dropped: its hand has no game to act on any more. The owner makes it another (copy.make)."),
            (true, false) => format!("there is no copy \"{name}\": this game has none. The owner makes one with copy.make."),
            (false, false) => format!("there is no copy \"{name}\": there are {}. copy.list lists them.", there.join(", ")),
        };
        self.all.iter_mut().find(|copy| copy.name == name).ok_or(RemoteError::Copy { code: "E0473", problem })
    }

    /// The copy hand `hand` is in, when it was given one.
    fn of_hand(&self, hand: u32) -> Option<&str> {
        self.hands.iter().find(|(given, _)| *given == hand && hand > 0).map(|(_, name)| name.as_str())
    }

    /// How many copies are live.
    fn live(&self) -> usize {
        self.all.iter().filter(|copy| copy.live()).count()
    }
}

/// The copy the current hand is in, when it is in one: refused (`E0480`) for a hand
/// whose copy was given to another hand, which is in no game from then on. `command`
/// names what was asked.
fn own(session: &Session, command: &str) -> Result<Option<String>, RemoteError> {
    let hand = session.hands.current();
    let Some(name) = session.copies.of_hand(hand) else { return Ok(None) };
    let copy = session.copies.all.iter().find(|copy| copy.name == name);
    match copy.and_then(|copy| copy.hand) {
        Some(now) if now != hand => {
            let who = session.hands.who(now).map(|(who, _)| format!("{who}, ")).unwrap_or_default();
            Err(refused(
                "E0480",
                format!("{command} is refused: the copy \"{name}\" was given to {who}hand {now} (copy.give), and this hand is in no game now. The session's owner gives it a copy with copy.give, or makes one."),
            ))
        }
        _ => Ok(Some(name.to_owned())),
    }
}

/// Where the router sends a request.
pub(crate) enum Way {
    /// The game's own session answers it.
    Here,
    /// It is refused before anything is done.
    Refused(RemoteError),
    /// A copy answers it, on its own thread.
    There(There),
}

/// A request for a copy: everything but where its answer goes.
pub(crate) struct There {
    asks: Sender<Ask>,
    line: String,
    command: String,
    hand: u32,
    who: Option<(String, bool)>,
}

impl There {
    /// Hands the request to the copy's thread, which sends the answer line to `reply`.
    /// A copy whose thread is gone answers that it is.
    pub(crate) fn send(self, dialect: Dialect, granted: Trust, reply: Sender<Option<String>>) {
        let There { asks, line, command, hand, who } = self;
        let ask = Ask::Line { line: line.clone(), command, dialect, granted, hand, who, reply };
        if let Err(mpsc::SendError(Ask::Line { reply, .. })) = asks.send(ask) {
            let error = RemoteError::Internal { reason: "the copy's game has stopped".into() };
            let _ = reply.send(crate::rpc::answer(&line, Path::new(""), |_| Err(error)));
        }
    }
}

/// The commands the game's own session answers whoever asks: they are about the
/// session, its copies and its changes, not about one game.
fn the_sessions(command: &str) -> bool {
    command.starts_with("copy.")
        || command.starts_with("session.")
        || command == "change.test"
        || command == "optimize.try"
        || command == "change.prove"
}

/// Where a request goes: see the top of this file. Called with the request's hand
/// entered, before anything is carried out.
pub(crate) fn way(session: &mut Session, dialect: Dialect, line: &str) -> Way {
    keep::look(session);
    keep::park_idle(session);
    together::sweep(session);
    let hand = session.hands.current();
    let bound = session.copies.of_hand(hand).map(str::to_owned);
    // A game with no copy, a hand in none and no copy named: nothing to read.
    if bound.is_none() && session.copies.all.is_empty() && !line.contains("\"copy\"") {
        return Way::Here;
    }
    let Ok(Value::Object(mut message)) = serde_json::from_str::<Value>(line) else { return Way::Here };
    let method = message.get("method").and_then(Value::as_str).unwrap_or_default().to_owned();
    let (name, arguments) = match dialect {
        Dialect::Protocol => (method, message.get_mut("params")),
        Dialect::Mcp if method == "tools/call" => {
            let params = message.get_mut("params");
            let tool = params.as_deref().and_then(|params| params.get("name")).and_then(Value::as_str);
            let command =
                tool.and_then(|tool| catalogue::CATALOGUE.iter().find(|c| c.name.replace('.', "_") == tool));
            match command {
                Some(command) => {
                    (command.name.to_owned(), params.and_then(|params| params.get_mut("arguments")))
                }
                None => return Way::Here,
            }
        }
        Dialect::Mcp => return Way::Here,
    };
    let Some(command) = catalogue::find(&name) else { return Way::Here };
    if the_sessions(command.name) {
        return Way::Here;
    }
    let bound = match own(session, command.name) {
        Ok(bound) => bound,
        Err(error) => return Way::Refused(error),
    };
    let arguments = arguments.and_then(Value::as_object_mut);
    let named = match arguments.and_then(|arguments| arguments.remove("copy")) {
        None => None,
        Some(Value::String(named)) => Some(named),
        Some(other) => {
            let problem = format!("\"copy\" is {other}: it is the name of a copy, as copy.list names it.");
            return Way::Refused(RemoteError::BadParams { command: command.name.into(), problem });
        }
    };
    let target = match (bound, named) {
        (Some(own), Some(named)) if named != own => {
            return Way::Refused(RemoteError::Copy {
                code: "E0474",
                problem: format!("{} in the copy \"{named}\" is refused: this hand is in the copy \"{own}\", and every command it sends acts there. Leave \"copy\" out.", command.name),
            });
        }
        (Some(own), _) => own,
        (None, Some(named)) if !session.hands.owner() => {
            return Way::Refused(RemoteError::Copy {
                code: "E0474",
                problem: format!("{} in the copy \"{named}\" is refused: only the session's owner (its standard streams, or its own token) names a copy. A hand joins a copy by the join file copy.make wrote for it.", command.name),
            });
        }
        (None, Some(named)) => named,
        (None, None) => return Way::Here,
    };
    if command.name.starts_with("debug.") {
        return Way::Refused(RemoteError::Copy {
            code: "E0475",
            problem: format!("{} is refused in the copy \"{target}\": a copy has no script debugger. Debug the game itself, or a copy's change once it has landed.", command.name),
        });
    }
    let params = arguments_of(&message, dialect);
    if let Some(refused) = catalogue::planned(session, command, &params) {
        return Way::Refused(refused);
    }
    let who = session.hands.who(hand).map(|(who, agent)| (who.to_owned(), agent));
    if let Err(error) = together::check(session, &target, command.name) {
        return Way::Refused(error);
    }
    if let Err(error) = keep::wake(session, &target, command.name) {
        return Way::Refused(error);
    }
    let copy = session.copies.named(&target).expect("named");
    copy.used = Instant::now();
    let At::Live { asks, .. } = &copy.at else {
        return Way::Refused(RemoteError::Internal { reason: "the copy's game has stopped".into() });
    };
    let asks = asks.clone();
    let line = Value::Object(message).to_string();
    Way::There(There { asks, line, command: command.name.to_owned(), hand, who })
}

/// The parameters of a request as its command gets them.
fn arguments_of(message: &Map<String, Value>, dialect: Dialect) -> Map<String, Value> {
    let params = message.get("params");
    let params = match dialect {
        Dialect::Protocol => params,
        Dialect::Mcp => params.and_then(|params| params.get("arguments")),
    };
    params.and_then(Value::as_object).cloned().unwrap_or_default()
}

fn refused(code: &'static str, problem: String) -> RemoteError {
    RemoteError::Copy { code, problem }
}

/// The session's join files in the game's folder, each by its path from there: a copy
/// never takes one in, and a landing or a rebase never carries one (a token is the
/// person's, or another hand's).
fn unshared(session: &Session) -> Vec<String> {
    let home = match session.folder() {
        folder if folder.as_os_str().is_empty() => Path::new("."),
        folder => folder,
    };
    let Ok(home) = home.canonicalize() else { return Vec::new() };
    let files = session.hands.join_files();
    let inside =
        |file: &PathBuf| Some(frost_platform::slashed(file.canonicalize().ok()?.strip_prefix(&home).ok()?));
    files.iter().filter_map(inside).collect()
}

/// `copy.make`.
pub(crate) fn make(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let started = Instant::now();
    keep::look(session);
    if !session.hands.owner() {
        return Err(refused("E0474", "copy.make is refused: only the session's owner (its standard streams, or its own token) makes a copy; a hand in a copy acts in its own.".into()));
    }
    if !matches!(session.source(), crate::source::Source::Disk(..)) {
        return Err(refused("E0476", "no copy was made: the game served was handed to the program, not read from a folder, so there is no folder to copy.".into()));
    }
    let bad = |problem: String| RemoteError::BadParams { command: "copy.make".into(), problem };
    let about = args.text("about");
    if about.chars().count() > ABOUT {
        return Err(bad(format!(
            "\"about\" is longer than {ABOUT} characters: say in a line what the copy is for."
        )));
    }
    let of: Vec<String> = args
        .get("of")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    if !of.is_empty() && (!args.text("for").is_empty() || args.get("at").is_some()) {
        return Err(bad("\"of\" makes a together copy, which has no hand and stands where the game stands: leave \"for\" and \"at\" out.".into()));
    }
    for name in &of {
        keep::known(session, name, "copy.make")?;
    }
    let tag = args.text("for").trim();
    if tag.chars().count() > LONGEST {
        return Err(bad(format!(
            "\"for\" is longer than {LONGEST} characters: it is the tag of the hand the copy is for."
        )));
    }
    let mode = crate::hands::mode_said(args, "copy.make")?;
    let home = session.folder().to_owned();
    let kept = home.join(KEPT);
    let name = match args.text("name") {
        "" => (1..)
            .map(|n| format!("copy{n}"))
            .find(|name| !kept.join(name).exists() && session.copies.named(name).is_err())
            .unwrap_or_default(),
        name => name.to_owned(),
    };
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if name.is_empty() || name.chars().count() > LONGEST || !name.chars().all(plain) {
        return Err(bad(format!(
            "\"name\" is \"{name}\": a copy's name is 1 to {LONGEST} letters, digits, - and _."
        )));
    }
    if let Some((hand, other)) = keep::in_another(session, tag, &name).filter(|_| !tag.is_empty()) {
        return Err(refused(
            "E0480",
            format!("no copy was made: the hand of \"{tag}\" (hand {hand}) works in the copy \"{other}\", and a hand is in one copy. Make this one for another tag, or copy.drop \"{other}\" (or copy.give it to another) first."),
        ));
    }
    let folder = kept.join(&name);
    if session.copies.named(&name).is_ok() || session.copies.hands.iter().any(|(_, of)| *of == name) {
        return Err(refused("E0476", format!("no copy was made: the name \"{name}\" is taken in this session. Give another, or leave \"name\" out for one made up.")));
    }
    if folder.exists() {
        return Err(refused("E0476", format!("no copy was made: {} is there already, from before. Give another name, or take that folder away first.", frost_platform::slashed(&folder))));
    }
    keep::room_kept(session)?;
    let parked = keep::room_live(session, None)?;
    let over = match of.is_empty() {
        true => None,
        false => Some(together::merged(session, &of)?),
    };
    let start = match args.get("at").and_then(Value::as_u64) {
        Some(step) => Start::At(step),
        // A together copy plays its own files to where the game stands.
        None if over.is_some() => Start::At(session.steps()),
        None => {
            session.running("copy.make")?;
            Start::Now(born(session), session.game.strayed)
        }
    };
    let made_from = match &start {
        Start::Now(moment, _) => Some(moment.clone()),
        Start::At(_) => None,
    };
    let unshared = unshared(session);
    let mut base = files::copied(&home, &folder, &unshared).map_err(|problem| {
        let _ = std::fs::remove_dir_all(&folder);
        refused("E0476", format!("no copy was made: {problem}"))
    })?;
    // A together copy: its copies' changes in its folder, and its base its folder, so it
    // has no changes of its own.
    if let Some(over) = &over {
        together::write(&folder, over).map_err(|problem| {
            let _ = std::fs::remove_dir_all(&folder);
            refused("E0476", format!("no copy was made: {problem}"))
        })?;
        base = files::Base::read(&folder, &unshared);
    }
    let of_marks = together::marks(session, &of);
    let n = Arc::new(AtomicU64::new(0));
    let (seen, texts) = (Arc::new(Seen::default()), base.texts(&folder));
    let own = Own::new(n.clone(), texts);
    let (at, step, checksum) = started_in(session, &name, &folder, start, own, Vec::new(), seen.clone())
        .map_err(|problem| {
            let _ = std::fs::remove_dir_all(&folder);
            refused("E0476", format!("no copy was made: {problem}"))
        })?;
    let (hand, file) = match tag {
        "" => (None, None),
        tag => match crate::hands::give(session, tag, Some(mode.unwrap_or("trial")), "copy.make") {
            Ok((hand, file)) => (Some(hand), Some(file)),
            Err(error) => {
                let mut at = at;
                if let At::Live { asks, thread } =
                    std::mem::replace(&mut at, At::Parked { moment: None, own: None })
                {
                    drop(asks);
                    let _ = thread.join();
                }
                let _ = std::fs::remove_dir_all(&folder);
                return Err(error);
            }
        },
    };
    let bytes = base.bytes;
    (base.step, base.checksum, base.landing) = (step, checksum, session.copies.log.landed);
    let copies = &mut session.copies;
    if let Some(hand) = hand {
        copies.hands.retain(|(given, _)| *given != hand);
        copies.hands.push((hand, name.clone()));
    }
    let made =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs());
    copies.all.push(Copy {
        name: name.clone(),
        folder: folder.clone(),
        hand,
        tag: hand.map(|_| tag.to_owned()),
        who: None,
        about: about.to_owned(),
        base,
        known: true,
        says: Vec::new(),
        test: None,
        tests: (0, 0),
        n,
        seen,
        used: Instant::now(),
        made,
        born: made_from,
        of: of_marks,
        at,
    });
    keep::recorded(session, &name);
    if hand.is_some() {
        keep::tag_given(session, tag, &name);
    }
    session.copies.unmade.remove(&name);
    let of_names: Vec<&str> = of.iter().map(String::as_str).collect();
    events::push(session, &name, "made", json!({"about": about, "of": of_names}));
    events::seen_now(session, &name);
    let copies = &session.copies;
    Ok(json!({
        "copy": name,
        "hand": hand,
        "file": file,
        "folder": frost_platform::slashed(&folder),
        "base": {"landing": copies.log.landed, "step": step, "checksum": format!("{checksum:016x}")},
        "bytes": bytes,
        "parked": parked,
        "ms": started.elapsed().as_secs_f64() * 1000.0,
    }))
}

/// The moment of the game as it stands, shared with the copies made from it before while
/// the game has not moved since: one moment for a party made at once.
fn born(session: &mut Session) -> Arc<crate::snapshot::Kept> {
    let key = (session.steps(), session.checksum(), session.game.strayed);
    if let Some((was, kept)) = &session.copies.born {
        if *was == key {
            if let Some(kept) = kept.upgrade() {
                return kept;
            }
        }
    }
    let kept = Arc::new(session.game.keep());
    session.copies.born = Some((key, Arc::downgrade(&kept)));
    kept
}

/// Starts a copy's game on a thread of its own, from the copy's folder `folder`, where
/// `start` says, knowing of itself `own` (and, as it wakes, the texts of its base `base`,
/// by their paths in the folder): the copy live, with the step and checksum its game
/// started at, or why it did not start, in words.
fn started_in(
    session: &Session,
    name: &str,
    folder: &Path,
    start: Start,
    own: Own,
    base: Vec<(PathBuf, String)>,
    seen: Arc<Seen>,
) -> Result<(At, u64, u64), String> {
    let project = folder.join(session.path().file_name().unwrap_or_default());
    let (asks, queue) = mpsc::channel();
    let (ready, readied) = mpsc::channel();
    let tuned = session.game.tuning.set_values();
    let thread = std::thread::Builder::new()
        .name(format!("copy {name}"))
        .spawn(move || live::run(project, tuned, start, own, base, seen, queue, ready))
        .map_err(|error| format!("no thread could be started for it ({error})."))?;
    match readied.recv() {
        Ok(Ok((step, checksum))) => Ok((At::Live { asks, thread }, step, checksum)),
        Ok(Err(error)) => {
            let _ = thread.join();
            Err(format!("the game copied does not load: {error}"))
        }
        Err(_) => {
            let _ = thread.join();
            Err("its game stopped as it was loaded.".into())
        }
    }
}

/// `copy.list`.
/// The group a copy is counted in by `copy.list {summary}`: its hand's tag up to a `/`
/// (`red/a` is in `red`), or the first word of what it is about, or none.
fn group_of(session: &Session, copy: &Copy) -> String {
    let who = copy.hand.and_then(|hand| session.hands.who(hand)).map(|(who, _)| who);
    match who {
        Some(who) => who.split('/').next().unwrap_or_default().to_owned(),
        None => copy.about.split_whitespace().next().unwrap_or_default().to_owned(),
    }
}

/// `copy.list`.
pub(crate) fn list(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    keep::look(session);
    let queued: Vec<String> = session.copies.queued.iter().map(|one| one.copy().to_owned()).collect();
    let landing = session.copies.log.landed;
    if args.get("summary").and_then(Value::as_bool).unwrap_or(false) {
        return Ok(summary(session, landing, &queued));
    }
    let group = Some(args.text("group")).filter(|group| !group.is_empty());
    let after = Some(args.text("after")).filter(|after| !after.is_empty());
    let limit = args.get("limit").and_then(Value::as_u64).map_or(ROWS, |limit| limit.max(1) as usize);
    // The copies asked for, in the order they were made.
    let mut names: Vec<String> = session
        .copies
        .all
        .iter()
        .filter(|copy| group.is_none_or(|group| group_of(session, copy) == group))
        .map(|copy| copy.name.clone())
        .collect();
    if let Some(after) = after {
        let at = names.iter().position(|name| name == after).map_or(0, |at| at + 1);
        names.drain(..at);
    }
    let next = match names.len() > limit {
        true => {
            names.truncate(limit);
            names.last().cloned()
        }
        false => None,
    };
    let mut listed = Vec::new();
    // How many parked copies hold each moment.
    let mut sharing: std::collections::HashMap<*const crate::snapshot::Kept, usize> =
        std::collections::HashMap::new();
    for copy in &session.copies.all {
        if let At::Parked { moment: Some((moment, _)), .. } = &copy.at {
            *sharing.entry(Arc::as_ptr(moment)).or_default() += 1;
        }
    }
    for name in &names {
        let Some(copy) = session.copies.all.iter().find(|copy| copy.name == *name) else { continue };
        let (changed, bytes) = changed_of(session, copy);
        let hands = &session.hands;
        // Never waited for: a copy busy with a long command is listed as it last stood.
        let looked = copy.seen.last();
        let base = copy.known.then(|| {
            json!({"landing": copy.base.landing, "step": copy.base.step, "checksum": format!("{:016x}", copy.base.checksum)})
        });
        let (state, held, moment, shared) = match &copy.at {
            At::Live { .. } => ("live", Value::Null, Value::Null, Value::Null),
            At::Parked { moment, own } => {
                let shared = moment
                    .as_ref()
                    .map_or(1, |(moment, _)| sharing.get(&Arc::as_ptr(moment)).copied().unwrap_or(1));
                let held = moment.as_ref().map_or(0, |(moment, _)| moment.bytes / shared)
                    + own.as_ref().map_or(0, Own::held)
                    + copy.base.held();
                ("parked", json!(held), json!(moment.is_some()), json!(moment.as_ref().map(|_| shared)))
            }
        };
        let hand = copy.hand.unwrap_or(0);
        listed.push(json!({
            "copy": copy.name,
            "hand": copy.hand,
            "who": hands.who(hand).map(|(who, _)| who).or(copy.who.as_deref()),
            "for": copy.tag,
            "about": copy.about,
            "mode": copy.hand.and_then(|hand| hands.mode(hand)),
            "state": state,
            "busy": copy.busy(),
            "held": held,
            "moment": moment,
            "shared": shared,
            "step": looked["step"],
            "checksum": looked["checksum"],
            "base": base,
            "behind": copy.known.then(|| session.copies.log.behind(&copy.name, copy.base.landing)),
            "files": changed,
            "says": copy.says,
            "test": copy.test,
            "tests": {"run": copy.tests.0, "failed": copy.tests.1},
            "last_change": looked["last_change"],
            "last_run": looked["last_run"],
            "bytes": bytes,
            "idle_s": copy.used.elapsed().as_secs_f64(),
            "folder": frost_platform::slashed(&copy.folder),
            "claims": claims::of(session, &copy.name),
            "of": (!copy.of.is_empty()).then(|| copy.of.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>()),
        }));
    }
    Ok(json!({"landing": landing, "queued": queued, "copies": listed, "next": next}))
}

/// What a copy changed of its base and the bytes its folder holds, read again only when
/// its folder (each file's length and time) or its base is not as when last read.
fn changed_of(session: &Session, copy: &Copy) -> (Value, u64) {
    let key = (events::signature(&copy.folder), copy.base.fingerprint());
    if let Some((was, changed, bytes)) = session.copies.listed.borrow().get(&copy.name) {
        if *was == key {
            return (changed.clone(), *bytes);
        }
    }
    let kept = session.copies.kept.clone().unwrap_or_default();
    let (changed, bytes) = keep::changed(&kept, copy);
    session.copies.listed.borrow_mut().insert(copy.name.clone(), (key, changed.clone(), bytes));
    (changed, bytes)
}

/// `copy.list {summary}`: counts, by state, behind, last test and group, from what the
/// session holds: no folder is read.
fn summary(session: &Session, landing: u64, queued: &[String]) -> Value {
    let all = &session.copies.all;
    let behind = |copy: &Copy| {
        if copy.known {
            session.copies.log.behind(&copy.name, copy.base.landing)
        } else {
            0
        }
    };
    let count = |keep: &dyn Fn(&Copy) -> bool| all.iter().filter(|copy| keep(copy)).count();
    let mut groups: std::collections::BTreeMap<String, (usize, usize, usize)> =
        std::collections::BTreeMap::new();
    for copy in all {
        let entry = groups.entry(group_of(session, copy)).or_default();
        entry.0 += 1;
        entry.1 += usize::from(copy.live());
        entry.2 += usize::from(behind(copy) > 0);
    }
    let groups: Vec<Value> = groups
        .into_iter()
        .map(|(group, (count, live, behind))| json!({"group": group, "count": count, "live": live, "behind": behind}))
        .collect();
    let passes = |copy: &Copy| copy.test.as_ref().map(|test| test["passes"] == json!(true));
    json!({
        "landing": landing,
        "queued": queued,
        "count": all.len(),
        "states": {"live": count(&Copy::live), "parked": count(&|copy| !copy.live()), "busy": count(&Copy::busy)},
        "behind": {"0": count(&|copy| behind(copy) == 0), "1-9": count(&|copy| (1..10).contains(&behind(copy))), "10+": count(&|copy| behind(copy) >= 10)},
        "tests": {"passes": count(&|copy| passes(copy) == Some(true)), "failed": count(&|copy| passes(copy) == Some(false)), "none": count(&|copy| passes(copy).is_none())},
        "groups": groups,
        "claims": claims::count(session),
    })
}

/// The copy a command of the current hand names in `copy`, or its own when it names
/// none: refused when a hand in a copy names another, or anyone but the owner names
/// one. `None` when none is named and the hand is in none.
fn whose(session: &Session, args: &Args, command: &str) -> Result<Option<String>, RemoteError> {
    let own = own(session, command)?;
    match (own, Some(args.text("copy")).filter(|named| !named.is_empty())) {
        (Some(own), Some(named)) if named != own => Err(refused("E0474", format!("{command} of the copy \"{named}\" is refused: this hand is in the copy \"{own}\" and acts on that one alone."))),
        (Some(own), _) => Ok(Some(own)),
        (None, Some(_)) if !session.hands.owner() => Err(refused("E0474", format!("{command} is refused: only the session's owner names a copy, and this hand is in none."))),
        (None, named) => Ok(named.map(str::to_owned)),
    }
}

/// `copy.drop`.
pub(crate) fn drop_copy(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    keep::look(session);
    let Some(name) = whose(session, args, "copy.drop")? else {
        return Err(RemoteError::BadParams {
            command: "copy.drop".into(),
            problem: "\"copy\" is missing: name the copy to drop, as copy.list names it.".into(),
        });
    };
    session.copies.named(&name)?;
    let copies = &mut session.copies;
    let at = copies.all.iter().position(|copy| copy.name == name).unwrap_or_default();
    let mut copy = copies.all.remove(at);
    let bytes = keep::bytes(&copy.folder);
    if let Some(kept) = &copies.kept {
        let _ = std::fs::remove_file(kept.join(format!("{name}.json")));
    }
    // A copy busy with a long command is not waited for: its thread takes its folder
    // away as it ends.
    let busy = copy.busy();
    let gone = match std::mem::replace(&mut copy.at, At::Parked { moment: None, own: None }) {
        At::Live { asks, thread } if busy => {
            copy.seen.dropped.store(true, Ordering::Relaxed);
            drop(asks);
            copies.going.push(thread);
            Ok(())
        }
        At::Live { asks, thread } => {
            drop(asks);
            let _ = thread.join();
            std::fs::remove_dir_all(&copy.folder)
        }
        At::Parked { .. } => std::fs::remove_dir_all(&copy.folder),
    };
    copies.going.retain(|thread| !thread.is_finished());
    copies.events.forget(&name);
    copies.claims.remove(&name);
    if let Some(kept) = &copies.kept {
        files::sweep(kept, &kept.join(keep::TEXTS));
    }
    if let Some(hand) = copy.hand {
        // Its hand stays the copy's: it is never taken back into the person's game.
        copies.hands.retain(|(given, _)| *given != hand);
        copies.hands.push((hand, name.clone()));
    }
    let problem = gone.err().map(|error| format!("its folder could not all be removed: {error}"));
    let answer = json!({"dropped": name, "copies": copies.all.len(), "busy": busy, "bytes": bytes, "problem": problem});
    events::push(session, &name, "dropped", json!({}));
    Ok(answer)
}

/// For `change.test {copy}` and `with: [{copy}]`: the folder of the copy's changes alone
/// (each file it changed or added, as it is now), written afresh inside the copy's own
/// `.frost/`, with the hand's who and each file it took away (that folder joined to the
/// file's path). Refused as [`whose`] refuses, and for no such copy.
pub(crate) fn changes(
    session: &mut Session,
    name: &str,
) -> Result<(PathBuf, Option<String>, Vec<PathBuf>), RemoteError> {
    let who =
        |hand: Option<u32>| hand.and_then(|hand| session.hands.who(hand)).map(|(who, _)| who.to_owned());
    let copy = session.copies.all.iter().find(|copy| copy.name == name);
    let who = who(copy.and_then(|copy| copy.hand));
    keep::known(session, name, "change.test")?;
    // What its last test accepted there is written over: its landing plays it again.
    session.copies.proved.remove(name);
    let copy = session.copies.named(name)?;
    let (staged, gone) = files::staged(&copy.base, &copy.folder).map_err(|problem| {
        refused(
            "E0476",
            format!("the changes of the copy \"{name}\" could not be put apart to test: {problem}"),
        )
    })?;
    Ok((staged, who, gone))
}

/// When the copy `name` is behind landings that changed a file it changed too: what a test
/// of it says first, and the answer's `behind` (`{base, landings, files}`). A test plays the
/// copy's own files, which do not have what landed there since its base, so it reads as
/// taking that away. `None` when no landing since its base changed a file it changed.
pub(crate) fn behind_on(session: &Session, name: &str) -> Option<(String, Value)> {
    let copy = session.copies.all.iter().find(|copy| copy.name == name && copy.known)?;
    let base = copy.base.landing;
    let (changed, _) = changed_of(session, copy);
    let paths: Vec<String> =
        changed.as_array()?.iter().filter_map(|file| file["path"].as_str()).map(str::to_owned).collect();
    let mut since: Vec<(u64, String, Option<String>, Vec<String>)> = Vec::new();
    for path in &paths {
        for entry in session.copies.log.of_file(name, base, path) {
            let Some(number) = entry.landing.filter(|_| !entry.undone) else { continue };
            match since.iter_mut().find(|(known, ..)| *known == number) {
                Some((.., files)) => files.push(path.clone()),
                None => since.push((number, entry.copy.clone(), entry.who.clone(), vec![path.clone()])),
            }
        }
    }
    if since.is_empty() {
        return None;
    }
    since.sort_by_key(|(number, ..)| *number);
    let last = since.last().map_or(0, |(number, ..)| *number);
    let told: Vec<String> = since
        .iter()
        .map(|(number, copy, who, files)| {
            let who = who.as_ref().map(|who| format!(", {who}")).unwrap_or_default();
            format!("landing {number} (the copy \"{copy}\"{who}) changed {}", files.join(", "))
        })
        .collect();
    let line = format!(
        "this copy is behind landing {last}: its base is landing {base}, and since then {}, which it changed too. The test plays the copy's own files, which do not have what landed there, so what landed reads as taken away below: copy.rebase it first and test it again. What the test found: ",
        told.join("; ")
    );
    let files: Vec<&String> = since.iter().flat_map(|(.., files)| files).collect();
    let numbers: Vec<u64> = since.iter().map(|(number, ..)| *number).collect();
    Some((line, json!({"base": base, "landings": numbers, "files": files})))
}

/// The number of the game's last landing: 0 before any.
pub(crate) fn landing(session: &Session) -> u64 {
    session.copies.log.landed
}

/// The copy `change.test` tests for the current hand when it names neither a copy nor
/// a folder: its own, for a hand in one.
pub(crate) fn tested(session: &Session, args: &Args) -> Result<Option<String>, RemoteError> {
    whose(session, args, "change.test")
}

/// After `change.test {copy}`: the copy keeps what it said and what the test came to.
pub(crate) fn remember(session: &mut Session, name: &str, says: &[String], answer: &Value) {
    let Ok(copy) = session.copies.named(name) else { return };
    let first: Vec<Value> = answer["said"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|said| !said["first_differs"].is_null())
        .map(|said| json!({"part": said["part"], "step": said["first_differs"]}))
        .collect();
    let n = copy.n.fetch_add(1, Ordering::Relaxed) + 1;
    copy.tests.0 += 1;
    copy.tests.1 += u64::from(answer["passes"] != json!(true));
    copy.says = says.to_vec();
    copy.test = Some(
        json!({"passes": answer["passes"], "on": answer["on"], "line": answer["line"], "first": first, "n": n}),
    );
    keep::recorded(session, name);
    events::push(session, name, "tested", json!({"passes": answer["passes"], "line": answer["line"]}));
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::{json, Value};

    use crate::catalogue::{call, Trust};
    use crate::parts::LOADED;
    use crate::session::Session;

    fn loads_of(project: &Path) -> usize {
        LOADED.lock().unwrap().iter().filter(|loaded| *loaded == project).count()
    }

    #[test]
    fn a_copy_is_made_with_one_game_loaded_and_the_game_s_none() {
        let root =
            frost_platform::test_folder().join(format!("frost_remote_copy_loads_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d");
        std::fs::create_dir_all(&root).unwrap();
        for name in ["game.toml", "demo.toml", "demo.luau"] {
            std::fs::copy(fixture.join(name), root.join(name)).unwrap();
        }
        let project = root.join("game.toml");
        let mut session = Session::load(&project).unwrap();
        session.seek(40).unwrap();
        let before = loads_of(&project);
        let params = json!({"name": "counted"}).as_object().unwrap().clone();
        let made = call(&mut session, Trust::Trusted, "copy.make", &params).unwrap();
        assert_eq!(made["base"]["step"], 40, "{made}");
        let copied = root.join(".frost/copies/counted/game.toml");
        assert_eq!(loads_of(&copied), 1, "one game loaded for the copy");
        assert_eq!(loads_of(&project), before, "and the game's not again");
        let asked = json!({"copy": "counted"}).as_object().unwrap().clone();
        let dropped = call(&mut session, Trust::Trusted, "copy.drop", &asked).unwrap();
        assert_eq!(dropped["copies"], Value::from(0));
        assert!(!copied.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
