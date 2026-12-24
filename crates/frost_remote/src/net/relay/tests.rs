//! The relay on loopback: rooms, refusals, tokens, no amplification, sealed packets,
//! inputs both ways and the checksum compare (attacks on it: `attacks.rs`). And two measurements (ignored) that `scripts/netscale relay` runs as
//! two processes: `serve`, one relay, and `drive`, many scripted clients.

use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::client::{Pinned, Relayed};
use super::clock::CAP;
use super::server::Relay;
use super::settings::Settings;
use super::token::Token;
use super::wire::{self, Ask, Code};
use super::SEATS;
use crate::net::wire::{self as net_wire, Input, Message, MOST};

pub(super) const GAME: &str = "com.example.duel@1.0";
pub(super) const WAIT: Duration = Duration::from_secs(5);

/// A key file of these tests, only its owner may read.
pub(super) fn key_file() -> String {
    static FILE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    FILE.get_or_init(|| {
        let file = frost_platform::test_folder().join(format!("relay-tests-{}.key", std::process::id()));
        let key = "0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c4b5a69788796a5b4c3d2e1f0";
        frost_platform::write_private(&file, key.as_bytes()).unwrap();
        file.to_string_lossy().into_owned()
    })
    .clone()
}

pub(super) fn settings(pairs: &[(&str, String)]) -> Settings {
    let pairs: Vec<(String, String)> =
        pairs.iter().map(|(k, v)| (format!("FROST_RELAY_{k}"), v.clone())).collect();
    let lookup = move |name: &str| {
        pairs.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()).or_else(|| match name {
            "FROST_RELAY_LISTEN" => Some("127.0.0.1:0".to_owned()),
            "FROST_RELAY_GAMES" => Some("com.example.duel@1.*".to_owned()),
            "FROST_RELAY_KEY_FILE" => Some(key_file()),
            "FROST_RELAY_LOG" => Some("error".to_owned()),
            _ => None,
        })
    };
    Settings::read(&lookup, None).unwrap()
}

/// A token for `GAME` as a game's server mints it: to create (`None`) or join a room,
/// expiring `ttl` seconds from now (before now when negative).
pub(super) fn token(settings: &Settings, room: Option<Code>, ttl: i64) -> Vec<u8> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let expires = now.saturating_add_signed(ttl);
    let minted = Token { expires, room, game: GAME.into(), user: "player 7".into(), owned: vec![7] }
        .mint(&settings.key.token_key());
    Token::bytes_of(&minted).unwrap()
}

/// A relay in a thread of this test, stopped when dropped.
pub(super) struct Running {
    pub(super) address: SocketAddr,
    pub(super) settings: Settings,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<Relay>>,
}

impl Running {
    pub(super) fn start(settings: Settings) -> Self {
        Self::of(Relay::bind(settings).unwrap())
    }
    /// A relay that was stopped, going on.
    pub(super) fn of(mut relay: Relay) -> Self {
        let settings = relay.settings.clone();
        let address = relay.address().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let thread = std::thread::spawn(move || {
            relay.run(&stopping);
            relay
        });
        Self { address, settings, stop, thread: Some(thread) }
    }
    /// This relay pinned, with a token.
    pub(super) fn pinned<'a>(&self, token: &'a [u8]) -> Pinned<'a> {
        Pinned { relay: self.address, public: self.settings.key.public(), token }
    }
    pub(super) fn stop(mut self) -> Relay {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take().unwrap().join().unwrap()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub(super) fn input(relayed: &mut Relayed, first: u64, steps: u64, acks: &[(u8, u64)]) {
    let values: Vec<f32> = (first..first + steps).flat_map(|s| [s as f32, (s % 2) as f32]).collect();
    let mut out = Vec::new();
    let played = first + steps - 1;
    net_wire::write_input(
        &mut out,
        relayed.session,
        relayed.seat,
        &Input { player: relayed.seat, first, actions: 2, values: &values, acks, played },
    );
    relayed.send(&out);
}

/// A room for `players` that waits ten seconds for a late input, so that a busy machine
/// rules none late.
pub(super) fn create(players: u8, begin_with: u8, listed: bool) -> Ask {
    Ask::Create { players, begin_with, late_ms: 10_000, listed }
}

pub(super) fn any(players: u8, begin_with: u8) -> Ask {
    Ask::Any { players, begin_with, late_ms: 10_000 }
}

/// The next `RUNS`: each seat, its first step and its values (its runs as one: a run ends
/// where its page's word is, `page_tests`), and the newest step of the reader's own the
/// relay heard.
pub(super) fn heard(relayed: &mut Relayed) -> (Vec<(u8, u64, Vec<f32>)>, u64) {
    let (mut values, mut runs) = (Vec::new(), Vec::new());
    let said = wire::read_runs(&next(relayed), 2, &mut values, &mut runs).expect("RUNS");
    assert_eq!(said.session, relayed.session);
    let mut seats: Vec<(u8, u64, Vec<f32>)> = Vec::new();
    for run in &runs {
        let values = &values[run.at..][..run.steps * 2];
        match seats.last_mut() {
            Some((seat, first, before))
                if (*seat, *first + before.len() as u64 / 2) == (run.player, run.first) =>
            {
                before.extend_from_slice(values);
            }
            _ => seats.push((run.player, run.first, values.to_vec())),
        }
    }
    (seats, said.newest)
}

/// Waits for the next datagram of the relay, but its word of the room.
pub(super) fn next(relayed: &mut Relayed) -> Vec<u8> {
    let until = Instant::now() + WAIT;
    while Instant::now() < until {
        // Who is in the room is told when it changes: the tests of that read it themselves.
        if let Some(bytes) = relayed.receive().filter(|bytes| wire::read_room(bytes).is_none()) {
            return bytes;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the relay said nothing");
}

#[test]
fn rooms_are_made_joined_and_listed_and_inputs_and_a_difference_go_through_the_relay() {
    let running = Running::start(settings(&[]));
    let made = token(&running.settings, None, 30);
    let mut host =
        Relayed::connect(&running.pinned(&made), "127.0.0.1:0", GAME, 77, 2, create(2, 2, true), WAIT)
            .unwrap();
    assert_eq!((host.seat, host.room.players), (0, 2));
    assert!(host.room.code.iter().all(|symbol| wire::SYMBOLS.contains(symbol)));
    let listed = Relayed::list(&running.pinned(&made), GAME, WAIT).unwrap();
    assert_eq!(listed, vec![wire::Listed { code: host.room.code, players: 2, seated: 1 }]);

    let join = token(&running.settings, Some(host.room.code), 30);
    let mut guest = Relayed::connect(
        &running.pinned(&join),
        "127.0.0.1:0",
        GAME,
        77,
        2,
        Ask::Join { code: host.room.code },
        WAIT,
    )
    .unwrap();
    assert_eq!((guest.seat, guest.session), (1, host.session));
    assert!(
        Relayed::list(&running.pinned(&made), GAME, WAIT).unwrap().is_empty(),
        "a full room is not listed"
    );

    // The host's steps 1 to 3 go to the guest as they come.
    input(&mut host, 1, 3, &[]);
    assert_eq!(heard(&mut guest), (vec![(0, 1, vec![1.0, 1.0, 2.0, 0.0, 3.0, 1.0])], 0));
    // The guest's 1 to 2 go to the host, whose own 3 come back as they count.
    input(&mut guest, 1, 2, &[(0, 3)]);
    let own = (0, 1, vec![1.0, 1.0, 2.0, 0.0, 3.0, 1.0]);
    assert_eq!(heard(&mut host), (vec![own, (1, 1, vec![1.0, 1.0, 2.0, 0.0])], 3));
    // Acknowledged: only what is new comes, and the guest's own.
    input(&mut host, 4, 1, &[(0, 3), (1, 2)]);
    assert_eq!(heard(&mut guest), (vec![(0, 4, vec![4.0, 0.0]), (1, 1, vec![1.0, 1.0, 2.0, 0.0])], 2));
    // Nothing new (a repeat): what was sent and not acknowledged goes again.
    input(&mut guest, 3, 1, &[(0, 4), (1, 2)]);
    input(&mut guest, 3, 1, &[(0, 4), (1, 2)]);
    for _ in 0..2 {
        assert_eq!(heard(&mut host), (vec![(0, 4, vec![4.0, 0.0]), (1, 3, vec![3.0, 1.0])], 4));
    }

    // The checksums of step 60 differ: the relay names the step and the player.
    let sum = |relayed: &mut Relayed, step: u64, sum: u64| {
        let bytes = net_wire::write(relayed.session, relayed.seat, &Message::Sum { step, sum });
        relayed.send(&bytes);
    };
    sum(&mut host, 30, 5);
    sum(&mut guest, 30, 5);
    sum(&mut host, 60, 9);
    sum(&mut guest, 60, 10);
    assert_eq!(wire::read_differs(&next(&mut host)), Some((60, 1)));
    assert_eq!(wire::read_differs(&next(&mut guest)), Some((60, 1)));
    let code = host.room.code;

    let bye = net_wire::write(host.session, 0, &Message::Bye { from: 5 });
    host.send(&bye);
    guest.send(&bye);
    std::thread::sleep(Duration::from_millis(50));
    let relay = running.stop();
    assert_eq!(relay.differs(&code), None, "the room closed with its last player");
    assert_eq!(relay.sizes(), (0, 0));
    assert_eq!(relay.counts.inputs_in, 7);
    assert_eq!(relay.counts.handshakes, 4);
}

#[test]
fn new_inputs_go_on_to_the_one_other_player_and_with_more_the_sender_is_answered() {
    let running = Running::start(settings(&[("TOKENS", "open".into())]));
    let pinned = running.pinned(&[]);
    let connect = |ask| Relayed::connect(&pinned, "127.0.0.1:0", GAME, 1, 2, ask, WAIT).unwrap();
    // A game of three begun with two: the host's step goes to the other, and the seat no
    // one has is no person's.
    let mut host = connect(create(3, 2, false));
    let mut second = connect(Ask::Join { code: host.room.code });
    input(&mut host, 1, 1, &[]);
    let (runs, _) = heard(&mut second);
    assert_eq!(runs[0], (0, 1, vec![1.0, 1.0]));
    assert_eq!((runs.len(), runs[1].0, crate::net::rollback::away(&runs[1].2)), (2, 2, true));
    // Begun with three: the sender is answered, with what it lacks.
    let mut host = connect(create(3, 3, false));
    let mut second = connect(Ask::Join { code: host.room.code });
    let mut third = connect(Ask::Join { code: host.room.code });
    input(&mut host, 1, 1, &[]);
    next(&mut host);
    input(&mut second, 1, 1, &[(0, 1)]);
    assert_eq!(heard(&mut second), (vec![(1, 1, vec![1.0, 1.0])], 1));
    input(&mut third, 1, 1, &[]);
    assert_eq!(heard(&mut third).0.iter().map(|run| run.0).collect::<Vec<_>>(), [0, 1, 2]);
    let relay = running.stop();
    // Five challenges and five answers; who is in, told to every seat when the game begins
    // (two and three) and to the one before the last who came (one); then one datagram for
    // each of four in.
    assert_eq!(relay.counts.datagrams_out, 5 + 5 + (2 + 3) + 1 + 4);
}

/// The relay says when a game begins: with as many as it begins with there, the same seats
/// to everyone, and a player who had a seat and was not there then is not one of them.
#[test]
fn a_game_begins_with_the_players_who_are_there_and_the_relay_says_who() {
    let mut relay = Relay::bind(settings(&[("TOKENS", "open".into())])).unwrap();
    let said = |client: &mut Relayed| {
        let mut last = None;
        std::thread::sleep(Duration::from_millis(5));
        while let Some(bytes) = client.receive() {
            last = wire::read_room(&bytes).map(|(_, _, room)| (room.there, room.begun)).or(last);
        }
        last
    };
    let ask = |client: &mut Relayed| {
        let mut out = Vec::new();
        wire::ask_room(&mut out, client.session, client.seat);
        client.send(&out);
    };
    let (address, public) = (relay.address().unwrap(), relay.settings.key.public());
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = Arc::clone(&stop);
    let thread = std::thread::spawn(move || relay.run(&stopping));
    let pinned = Pinned { relay: address, public, token: &[] };
    let connect = |ask| Relayed::connect(&pinned, "127.0.0.1:0", GAME, 1, 2, ask, WAIT);
    let mut host = connect(create(4, 2, false)).unwrap();
    // The host is away for longer than it counts as there: its seat is kept, and the next
    // player to come waits with it.
    std::thread::sleep(Duration::from_millis(2_100));
    let mut guest = connect(Ask::Join { code: host.room.code }).unwrap();
    assert_eq!((guest.seat, said(&mut guest)), (1, None));
    assert_eq!((guest.room.there, guest.room.begun), (0b10, false));
    ask(&mut host);
    assert_eq!(said(&mut host), Some((0b11, true)), "it is back: two are there");
    assert_eq!(said(&mut guest), Some((0b11, true)));
    let late = connect(Ask::Join { code: host.room.code }).unwrap();
    assert_eq!((late.seat, late.room.begun, late.room.late), (2, true, false), "a seat no one has is free");

    // Any room: the first makes one, the next takes a seat in it, one that came by a code
    // finds none to be put in.
    let first = connect(any(4, 3)).unwrap();
    let second = connect(any(4, 3)).unwrap();
    assert_eq!((first.seat, second.seat, second.room.code), (0, 1, first.room.code));
    assert_ne!(first.room.code, host.room.code);
    // Three are there with the third, and the game begins without a fourth.
    let mut third = connect(any(4, 3)).unwrap();
    assert_eq!(said(&mut third), Some((0b111, true)));
    let fourth = connect(any(4, 3)).unwrap();
    assert_eq!((fourth.seat, fourth.room.code), (3, first.room.code), "played in, with a seat no one has");
    assert_ne!(connect(any(4, 3)).unwrap().room.code, first.room.code, "a full one");
    stop.store(true, Ordering::Relaxed);
    thread.join().unwrap();
}

#[test]
fn the_relay_refuses_in_the_engine_s_words_and_never_answers_a_stranger_with_more_than_it_sent() {
    let running =
        Running::start(settings(&[("RATE_ADDRESS", "100,100,100".into()), ("TOKENS", "open".into())]));
    let relay = running.address;
    let refused = |files: u64, ask: Ask, game: &str| {
        Relayed::connect(&running.pinned(&[]), "127.0.0.1:0", game, files, 2, ask, WAIT).err().unwrap()
    };
    assert_eq!(refused(1, Ask::Join { code: *b"ZZZZZZ" }, GAME).code(), "E0584");
    assert_eq!(refused(1, create(2, 2, false), "com.example.other@1.0").code(), "E0584");
    assert_eq!(refused(1, create(17, 17, false), GAME).code(), "E0584");
    let host =
        Relayed::connect(&running.pinned(&[]), "127.0.0.1:0", GAME, 1, 2, create(2, 2, false), WAIT).unwrap();
    // An open relay says one sentence for a code of no room, of other files, or full: a
    // guesser learns nothing of which codes are in use.
    let said = |error: crate::error::RemoteError, code: &[u8; 6]| {
        assert_eq!(error.code(), "E0584");
        error.to_string().replace(std::str::from_utf8(code).unwrap(), "CODE")
    };
    let nothing = said(refused(1, Ask::Join { code: *b"ZZZZZZ" }, GAME), b"ZZZZZZ");
    assert!(nothing.contains("has a seat for this game and its files"), "{nothing}");
    assert_eq!(said(refused(2, Ask::Join { code: host.room.code }, GAME), &host.room.code), nothing);
    let _guest = Relayed::connect(
        &running.pinned(&[]),
        "127.0.0.1:0",
        GAME,
        1,
        2,
        Ask::Join { code: host.room.code },
        WAIT,
    )
    .unwrap();
    assert_eq!(said(refused(1, Ask::Join { code: host.room.code }, GAME), &host.room.code), nothing);

    // A relay pinned by another key: its answers do not open, and it is not believed.
    let wrong = Pinned { public: super::secure::RelayKey::new([3; 32]).public(), ..running.pinned(&[]) };
    let unheard =
        Relayed::connect(&wrong, "127.0.0.1:0", GAME, 1, 2, create(2, 2, false), Duration::from_millis(600));
    assert_eq!(unheard.err().unwrap().code(), "E0549");

    let stranger = UdpSocket::bind("127.0.0.1:0").unwrap();
    stranger.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
    let mut buffer = [0_u8; 2048];
    let padded = wire::write_ask(0, &[9; 32], &[1; 40]);
    // Not padded, malformed, or of another version but short: no answer at all.
    stranger.send_to(&padded[..200], relay).unwrap();
    stranger.send_to(&[0_u8; MOST], relay).unwrap();
    let mut other = padded.clone();
    other[4] = 1;
    stranger.send_to(&other[..100], relay).unwrap();
    assert!(stranger.recv_from(&mut buffer).is_err(), "nothing is answered");
    // Padded, with a wrong cookie: a challenge, far shorter than what was sent.
    stranger.send_to(&wire::write_ask(12345, &[9; 32], &[1; 40]), relay).unwrap();
    let (n, _) = stranger.recv_from(&mut buffer).unwrap();
    let cookie = wire::read_challenge(&buffer[..n]);
    assert!(n < MOST / 10 && cookie.is_some(), "{n} bytes");
    // The right cookie, but a question not sealed to the relay's key: no answer.
    stranger.send_to(&wire::write_ask(cookie.unwrap(), &[9; 32], &[1; 40]), relay).unwrap();
    assert!(stranger.recv_from(&mut buffer).is_err(), "nothing is answered");
    // Another version, padded: told so in its own version's bytes (E0570), shorter still.
    stranger.send_to(&other, relay).unwrap();
    let (n, _) = stranger.recv_from(&mut buffer).unwrap();
    assert!(n < MOST && net_wire::other_version(&buffer[..n]) == Some(1));
    let relay = running.stop();
    assert!(relay.counts.bytes_out < relay.counts.bytes_in);
}

#[test]
fn a_relay_with_tokens_lets_in_only_a_token_of_its_key_for_the_game_and_room_and_not_expired() {
    let running = Running::start(settings(&[("RATE_ADDRESS", "100,100,100".into())]));
    let connect = |token: &[u8], ask: Ask| {
        Relayed::connect(&running.pinned(token), "127.0.0.1:0", GAME, 1, 2, ask, WAIT)
    };
    let create = create(2, 2, false);
    let refusal = |token: &[u8], ask: Ask| connect(token, ask).err().unwrap();
    assert_eq!(refusal(&[], create.clone()).code(), "E0585");
    assert_eq!(refusal(&token(&running.settings, None, -5), create.clone()).code(), "E0585");
    let other_key = Settings { key: super::secure::RelayKey::new([5; 32]), ..running.settings.clone() };
    assert_eq!(refusal(&token(&other_key, None, 30), create.clone()).code(), "E0585");
    assert_eq!(refusal(&token(&running.settings, Some(*b"ABCDEF"), 30), create.clone()).code(), "E0585");
    let host = connect(&token(&running.settings, None, 30), create.clone()).unwrap();
    let elsewhere = token(&running.settings, Some(*b"ABCDEF"), 30);
    assert!(refusal(&elsewhere, Ask::Join { code: host.room.code }).to_string().contains("another room"));
    // A holder of the room's own token is told what is wrong.
    let join = token(&running.settings, Some(host.room.code), 30);
    let other_files = Relayed::connect(
        &running.pinned(&join),
        "127.0.0.1:0",
        GAME,
        2,
        2,
        Ask::Join { code: host.room.code },
        WAIT,
    );
    assert_eq!(other_files.err().unwrap().code(), "E0541");
    // One that names no room joins one by its code, as it makes one.
    connect(&token(&running.settings, None, 30), Ask::Join { code: host.room.code }).unwrap();
    assert_eq!(refusal(&join, Ask::Join { code: host.room.code }).code(), "E0546");

    // An open relay seats who brings none, and holds a token that is brought to all of it.
    let running = Running::start(settings(&[
        ("RATE_ADDRESS", "100,100,100".into()),
        ("TOKENS", "open".into()),
        ("GAMES", "*".into()),
    ]));
    let connect = |token: &[u8], ask: Ask| {
        Relayed::connect(&running.pinned(token), "127.0.0.1:0", GAME, 1, 2, ask, WAIT)
    };
    let refusal = |token: &[u8]| connect(token, create.clone()).err().unwrap().to_string();
    connect(&[], create.clone()).unwrap();
    connect(&token(&running.settings, None, 30), create.clone()).unwrap();
    assert!(refusal(&token(&running.settings, None, -5)).contains("has expired"));
    assert!(refusal(&token(&other_key, None, 30)).contains("not one signed with this relay's token key"));
    let old = refusal(&[&[1_u8][..], &[0; 60]].concat());
    assert!(old.starts_with("E0585") && old.contains("version 1") && old.contains("--token-key"), "{old}");
}

#[test]
fn an_address_is_held_to_its_rate() {
    let running =
        Running::start(settings(&[("RATE_ADDRESS", "100,1,100".into()), ("TOKENS", "open".into())]));
    let create =
        || Relayed::connect(&running.pinned(&[]), "127.0.0.1:0", GAME, 1, 2, create(2, 2, false), WAIT);
    let _first = create().unwrap();
    let second = create().err().unwrap();
    assert_eq!(second.code(), "E0584");
    assert!(second.to_string().contains("in a minute"), "{second}");
}

fn setting(name: &str, default: usize) -> usize {
    std::env::var(name).ok().and_then(|value| value.parse().ok()).unwrap_or(default)
}

/// The process's CPU seconds (all, and the user's) and memory in KB, as `ps` says.
fn usage() -> (f64, f64, u64) {
    // On Linux, from the kernel's own count (its `ps` has no user time): clock ticks of
    // 1/100 s, and pages of 4 KB.
    if let Ok(stat) = std::fs::read_to_string("/proc/self/stat") {
        let fields: Vec<&str> = stat.rsplit(')').next().unwrap_or("").split_whitespace().collect();
        let tick =
            |k: usize| fields.get(k).and_then(|field| field.parse::<f64>().ok()).unwrap_or(0.0) / 100.0;
        let rss = fields.get(21).and_then(|field| field.parse::<u64>().ok()).unwrap_or(0) * 4;
        return (tick(11) + tick(12), tick(11), rss);
    }
    let pid = std::process::id().to_string();
    let said =
        std::process::Command::new("ps").args(["-o", "cputime=,utime=,rss=", "-p", &pid]).output().unwrap();
    let text = String::from_utf8_lossy(&said.stdout).to_string();
    let parts: Vec<&str> = text.split_whitespace().collect();
    let seconds = |time: &str| {
        time.split(':').fold(0.0, |total, part| total * 60.0 + part.parse::<f64>().unwrap_or(0.0))
    };
    (seconds(parts[0]), seconds(parts[1]), parts[2].parse().unwrap_or(0))
}

/// One relay, by `FROST_RELAY_*` as `frost relay` reads them, until its standard input
/// closes (at most `NETSCALE_SERVE_S` seconds); then one `NETSCALE` line of what it counted, its CPU and its memory.
#[test]
#[ignore = "a measurement: scripts/netscale relay"]
fn serve() {
    let settings = Settings::read(&|name| std::env::var(name).ok(), None).unwrap();
    let mut relay = Relay::bind(settings).unwrap();
    println!("RELAY {}", relay.address().unwrap());
    std::io::Write::flush(&mut std::io::stdout()).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = Arc::clone(&stop);
    let seconds = setting("NETSCALE_SERVE_S", 600) as u64;
    let ending = Arc::clone(&stop);
    // Until its standard input closes (the script that started it is done), or the time.
    std::thread::spawn(move || {
        let _ = std::io::Read::read_to_end(&mut std::io::stdin(), &mut Vec::new());
        ending.store(true, Ordering::Relaxed);
    });
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(seconds));
        stopping.store(true, Ordering::Relaxed);
    });
    let began = Instant::now();
    relay.run(&stop);
    let wall = began.elapsed().as_secs_f64();
    let (cpu, user, rss) = usage();
    let c = relay.counts;
    println!(
        "NETSCALE {{\"kind\":\"relay\",\"datagrams_in\":{},\"datagrams_out\":{},\"bytes_in\":{},\"bytes_out\":{},\"inputs_in\":{},\"inputs_out\":{},\"dropped_rate\":{},\"dropped_unread\":{},\"send_failed\":{},\"handshakes\":{},\"refused\":{},\"rooms_made\":{},\"clients_most\":{},\"wall_s\":{wall:.2},\"cpu_s\":{cpu:.2},\"cpu_user_s\":{user:.2},\"rss_kb\":{rss}}}",
        c.datagrams_in, c.datagrams_out, c.bytes_in, c.bytes_out, c.inputs_in, c.inputs_out, c.dropped_rate,
        c.dropped_unread, c.send_failed, c.handshakes, c.refused, c.rooms_made, c.clients_most
    );
}

/// A scripted client of `drive`.
struct Scripted {
    relayed: Relayed,
    /// Its room among the thread's, and its seat.
    room: usize,
    /// The newest step it gave.
    given: u64,
    /// For each player, itself too, the newest step it holds every ruled input up to.
    has: [u64; SEATS],
}

/// `NETSCALE_CLIENTS` scripted clients in rooms of `NETSCALE_PLAYERS`, on
/// `NETSCALE_THREADS` threads (a room's clients on one), against the relay at
/// `NETSCALE_RELAY`: each sends its inputs 60 times a second for `NETSCALE_SECONDS`, as a
/// client sends, and counts every other player's input once as it comes, and how long it
/// took from its first sending. Sockets from `NETSCALE_PORT` up when it is set.
#[test]
#[ignore = "a measurement: scripts/netscale relay"]
fn drive() {
    let relay: SocketAddr = std::env::var("NETSCALE_RELAY").unwrap().parse().unwrap();
    // The relay's own settings: its public key to pin, and its key to mint tokens with.
    let settings = Settings::read(&|name| std::env::var(name).ok(), None).unwrap();
    let clients = setting("NETSCALE_CLIENTS", 1000);
    let players = setting("NETSCALE_PLAYERS", 2);
    let threads = setting("NETSCALE_THREADS", 8);
    let seconds = setting("NETSCALE_SECONDS", 10) as u64;
    let port = setting("NETSCALE_PORT", 0);
    let rooms = clients / players;
    let next_port = Arc::new(std::sync::atomic::AtomicUsize::new(port));
    let (cpu_before, _, _) = usage();
    let setup = Instant::now();
    let refused = Arc::new(std::sync::Mutex::new(None::<String>));
    let ready = Arc::new(std::sync::Barrier::new(threads + 1));
    let start = Arc::new(std::sync::OnceLock::<Instant>::new());
    let handles: Vec<_> = (0..threads)
        .map(|t| {
            let (next_port, refused, ready, start) =
                (Arc::clone(&next_port), Arc::clone(&refused), Arc::clone(&ready), Arc::clone(&start));
            let settings = settings.clone();
            std::thread::spawn(move || {
                let mine: Vec<usize> = (0..rooms).filter(|room| room % threads == t).collect();
                let mut scripted: Vec<Scripted> = Vec::new();
                let on = || loop {
                    if port == 0 {
                        return "127.0.0.1:0".to_owned();
                    }
                    let at = next_port.fetch_add(1, Ordering::Relaxed);
                    if at > 65535 {
                        return "127.0.0.1:0".to_owned();
                    }
                    if UdpSocket::bind(("127.0.0.1", at as u16)).is_ok() {
                        return format!("127.0.0.1:{at}");
                    }
                };
                'rooms: for (k, _) in mine.iter().enumerate() {
                    let ask = Ask::Create {
                        players: players as u8,
                        begin_with: players as u8,
                        late_ms: 100,
                        listed: false,
                    };
                    let made = if settings.tokens { token(&settings, None, 600) } else { Vec::new() };
                    let pinned = Pinned { relay, public: settings.key.public(), token: &made };
                    let host = match Relayed::connect(&pinned, &on(), GAME, 1, 2, ask, WAIT) {
                        Ok(host) => host,
                        Err(error) => {
                            refused.lock().unwrap().get_or_insert(error.to_string());
                            break 'rooms;
                        }
                    };
                    let code = host.room.code;
                    scripted.push(Scripted { relayed: host, room: k, given: 0, has: [0; SEATS] });
                    let join = if settings.tokens { token(&settings, Some(code), 600) } else { Vec::new() };
                    let pinned = Pinned { token: &join, ..pinned };
                    for _ in 1..players {
                        match Relayed::connect(&pinned, &on(), GAME, 1, 2, Ask::Join { code }, WAIT) {
                            Ok(guest) => {
                                scripted.push(Scripted { relayed: guest, room: k, given: 0, has: [0; SEATS] })
                            }
                            Err(error) => {
                                refused.lock().unwrap().get_or_insert(error.to_string());
                                break 'rooms;
                            }
                        }
                    }
                }
                ready.wait();
                let start = *start.wait();
                let steps = seconds * 60;
                // When each room's seat first sent each step, in µs from the start.
                let mut sent_at = vec![[[0_u32; CAP as usize]; SEATS]; mine.len()];
                let mut spread = vec![0_u32; 20_001];
                let (mut delivered, mut datagrams_out, mut datagrams_in) = (0_u64, 0_u64, 0_u64);
                let (mut values, mut runs, mut out, mut inputs) =
                    (Vec::new(), Vec::new(), Vec::new(), Vec::new());
                let mut acks: Vec<(u8, u64)> = Vec::new();
                let end = Duration::from_secs(seconds) + Duration::from_secs(2);
                // Each client's frame begins at a moment of its own in the step, as on many
                // machines: the clients' datagrams are spread over the step, not sent at once.
                let count = scripted.len().max(1) as f64;
                let mut frames = vec![0_u64; scripted.len()];
                loop {
                    let now = start.elapsed();
                    if now >= end {
                        break;
                    }
                    for (k, client) in scripted.iter_mut().enumerate() {
                        let phase = k as f64 / count / 60.0;
                        let frame = ((now.as_secs_f64() - phase).max(0.0) * 60.0) as u64 + 1;
                        if frame <= frames[k] {
                            continue;
                        }
                        frames[k] = frame;
                        // A frame: read what came, then send.
                        let us = start.elapsed().as_micros() as u32;
                        while let Some(bytes) = client.relayed.receive() {
                            datagrams_in += 1;
                            if wire::read_runs(&bytes, 2, &mut values, &mut runs).is_none() {
                                continue;
                            }
                            for run in &runs {
                                let p = usize::from(run.player);
                                for step in run.first..run.first + run.steps as u64 {
                                    if step == client.has[p] + 1 {
                                        client.has[p] = step;
                                        if run.player == client.relayed.seat {
                                            continue;
                                        }
                                        delivered += 1;
                                        let at = sent_at[client.room][p][(step % CAP) as usize];
                                        spread[(us.saturating_sub(at) / 10).min(20_000) as usize] += 1;
                                    }
                                }
                            }
                        }
                        let seat = client.relayed.seat;
                        if frame <= steps {
                            sent_at[client.room][usize::from(seat)][(frame % CAP) as usize] = us;
                            client.given = frame;
                        }
                        let first = (client.has[usize::from(seat)] + 1).max(client.given.saturating_sub(63));
                        inputs.clear();
                        inputs.extend((first..=client.given).flat_map(|s| [(s % 3) as f32 - 1.0, 0.5]));
                        acks.clear();
                        acks.extend((0..players as u8).map(|p| (p, client.has[usize::from(p)])));
                        let input = Input {
                            player: seat,
                            first,
                            actions: 2,
                            values: &inputs,
                            acks: &acks,
                            played: client.given,
                        };
                        net_wire::write_input(&mut out, client.relayed.session, seat, &input);
                        client.relayed.send(&out);
                        datagrams_out += 1;
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                (scripted.len(), delivered, datagrams_out, datagrams_in, spread)
            })
        })
        .collect();
    ready.wait();
    let setup_s = setup.elapsed().as_secs_f64();
    start.set(Instant::now()).unwrap();
    let mut spread = vec![0_u64; 20_001];
    let (mut seated, mut delivered, mut sent, mut came) = (0, 0, 0, 0);
    for handle in handles {
        let (n, d, o, i, s) = handle.join().unwrap();
        seated += n;
        delivered += d;
        sent += o;
        came += i;
        for (total, k) in spread.iter_mut().zip(s) {
            *total += u64::from(k);
        }
    }
    let (cpu_after, user_after, rss) = usage();
    let all: u64 = spread.iter().sum();
    let quantile = |share: f64| {
        let mut seen = 0;
        for (k, n) in spread.iter().enumerate() {
            seen += n;
            if seen as f64 >= share * all as f64 {
                return k as f64 / 100.0;
            }
        }
        200.0
    };
    let expected = seated as u64 / players as u64 * players as u64 * (players as u64 - 1) * seconds * 60;
    let refused =
        refused.lock().unwrap().clone().map(|text| format!("{text:?}")).unwrap_or_else(|| "null".to_owned());
    println!(
        "NETSCALE {{\"kind\":\"drive\",\"clients\":{seated},\"asked\":{clients},\"players\":{players},\"threads\":{threads},\"seconds\":{seconds},\"setup_s\":{setup_s:.1},\"inputs_expected\":{expected},\"inputs_delivered\":{delivered},\"inputs_lost\":{},\"datagrams_sent\":{sent},\"datagrams_received\":{came},\"transit_p50_ms\":{:.2},\"transit_p99_ms\":{:.2},\"cpu_s\":{:.2},\"cpu_user_s\":{user_after:.2},\"rss_kb\":{rss},\"refused\":{refused}}}",
        expected.saturating_sub(delivered),
        quantile(0.5),
        quantile(0.99),
        cpu_after - cpu_before
    );
}
