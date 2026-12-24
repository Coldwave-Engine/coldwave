//! A live copy's thread: its game is loaded there, answers there and never leaves. The
//! server's router hands it lines (`Ask::Line`) and it answers each on the channel it
//! came with; between two, nothing of it runs. Parked (`Ask::Park`), it hands back one
//! moment of its game and what it knows of itself, and ends; woken, it is started again
//! from that moment.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{json, Map, Value};

use crate::catalogue::{self, Trust};
use crate::error::RemoteError;
use crate::game::Source;
use crate::server::Dialect;
use crate::session::Session;
use crate::snapshot::Kept;

/// What a copy's thread is asked.
pub(crate) enum Ask {
    /// One line of a client, `copy` taken out of it: the command `command`, answered as
    /// hand `hand` (0 for the owner), who said it is `who`.
    Line {
        line: String,
        command: String,
        dialect: Dialect,
        granted: Trust,
        hand: u32,
        who: Option<(String, bool)>,
        reply: Sender<Option<String>>,
    },
    /// For the Stage: take in what the last look found moved (`stage/world.rs`).
    Show(super::stage::Look),
    /// For a copy that follows the Stage: take in what others changed, and stand where it stood.
    Take,
    /// Hand back the game's moment and what the copy knows of itself, and end.
    Park { reply: Sender<Parked> },
}

/// What a copy parked keeps of its game: one moment, whether that game had left its
/// recording, and what it knows of itself, its texts let go.
pub(crate) struct Parked {
    pub(crate) moment: Box<Kept>,
    pub(crate) strayed: bool,
    pub(crate) own: Own,
}

/// What the router knows of a copy without asking its thread, which may be busy with a
/// long command: whether it is, and where it stood when it last finished one (`{step,
/// checksum, last_change, last_run}`), for `copy.list`.
#[derive(Default)]
pub(crate) struct Seen {
    pub(crate) busy: AtomicBool,
    /// The copy was dropped while busy: its thread takes its folder away as it ends.
    pub(crate) dropped: AtomicBool,
    last: Mutex<Value>,
}

impl Seen {
    /// Seen last where `last` says: a copy found again from its record.
    pub(crate) fn at(last: Value) -> Seen {
        Seen { last: Mutex::new(last), ..Seen::default() }
    }

    /// Where the copy stood when it last finished a command.
    pub(crate) fn last(&self) -> Value {
        self.last.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn note(&self, session: &Session, own: &Own) {
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = json!({
            "step": session.steps(),
            "checksum": format!("{:016x}", session.checksum()),
            "last_change": own.last_change,
            "last_run": own.last_run,
        });
    }
}

/// Where a new copy starts.
pub(crate) enum Start {
    /// The person's game as it stood, put in as `game.restore` puts a moment back, and
    /// whether that game had left its recording.
    Now(Arc<Kept>, bool),
    /// A step of the recording, played there on the copy's own files.
    At(u64),
}

/// What a copy knows of itself beyond its game: what it last took in, what it last ran
/// to the end of the recording, and the texts its files had, to tell the first line a
/// save changed (parked, only a hash of each). `n` is the copy's count of changes, runs
/// and tests, so they are in order.
pub(crate) struct Own {
    /// The Stage's alone, kept here while it is parked.
    pub(super) world: Option<Box<super::stage::World>>,
    n: Arc<AtomicU64>,
    texts: Vec<(PathBuf, String)>,
    hashes: Vec<(PathBuf, u64)>,
    last_change: Option<Value>,
    last_run: Option<Value>,
}

impl Own {
    /// A copy that has taken in nothing yet, its files' texts as `texts`.
    pub(crate) fn new(n: Arc<AtomicU64>, texts: Vec<(PathBuf, String)>) -> Own {
        Own { world: None, n, texts, hashes: Vec::new(), last_change: None, last_run: None }
    }

    /// A copy found again from its record, its texts not read yet: `hashes` is each text
    /// of its base, by its path in the folder, with a hash of it.
    pub(crate) fn found(n: Arc<AtomicU64>, hashes: Vec<(PathBuf, u64)>) -> Own {
        Own { world: None, n, texts: Vec::new(), hashes, last_change: None, last_run: None }
    }

    /// The bytes it holds parked.
    pub(crate) fn held(&self) -> usize {
        let texts: usize = self.texts.iter().map(|(path, text)| path.as_os_str().len() + text.len()).sum();
        texts + self.hashes.iter().map(|(path, _)| path.as_os_str().len() + 8).sum::<usize>()
    }

    /// Lets go of the texts, keeping a hash of each.
    fn slim(&mut self) {
        let texts = std::mem::take(&mut self.texts);
        self.hashes =
            texts.into_iter().map(|(path, text)| (path, super::files::hash(text.as_bytes()))).collect();
    }

    /// As the copy wakes, its texts as they are on disk now, from `base` (each text of the
    /// copy's base, by its path in the folder) for a file it did not hold: a file saved
    /// while it was parked is its last change, its line the first that is not as in the
    /// base.
    fn woken(&mut self, session: &Session, base: Vec<(PathBuf, String)>) {
        let hashes = std::mem::take(&mut self.hashes);
        if !self.texts.is_empty() || hashes.is_empty() {
            return;
        }
        let folder = session.folder().to_owned();
        let mut changed = None;
        for path in super::files::listed(&folder) {
            let file = folder.join(&path);
            let Ok(now) = std::fs::read_to_string(&file) else { continue };
            let was = hashes.iter().find(|(known, _)| *known == file).map(|(_, hash)| *hash);
            if was != Some(super::files::hash(now.as_bytes())) && changed.is_none() {
                let then = base.iter().find(|(known, _)| *known == file).map(|(_, text)| text.as_str());
                changed = Some((path.clone(), then.map_or(Some(1), |then| first_line(then, &now))));
            }
            self.texts.push((file, now));
        }
        if let Some((name, line)) = changed {
            let n = self.n.fetch_add(1, Ordering::Relaxed) + 1;
            self.last_change = Some(json!({
                "what": "file", "name": name, "line": line, "step": session.steps(), "n": n, "error": null,
            }));
        }
    }
}

/// Loads the copy's game, starts it where `start` says and tells `ready` its step and
/// checksum (or why it did not load); then answers what `asks` brings until the router
/// lets go of it, noting in `seen` while it is busy and where it stands after each.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run(
    project: PathBuf,
    tuned: Vec<(String, f64)>,
    start: Start,
    mut own: Own,
    base: Vec<(PathBuf, String)>,
    seen: Arc<Seen>,
    asks: Receiver<Ask>,
    ready: Sender<Result<(u64, u64), RemoteError>>,
) {
    let loaded =
        Session::from_source(&project, Source::disk(), None, &tuned, None).and_then(|mut session| {
            match start {
                Start::Now(kept, strayed) => {
                    session.game.put_back(&kept);
                    session.game.strayed = strayed;
                }
                Start::At(step) => session.seek(step)?,
            }
            Ok(session)
        });
    let mut session = match loaded {
        Ok(session) => session,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    own.woken(&session, base);
    session.copies.world = own.world.take();
    seen.note(&session, &own);
    if ready.send(Ok((session.steps(), session.checksum()))).is_err() {
        return;
    }
    for ask in asks {
        match ask {
            Ask::Line { line, command, dialect, granted, hand, who, reply } => {
                seen.busy.store(true, Ordering::Relaxed);
                take_in(&mut session, &mut own);
                session.hands.stand_in(hand, who.as_ref().map(|(who, agent)| (who.as_str(), *agent)));
                let folder = session.folder().to_owned();
                let answer = match dialect {
                    Dialect::Protocol => crate::rpc::answer(&line, &folder, |request| {
                        catalogue::call(&mut session, granted, &request.method, &request.params)
                    }),
                    Dialect::Mcp => crate::mcp::reply(crate::rpc::answer(&line, &folder, |request| {
                        crate::mcp::route(&mut crate::mcp::Local { session: &mut session, granted }, request)
                    })),
                };
                frost_profile::end_frame();
                let done = crate::hands::done(&session, &command, &Map::new(), None, None);
                if let Some((to_step, checksum, _)) = done.reached {
                    let n = own.n.fetch_add(1, Ordering::Relaxed) + 1;
                    let checksum = checksum.map(|checksum| format!("{checksum:016x}"));
                    own.last_run = Some(json!({"to_step": to_step, "checksum": checksum, "n": n}));
                }
                seen.note(&session, &own);
                seen.busy.store(false, Ordering::Relaxed);
                // The client may have gone; its answer goes with it.
                let _ = reply.send(answer);
            }
            Ask::Show(look) => {
                seen.busy.store(true, Ordering::Relaxed);
                super::stage::show(&mut session, look);
                seen.note(&session, &own);
                seen.busy.store(false, Ordering::Relaxed);
            }
            Ask::Take => {
                let step = session.steps();
                take_in(&mut session, &mut own);
                if session.steps() != step {
                    // What does not play that far stands where it stopped, and says so when asked.
                    let _ = session.seek(step);
                }
            }
            Ask::Park { reply } => {
                own.slim();
                own.world = session.copies.world.take();
                let parked =
                    Parked { moment: Box::new(session.game.keep()), strayed: session.game.strayed, own };
                let _ = reply.send(parked);
                return;
            }
        }
    }
    // Dropped while it was busy: its folder goes now that nothing of it runs.
    if seen.dropped.load(Ordering::Relaxed) {
        let _ = std::fs::remove_dir_all(session.folder());
    }
}

/// Takes in every file of the copy's game saved since it was read, as a save is taken in
/// under `frost dev`: a script's code is swapped and keeps its `state`, a picture is shown
/// as it is now, anything else loads the copy's game again (after which nothing more is
/// to be taken in). Each is kept as the copy's last change, with the first line of it
/// that is not as it was, or why it could not be taken in.
fn take_in(session: &mut Session, own: &mut Own) {
    for (file, taken) in session.take_in() {
        let line = std::fs::read_to_string(&file).ok().and_then(|now| {
            let at = own.texts.iter().position(|(known, _)| *known == file);
            let line = at.and_then(|at| first_line(&own.texts[at].1, &now)).or(at.is_none().then_some(1));
            match at {
                Some(at) => own.texts[at].1 = now,
                None => own.texts.push((file.clone(), now)),
            }
            line
        });
        let n = own.n.fetch_add(1, Ordering::Relaxed) + 1;
        let name = named(session.folder(), &file);
        let error = taken.err().map(|error| error.to_string());
        own.last_change = Some(json!({
            "what": "file", "name": name, "line": line, "step": session.steps(), "n": n, "error": error,
        }));
    }
}

/// A file's path from the copy's folder, with `/` between its parts.
fn named(folder: &Path, file: &Path) -> String {
    frost_platform::slashed(file.strip_prefix(folder).unwrap_or(file))
}

/// The first line, from 1, where two texts differ; `None` when they are the same.
pub(crate) fn first_line(old: &str, new: &str) -> Option<usize> {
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
