//! How far rollback sessions go on one machine: a measurement, not a test. Each is
//! ignored and prints one `NETSCALE {...}` line; `scripts/netscale` runs them by size and
//! writes the table in docs/multiplayer.md ("How far it goes").
//!
//! There is no relay: peers send to each other (a full mesh). So two things are measured,
//! everything on 127.0.0.1 in this one process:
//!
//! - `transport`: the link and the wire alone, no game. Every scripted peer is a real
//!   `Link` (its socket and its reading thread) and sends each other peer of its session
//!   an `Input` datagram 60 times a second, carrying every input that peer has not
//!   acknowledged, as a peer does; the receiver counts each input once, how late it came
//!   after its step was due, and how long its datagram took from the send to the read
//!   (the sender's time travels in `played`, which a scripted peer has no use for).
//! - `sessions`: whole clients. Every client is a `Session` of Duel playing with its peers
//!   by the clock, 60 steps a second, its player's input held by dice (each action at -1,
//!   0 or 1 for 1 to 20 steps), so every client simulates the whole world and plays it
//!   again on each wrong guess. Many sessions of two players, or one session of 2 to 8.
//!
//! Sizes come from the environment: `NETSCALE_SESSIONS`, `NETSCALE_PLAYERS`,
//! `NETSCALE_SECONDS`, `NETSCALE_THREADS` (the threads that turn the peers; a real client
//! is a process of its own, so these stand in for many machines' game loops), and for
//! `transport` run as several processes, `NETSCALE_PORT` and `NETSCALE_START_MS`.
//! CPU and memory are the whole process's (`ps`), reading threads included.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Barrier, Mutex};
use std::time::{Duration, Instant};

use frost_core::NetRequest;

use crate::net::link::{Link, OPENING};
use crate::net::wire::{self, Message};
use crate::net::NetHands;
use crate::session::Session;

const STEP: f64 = 1.0 / 60.0;

fn setting(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|value| value.parse().ok()).unwrap_or(default)
}

/// The one-minute load average, as the system gives it.
fn load() -> f64 {
    let said = std::process::Command::new("sysctl").args(["-n", "vm.loadavg"]).output();
    said.ok()
        .and_then(|out| String::from_utf8_lossy(&out.stdout).split_whitespace().nth(1)?.parse().ok())
        .unwrap_or(f64::NAN)
}

/// A `ps` time (`M:SS.cc`, `H:MM:SS`) in seconds.
fn seconds_of(time: &str) -> f64 {
    time.split(':').fold(0.0, |sum, part| sum * 60.0 + part.parse::<f64>().unwrap_or(f64::NAN))
}

/// Two columns of `ps` for this process: a time in seconds and a number.
fn ps(columns: &str) -> (f64, u64) {
    let pid = std::process::id().to_string();
    let said = std::process::Command::new("ps").args(["-o", columns, "-p", &pid]).output();
    let text = said.map(|out| String::from_utf8_lossy(&out.stdout).into_owned()).unwrap_or_default();
    let mut words = text.split_whitespace();
    let time = words.next().map_or(f64::NAN, seconds_of);
    (time, words.next().and_then(|number| number.parse().ok()).unwrap_or(0))
}

/// This process's CPU seconds so far (every thread) and its resident memory in KB.
fn usage() -> (f64, u64) {
    ps("cputime=,rss=")
}

/// This process's CPU seconds in its own code, the system's calls left out.
fn user_time() -> (f64, u64) {
    ps("utime=,rss=")
}

/// The value below which `share` of `sorted` lies.
fn quantile(sorted: &[f64], share: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    sorted[((sorted.len() - 1) as f64 * share).round() as usize]
}

/// Times in steps of 10 microseconds up to 200 ms, and the longest: a spread whose memory
/// does not grow with the run, so the process's memory is the links'.
struct Spread {
    counts: Vec<u32>,
    n: u64,
    most_ms: f64,
}

impl Spread {
    fn new() -> Self {
        Self { counts: vec![0; 20_000], n: 0, most_ms: 0.0 }
    }

    fn add(&mut self, ms: f64) {
        self.counts[((ms.max(0.0) * 100.0) as usize).min(19_999)] += 1;
        self.n += 1;
        self.most_ms = self.most_ms.max(ms);
    }

    fn take(&mut self, other: &Spread) {
        for (mine, theirs) in self.counts.iter_mut().zip(&other.counts) {
            *mine += theirs;
        }
        self.n += other.n;
        self.most_ms = self.most_ms.max(other.most_ms);
    }

    /// The time below which `share` of them lies, in milliseconds.
    fn quantile(&self, share: f64) -> f64 {
        let mut left = (self.n as f64 * share) as u64;
        for (bucket, count) in self.counts.iter().enumerate() {
            if left < u64::from(*count) {
                return bucket as f64 / 100.0;
            }
            left -= u64::from(*count);
        }
        self.most_ms
    }

    fn over(&self, ms: f64) -> u64 {
        self.counts[(ms * 100.0) as usize..].iter().map(|count| u64::from(*count)).sum()
    }
}

/// One scripted peer of the transport measurement.
struct Wired {
    link: Link,
    session: u32,
    me: u8,
    /// The other peers: player and address.
    others: Vec<(u8, SocketAddr)>,
    /// The newest of our steps each player acknowledged, by player.
    acked: Vec<u64>,
    /// The newest step of each player's we hold, by player.
    got: Vec<u64>,
    sent: u64,
}

#[test]
#[ignore = "a measurement: scripts/netscale"]
fn transport() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let sessions = setting("NETSCALE_SESSIONS", 100);
    let players = setting("NETSCALE_PLAYERS", 2).clamp(2, 8);
    let seconds = setting("NETSCALE_SECONDS", 10);
    let threads = setting("NETSCALE_THREADS", 4).max(1);
    // The first port to bind, one a peer from there; 0 for any free port, of which this
    // system has 16,384.
    let port = setting("NETSCALE_PORT", 0);
    // When the clock starts, in milliseconds since 1970: several processes of this test
    // then run together. 0: as soon as the links are bound.
    let start_ms = setting("NETSCALE_START_MS", 0);
    let load_before = load();
    // Bound before anything is timed; a socket that cannot be had is where it stops.
    let mut peers = Vec::new();
    let mut refused = None;
    'bind: for s in 0..sessions {
        let mut links = Vec::new();
        for p in 0..players {
            let address = if port == 0 { 0 } else { port + s * players + p };
            match Link::bind(&format!("127.0.0.1:{address}")) {
                Ok(link) => links.push(link),
                Err(error) => {
                    refused = Some(error.to_string());
                    break 'bind;
                }
            }
        }
        let addresses: Vec<SocketAddr> = links.iter().map(|link| link.address().unwrap()).collect();
        for (me, link) in links.into_iter().enumerate() {
            // As a peer that is playing: its reading thread hands the inputs on (`link.rs`).
            {
                let mut answering = link.answering();
                answering.session = s as u32 + 1;
                answering.idle = false;
            }
            let others = addresses
                .iter()
                .enumerate()
                .filter(|(p, _)| *p != me)
                .map(|(p, at)| (p as u8, *at))
                .collect();
            peers.push(Wired {
                link,
                session: s as u32 + 1,
                me: me as u8,
                others,
                acked: vec![0; players],
                got: vec![0; players],
                sent: 0,
            });
        }
    }
    // A link refused for want of a thread leaves none for the threads that turn the
    // peers: the last sessions bound give theirs back.
    if refused.is_some() {
        peers.truncate(peers.len().saturating_sub((threads + 8).next_multiple_of(players)));
    }
    let bound = peers.len();
    let steps = seconds as u64 * 60;
    let mut shares: Vec<Vec<Wired>> = (0..threads).map(|_| Vec::new()).collect();
    for (k, peer) in peers.into_iter().enumerate() {
        shares[k % threads].push(peer);
    }
    let since_1970 = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    let wait = Duration::from_millis(start_ms as u64).saturating_sub(since_1970());
    let started_late = start_ms != 0 && wait.is_zero();
    std::thread::sleep(wait);
    let (cpu_before, _) = usage();
    let (user_before, _) = user_time();
    let start = Instant::now();
    let behind = AtomicUsize::new(0);
    let results: Vec<(Vec<Wired>, Spread, Spread)> = std::thread::scope(|scope| {
        let handles: Vec<_> = shares
            .into_iter()
            .map(|mut mine| {
                let behind = &behind;
                scope.spawn(move || {
                    let (mut late, mut transit) = (Spread::new(), Spread::new());
                    let mut buffer = [0_u8; 2048];
                    let mut most_behind = 0_u64;
                    let end = start + Duration::from_secs(seconds as u64);
                    // The clock's steps, then 500 ms for what is on the way.
                    while start.elapsed() < Duration::from_secs(seconds as u64) + Duration::from_millis(500) {
                        let now = Instant::now();
                        let due = ((now - start).as_secs_f64() / STEP) as u64;
                        for peer in &mut mine {
                            if now < end {
                                most_behind = most_behind.max(due.saturating_sub(peer.sent));
                                while peer.sent < due.min(steps) {
                                    peer.sent += 1;
                                    for &(player, to) in &peer.others {
                                        let first = peer.acked[usize::from(player)] + 1;
                                        let count = (peer.sent + 1 - first).min(64);
                                        let first = peer.sent + 1 - count;
                                        let acks: Vec<(u8, u64)> = (0..players as u8)
                                            .filter(|p| *p != peer.me)
                                            .map(|p| (p, peer.got[usize::from(p)]))
                                            .collect();
                                        let message = Message::Input {
                                            player: peer.me,
                                            first,
                                            actions: 1,
                                            values: (first..=peer.sent)
                                                .map(|s| (s % 3) as f32 - 1.0)
                                                .collect(),
                                            acks,
                                            // A scripted peer plays nothing: the field
                                            // carries when it was sent, in microseconds.
                                            played: start.elapsed().as_micros() as u64,
                                        };
                                        peer.link.send(to, wire::write(peer.session, peer.me, &message));
                                    }
                                }
                            }
                            while let Some((n, _)) = peer.link.receive(&mut buffer) {
                                let Some(datagram) = wire::read(&buffer[..n]) else { continue };
                                let Message::Input { player, first, values, acks, played, .. } =
                                    datagram.message
                                else {
                                    continue;
                                };
                                let newest = first + values.len() as u64 - 1;
                                let at = start.elapsed().as_secs_f64();
                                transit.add((at - played as f64 / 1e6) * 1000.0);
                                let got = &mut peer.got[usize::from(player)];
                                for step in (*got + 1).max(first)..=newest {
                                    late.add((at - step as f64 * STEP) * 1000.0);
                                }
                                *got = (*got).max(newest);
                                if let Some((_, step)) = acks.iter().find(|(p, _)| *p == peer.me) {
                                    let acked = &mut peer.acked[usize::from(player)];
                                    *acked = (*acked).max(*step);
                                }
                            }
                        }
                        std::thread::sleep(Duration::from_micros(500));
                    }
                    behind.fetch_max(most_behind as usize, Ordering::Relaxed);
                    (mine, late, transit)
                })
            })
            .collect();
        handles.into_iter().map(|handle| handle.join().unwrap()).collect()
    });
    let wall = start.elapsed().as_secs_f64();
    let (cpu_after, rss) = usage();
    let (user_after, _) = user_time();
    let load_after = load();
    let (mut late, mut transit) = (Spread::new(), Spread::new());
    let (mut datagrams_sent, mut datagrams_received, mut expected, mut sent_steps) = (0, 0, 0_u64, 0);
    for (mine, lates, transits) in &results {
        late.take(lates);
        transit.take(transits);
        for peer in mine {
            datagrams_sent += peer.link.sent;
            datagrams_received += peer.link.received;
            sent_steps += peer.sent;
            expected += peer.sent * peer.others.len() as u64;
        }
    }
    let delivered = late.n;
    let cpu = cpu_after - cpu_before;
    println!(
        "NETSCALE {{\"kind\":\"transport\",\"sessions\":{},\"players\":{players},\"peers\":{bound},\"threads\":{threads},\"seconds\":{seconds},\"wall\":{wall:.2},\"started_late\":{started_late},\"load_before\":{load_before:.1},\"load_after\":{load_after:.1},\"steps_sent\":{sent_steps},\"inputs_expected\":{expected},\"inputs_delivered\":{delivered},\"inputs_lost\":{},\"inputs_per_s\":{:.0},\"late_over_frame\":{},\"late_p50_ms\":{:.2},\"late_p99_ms\":{:.2},\"late_max_ms\":{:.2},\"transit_p50_ms\":{:.2},\"transit_p99_ms\":{:.2},\"transit_max_ms\":{:.2},\"datagrams_sent\":{datagrams_sent},\"datagrams_received\":{datagrams_received},\"most_steps_behind\":{},\"cpu_s\":{cpu:.2},\"cpu_user_s\":{:.2},\"cpu_us_per_datagram\":{:.2},\"rss_kb\":{rss},\"refused\":{}}}",
        bound / players,
        expected.saturating_sub(delivered),
        delivered as f64 / seconds as f64,
        late.over(STEP * 1000.0),
        late.quantile(0.5),
        late.quantile(0.99),
        late.most_ms,
        transit.quantile(0.5),
        transit.quantile(0.99),
        transit.most_ms,
        behind.load(Ordering::Relaxed),
        user_after - user_before,
        cpu * 1e6 / datagrams_received.max(1) as f64,
        refused.map_or("null".to_owned(), |said| format!("{said:?}")),
    );
}

/// Duel for `players`: the fixture itself for 2 and 4; for more, a copy of the four's
/// court in a folder of its own with that many players and no recording (players past
/// the fourth have no paddle: their inputs travel and are rolled back, and move nothing).
fn duel_for(players: usize) -> PathBuf {
    let duel = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/duel");
    match players {
        2 => return duel.join("game.toml"),
        4 => return duel.join("four.toml"),
        _ => {}
    }
    let folder = std::env::temp_dir().join(format!("netscale-{}-{players}", std::process::id()));
    std::fs::create_dir_all(folder.join("sounds")).unwrap();
    for file in ["square.toml", "duel.luau", "sounds/hit.wav", "sounds/point.wav"] {
        std::fs::copy(duel.join(file), folder.join(file)).unwrap();
    }
    let four = std::fs::read_to_string(duel.join("four.toml")).unwrap();
    let mut game = String::new();
    let mut skipping = false;
    for line in four.lines() {
        if line == "[input]" {
            break;
        }
        if ["shots", "replay", "checkpoints"].iter().any(|key| line.starts_with(key)) {
            skipping = line.trim_end().ends_with('[');
            continue;
        }
        if skipping {
            skipping = line != "]";
            continue;
        }
        game.push_str(line);
        game.push('\n');
    }
    game.push_str(&format!("[input]\nactions = [\"move\"]\nplayers = {players}\n"));
    std::fs::write(folder.join("game.toml"), game).unwrap();
    folder.join("game.toml")
}

/// A free port of this machine, for a host to be asked to take.
fn free_address() -> String {
    let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.local_addr().unwrap().to_string()
}

/// One client of the sessions measurement.
struct Client {
    session_number: usize,
    game: Session,
    /// Each action's value and the step it is held until.
    hold: (f32, u64),
    dice: u64,
    most_behind: u64,
    failed: Option<String>,
}

impl Client {
    fn roll(&mut self) -> u64 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        self.dice
    }

    /// Holds the dice's input for `step`.
    fn hold_for(&mut self, step: u64) {
        if self.hold.1 <= step {
            let value = (self.roll() % 3) as f32 - 1.0;
            let until = step + 1 + self.roll() % 20;
            self.hold = (value, until);
        }
        self.game.net_hold(&[self.hold.0]);
    }

    /// A turn: what came is read and inputs are sent, then the steps the clock owes up to
    /// `due` are played, as far as the window lets.
    fn turn(&mut self, due: u64) {
        if self.failed.is_some() {
            return;
        }
        let turned = (|| {
            if !self.game.net_live() {
                return self.game.net_answer(NetHands::Held).map(|_| ());
            }
            self.game.net_pump(NetHands::Held)?;
            loop {
                let played = self.game.net_report().map_or(0, |report| report.played);
                if played >= due {
                    return Ok(());
                }
                let next = self.game.net_next_given();
                self.hold_for(next);
                if !self.game.net_step(NetHands::Held, due)? {
                    return Ok(());
                }
            }
        })();
        if let Err(error) = turned {
            self.failed = Some(error.to_string());
        }
    }
}

#[test]
#[ignore = "a measurement: scripts/netscale"]
fn sessions() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let sessions = setting("NETSCALE_SESSIONS", 10);
    let players = setting("NETSCALE_PLAYERS", 2);
    let seconds = setting("NETSCALE_SECONDS", 10);
    let threads = setting("NETSCALE_THREADS", 4).max(1);
    let steps = seconds as u64 * 60;
    let file = duel_for(players);
    let addresses: Vec<String> = (0..sessions).map(|_| free_address()).collect();
    let clients = sessions * players;
    let live = AtomicUsize::new(0);
    let gate = Barrier::new(threads + 1);
    let start_at: Mutex<Option<Instant>> = Mutex::new(None);
    let load_before = load();
    let (cpu_setup, _) = usage();
    /// What one client came to: its session, its player, its report, why it stopped, its memory.
    type Came = (usize, u8, crate::net::NetReport, Option<String>, u64);
    let (results, cpu_before, rss_live, ready_s): (Vec<Vec<Came>>, f64, u64, f64) =
        std::thread::scope(|scope| {
            let setup = Instant::now();
            let handles: Vec<_> = (0..threads)
                .map(|t| {
                    let (file, addresses, live, gate, start_at) =
                        (&file, &addresses, &live, &gate, &start_at);
                    scope.spawn(move || {
                        // Client k is player k % players of session k / players.
                        let mut mine: Vec<Client> = (t..clients)
                            .step_by(threads)
                            .map(|k| {
                                let mut game = Session::load(file).unwrap();
                                let session_number = k / players;
                                game.game.net_address = Some(addresses[session_number].clone());
                                let request = if k % players == 0 {
                                    NetRequest::Host { address: None }
                                } else {
                                    NetRequest::Join { address: None }
                                };
                                game.game.net_asked.push(request);
                                Client {
                                    session_number,
                                    game,
                                    hold: (0.0, 0),
                                    dice: (k as u64 + 1) * 0x9e37_79b9,
                                    most_behind: 0,
                                    failed: None,
                                }
                            })
                            .collect();
                        // Every client of every thread in, then the clock starts for all.
                        let mut counted = 0;
                        while live.load(Ordering::SeqCst) < clients {
                            for client in &mut mine {
                                client.turn(0);
                            }
                            let now_live = mine.iter().filter(|client| client.game.net_live()).count();
                            live.fetch_add(now_live - counted, Ordering::SeqCst);
                            counted = now_live;
                            std::thread::sleep(Duration::from_millis(1));
                            if mine.iter().any(|client| client.failed.is_some()) {
                                break;
                            }
                        }
                        gate.wait();
                        gate.wait();
                        let start = start_at.lock().unwrap().unwrap();
                        let end = start + Duration::from_secs(seconds as u64);
                        // By the clock; then up to 10 s more for the last steps to be confirmed.
                        loop {
                            let now = Instant::now();
                            let due = (((now - start).as_secs_f64() / STEP) as u64).min(steps);
                            for client in &mut mine {
                                client.turn(due);
                                if now < end {
                                    let played = client.game.net_report().map_or(0, |report| report.played);
                                    client.most_behind = client.most_behind.max(due.saturating_sub(played));
                                }
                            }
                            let done = mine
                                .iter()
                                .all(|client| client.failed.is_some() || client.game.net_done(steps));
                            if (now >= end && done) || now > end + Duration::from_secs(10) {
                                break;
                            }
                            std::thread::sleep(Duration::from_micros(500));
                        }
                        gate.wait();
                        let out: Vec<_> = mine
                            .iter()
                            .map(|client| {
                                let report = client.game.net_report().unwrap_or_default();
                                (
                                    client.session_number,
                                    report.player,
                                    report,
                                    client.failed.clone(),
                                    client.most_behind,
                                )
                            })
                            .collect();
                        // Kept until every thread has its reports: a peer leaving early is no measure.
                        gate.wait();
                        out
                    })
                })
                .collect();
            gate.wait();
            let ready_s = setup.elapsed().as_secs_f64();
            let (cpu_before, _) = usage();
            *start_at.lock().unwrap() = Some(Instant::now());
            gate.wait();
            gate.wait();
            let (_, rss_live) = usage();
            gate.wait();
            let results = handles.into_iter().map(|handle| handle.join().unwrap()).collect();
            (results, cpu_before, rss_live, ready_s)
        });
    let start = start_at.lock().unwrap().unwrap();
    let wall = start.elapsed().as_secs_f64();
    let (cpu_after, _) = usage();
    let load_after = load();
    let all: Vec<_> = results.into_iter().flatten().collect();
    let failed: Vec<&String> = all.iter().filter_map(|(_, _, _, failed, _)| failed.as_ref()).collect();
    let mut agreed = 0;
    for s in 0..sessions {
        let sums: Vec<&Vec<u64>> = all.iter().filter(|one| one.0 == s).map(|one| &one.2.sums).collect();
        let common = sums.iter().map(|one| one.len()).min().unwrap_or(0);
        if common as u64 >= steps && sums.iter().all(|one| one[..common] == sums[0][..common]) {
            agreed += 1;
        }
    }
    let sum = |pick: &dyn Fn(&crate::net::NetReport) -> u64| all.iter().map(|one| pick(&one.2)).sum::<u64>();
    let first_plays = sum(&|report| report.counters.steps);
    let replayed = sum(&|report| report.counters.replayed);
    let rollbacks = sum(&|report| report.counters.rollbacks);
    let stalls = sum(&|report| report.counters.stalls);
    let sent = sum(&|report| report.sent);
    let received = sum(&|report| report.received);
    let slowest_us = all.iter().map(|one| one.2.counters.slowest_us).max().unwrap_or(0);
    let most_behind = all.iter().map(|one| one.4).max().unwrap_or(0);
    let mut behind: Vec<f64> = all.iter().map(|one| one.4 as f64).collect();
    behind.sort_by(f64::total_cmp);
    let cpu = cpu_after - cpu_before;
    let n = all.len().max(1) as f64;
    println!(
        "NETSCALE {{\"kind\":\"sessions\",\"sessions\":{sessions},\"players\":{players},\"clients\":{},\"threads\":{threads},\"seconds\":{seconds},\"ready_s\":{ready_s:.2},\"wall\":{wall:.2},\"load_before\":{load_before:.1},\"load_after\":{load_after:.1},\"sessions_agreed\":{agreed},\"failed\":{},\"first_failure\":{},\"steps_first\":{first_plays},\"steps_replayed\":{replayed},\"rollbacks\":{rollbacks},\"stalls\":{stalls},\"slowest_frame_us\":{slowest_us},\"behind_p50\":{},\"behind_max\":{most_behind},\"datagrams_sent_per_client_s\":{:.0},\"datagrams_received_per_client_s\":{:.0},\"cpu_s\":{cpu:.2},\"cpu_setup_s\":{:.2},\"cpu_ms_per_client_s\":{:.2},\"cpu_us_per_step\":{:.1},\"rss_kb\":{rss_live},\"rss_kb_per_client\":{:.0}}}",
        all.len(),
        failed.len(),
        failed.first().map_or("null".to_owned(), |said| format!("{said:?}")),
        quantile(&behind, 0.5),
        sent as f64 / n / seconds as f64,
        received as f64 / n / seconds as f64,
        cpu_before - cpu_setup,
        cpu * 1000.0 / n / wall,
        cpu * 1e6 / (first_plays + replayed).max(1) as f64,
        rss_live as f64 / n,
    );
    if players > 4 {
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }
}
