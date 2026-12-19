//! The relay under attack: what an independent review proved possible, each held to what
//! the relay must do instead. Every test here failed before its fix.

use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use x25519_dalek::{PublicKey, StaticSecret};

use super::client::Relayed;
use super::secure::{exchange, seal_question, FRESH, HEADER};
use super::tests::{input, next, settings, Running, GAME, WAIT};
use super::wire::{self, Ask};
use super::{handshake, Relay, CAP, MOST_ACTIONS};
use crate::net::wire::{self as net_wire, Input, Message};

fn open() -> super::Settings {
    settings(&[("TOKENS", "open".into()), ("RATE_ADDRESS", "1000,1000,1000".into())])
}

fn host(running: &Running, players: u8) -> Relayed {
    let ask = Ask::Create { players, listed: false };
    Relayed::connect(&running.pinned(&[]), "127.0.0.1:0", GAME, 1, 2, ask, WAIT).unwrap()
}

fn send_input(relayed: &mut Relayed, first: u64, actions: u16, values: &[f32], acks: &[(u8, u64)]) {
    let mut out = Vec::new();
    let input = Input { player: relayed.seat, first, actions, values, acks, played: first };
    net_wire::write_input(&mut out, relayed.session, relayed.seat, &input);
    relayed.send(relayed.address().unwrap(), &out);
}

/// H1: a seat's width is the room's, said when it was made and capped, so no datagram
/// makes the relay take memory (an `actions` of 65,535 alternating with 65,534 took 33 MB
/// each).
#[test]
fn a_seat_s_width_is_fixed_when_it_is_seated_and_capped() {
    let running = Running::start(open());
    let mut host = host(&running, 2);
    for actions in [65_535, 65_534, MOST_ACTIONS as u16 + 1] {
        send_input(&mut host, 1, actions, &[], &[]);
    }
    input(&mut host, 1, 1, &[]);
    next(&mut host);
    for actions in [3, 65_535] {
        send_input(&mut host, 2, actions, &[0.0; 3], &[]);
    }
    std::thread::sleep(Duration::from_millis(50));
    let relay = running.stop();
    let held = &relay.rooms[0].held[0];
    assert_eq!((held.actions, held.to), (2, 1));
    assert_eq!(held.values.capacity(), CAP as usize * 2);
    assert_eq!(relay.counts.inputs_in, 1);
}

/// H2: nothing is counted for an address before its cookie comes back: forged first
/// datagrams neither shut a real address out nor grow the rate table. IPv6 counts by /64.
#[test]
fn an_address_is_counted_only_once_its_cookie_comes_back() {
    let running = Running::start(settings(&[("TOKENS", "open".into())]));
    let junk = wire::write_ask(0, &[9; 32], &[1; 40]);
    let attacker = UdpSocket::bind("127.0.0.1:0").unwrap();
    for _ in 0..20 {
        attacker.send_to(&junk, running.address).unwrap();
    }
    std::thread::sleep(Duration::from_millis(50));
    host(&running, 2);
    drop(running);

    let mut relay = Relay::bind(open()).unwrap();
    let now = Instant::now();
    for k in 0..20_000_u32 {
        let ip = std::net::Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, (k >> 16) as u16, k as u16);
        relay.handle(&junk, SocketAddr::new(ip.into(), 4000), now);
    }
    assert_eq!(relay.rates.len(), 0, "no address is kept before its cookie");
    let a: std::net::IpAddr = "2001:db8:1:2:3:4:5:6".parse().unwrap();
    let b: std::net::IpAddr = "2001:db8:1:2:ffff:4:5:7".parse().unwrap();
    assert_eq!(handshake::rate_key(a), handshake::rate_key(b));
    // Full: a new address with its cookie is not kept, and not answered.
    for k in 0..handshake::MOST_RATES as u32 {
        relay.rates.insert(
            std::net::Ipv4Addr::from(k).into(),
            super::Rate { firsts: 0, firsts_since: now, rooms: 0, rooms_since: now, clients: 1 },
        );
    }
    let from: SocketAddr = "[2001:db8:9::1]:4000".parse().unwrap();
    let window = relay.started.elapsed().as_secs() / 10;
    let cookie = relay.cookie(from, window, &[9; 32]);
    let dropped = relay.counts.dropped_rate;
    relay.handle(&wire::write_ask(cookie, &[9; 32], &[1; 40]), from, now);
    assert_eq!((relay.rates.len(), relay.counts.dropped_rate), (handshake::MOST_RATES, dropped + 1));
}

/// M1: a question replayed from its own address, within the cookie's window, is answered
/// under new keys (the relay's random bytes differ), so no key and number is used twice,
/// and an old connection's `Bye` does not open in the new one.
#[test]
fn a_replayed_question_makes_a_connection_of_new_keys() {
    let running = Running::start(open());
    let relay_public = running.settings.key.public();
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
    let secret = StaticSecret::from([42_u8; 32]);
    let public = PublicKey::from(&secret).to_bytes();
    let made = exchange(&secret, &relay_public, &public, &relay_public).unwrap();
    let asked = wire::Asked {
        game: GAME.into(),
        files: 1,
        actions: 2,
        ask: Ask::Create { players: 2, listed: false },
        token: vec![],
    };
    let sealed = seal_question(&made.question, &wire::covered(&public), &wire::write_asked(&asked));
    let mut buffer = [0_u8; 2048];
    socket.send_to(&wire::write_ask(0, &public, &sealed), running.address).unwrap();
    let (n, _) = socket.recv_from(&mut buffer).unwrap();
    let first = wire::write_ask(wire::read_challenge(&buffer[..n]).unwrap(), &public, &sealed);
    socket.send_to(&first, running.address).unwrap();
    let (n, _) = socket.recv_from(&mut buffer).unwrap();
    let answer = buffer[..n].to_vec();
    let mut plain = Vec::new();
    let mut connection = made.open_answer(&answer, &mut plain).unwrap();
    let (session, seat) = wire::read_room(&plain).map(|(session, seat, ..)| (session, seat)).unwrap();
    let mut bye = Vec::new();
    connection.sending.seal(&net_wire::write(session, seat, &Message::Bye { from: 1 }), &mut bye);
    socket.send_to(&bye, running.address).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    // The same first datagram again, as an observer would send it; then the old Bye.
    socket.send_to(&first, running.address).unwrap();
    let (n, _) = socket.recv_from(&mut buffer).unwrap();
    let again = buffer[..n].to_vec();
    assert_ne!(answer[HEADER..HEADER + FRESH], again[HEADER..HEADER + FRESH], "new random bytes");
    assert!(made.open_answer(&again, &mut plain).is_some());
    socket.send_to(&bye, running.address).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    let relay = running.stop();
    assert_eq!((relay.counts.clients_made, relay.by_address.len()), (2, 1), "the old Bye removed no one");
}

/// M2: numbers from the wire never overflow: a step or an acknowledgement at the end of
/// `u64`, and a few thousand random inputs, are dropped or taken, and the relay goes on.
#[test]
fn inputs_of_any_numbers_never_stop_the_relay() {
    let running = Running::start(open());
    let mut host = host(&running, 2);
    let mut guest = Relayed::connect(
        &running.pinned(&[]),
        "127.0.0.1:0",
        GAME,
        1,
        2,
        Ask::Join { code: host.code },
        WAIT,
    )
    .unwrap();
    send_input(&mut host, u64::MAX, 1, &[1.0, 2.0], &[(1, u64::MAX)]);
    send_input(&mut guest, 1, 1, &[1.0], &[(0, u64::MAX), (200, 5)]);
    // A small generator of its own: the same inputs every run.
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut random = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..3_000 {
        let pick = random();
        let first = match pick % 4 {
            0 => u64::MAX - pick % 3,
            1 => pick,
            _ => pick % 200,
        };
        let actions = (random() % 40) as u16;
        let values = vec![0.5; (random() % 80) as usize];
        let acks = [((random() % 10) as u8, if pick % 3 == 0 { u64::MAX } else { random() % 300 })];
        send_input(&mut host, first, actions, &values, &acks);
        let mut bytes = vec![0_u8; (random() % 300) as usize];
        bytes.iter_mut().for_each(|byte| *byte = random() as u8);
        if let Some(magic) = bytes.get_mut(..4) {
            magic.copy_from_slice(b"VNET");
        }
        guest.send(guest.address().unwrap(), &bytes);
    }
    // It still plays: a step of the guest's goes through, once a new second of its rate
    // has begun.
    std::thread::sleep(Duration::from_millis(1_100));
    while host.receive(&mut [0; 2048]).is_some() {}
    input(&mut guest, 1, 1, &[]);
    std::thread::sleep(Duration::from_millis(100));
    let counts = running.stop().counts;
    assert!(counts.inputs_in >= 1, "{counts:?}");
}

/// L4: a datagram from a seated client's address that does not open is not counted
/// against its rate, does not keep it, and a question sent again that is not its own is
/// not answered.
#[test]
fn a_datagram_forged_from_a_client_s_address_costs_that_client_nothing() {
    let running = Running::start(open());
    let host = host(&running, 2);
    let address = host.address().unwrap();
    let mut relay = running.stop();
    let slot = relay.by_address[&address];
    let (datagrams, heard) = (relay.clients[slot as usize].datagrams, relay.clients[slot as usize].heard);
    let out = relay.counts.datagrams_out;
    let later = Instant::now() + Duration::from_secs(2);
    for _ in 0..1_000 {
        relay.handle(b"VNET\x02\x04\x01\x00\x00\x00\x00not sealed for it at all", address, later);
    }
    relay.handle(&wire::write_ask(0, &[7; 32], &[1; 40]), address, later);
    let client = &relay.clients[slot as usize];
    assert_eq!((client.datagrams, client.heard), (datagrams, heard));
    assert_eq!(relay.counts.datagrams_out, out, "nothing answered");
}

/// L3: the key tokens are signed with can be written alone, for a game's server, and a
/// token it signs is taken by the relay.
#[test]
fn the_token_key_is_written_alone_and_signs_tokens_the_relay_takes() {
    let folder = frost_platform::test_folder().join(format!("relay-token-key-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let key_file = super::tests::key_file();
    let config = folder.join("relay.env");
    std::fs::write(
        &config,
        format!("FROST_RELAY_KEY_FILE={key_file}\nFROST_RELAY_GAMES=com.example.duel@1.*\n"),
    )
    .unwrap();
    let out = folder.join("token.key");
    let _ = std::fs::remove_file(&out);
    let args: Vec<String> =
        ["--config", &config.to_string_lossy(), "--token-key", "--out", &out.to_string_lossy()]
            .map(String::from)
            .into();
    super::relay(&args).unwrap();
    assert!(!frost_platform::others_may_read(&out));
    let token_key = super::settings::read_key_file(&out.to_string_lossy(), "--token-key").unwrap().secret();
    let settings = settings(&[]);
    assert_eq!(token_key, settings.key.token_key());
    let minted =
        super::token::Token { expires: u64::MAX, room: None, game: GAME.into(), user: String::new() }
            .mint(&token_key);
    let read = super::token::Token::read(
        &super::token::Token::bytes_of(&minted).unwrap(),
        &[settings.key.token_key()],
    );
    assert!(read.is_some());
    assert!(super::relay(&args).is_err(), "a key is never written over");
}

/// A game of more actions than a relay carries is refused with words, by its client
/// before it asks and by the relay when another client asks anyway: never dropped.
#[test]
fn a_game_of_more_actions_than_a_relay_carries_is_refused_in_words() {
    let running = Running::start(open());
    let create = || Ask::Create { players: 2, listed: false };
    for actions in [0, MOST_ACTIONS as u16 + 1] {
        let error = Relayed::connect(&running.pinned(&[]), "127.0.0.1:0", GAME, 1, actions, create(), WAIT)
            .err()
            .unwrap();
        assert_eq!(error.code(), "E0588");
        assert!(error.to_string().contains(&format!("has {actions} input actions")), "{error}");
    }
    assert_eq!(running.stop().counts.handshakes, 0, "nothing was asked");

    // Another client asks anyway: the relay answers the same refusal.
    let running = Running::start(open());
    let relay_public = running.settings.key.public();
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
    let secret = StaticSecret::from([43_u8; 32]);
    let public = PublicKey::from(&secret).to_bytes();
    let made = exchange(&secret, &relay_public, &public, &relay_public).unwrap();
    let asked = wire::Asked { game: GAME.into(), files: 1, actions: 40, ask: create(), token: vec![] };
    let sealed = seal_question(&made.question, &wire::covered(&public), &wire::write_asked(&asked));
    let mut buffer = [0_u8; 2048];
    socket.send_to(&wire::write_ask(0, &public, &sealed), running.address).unwrap();
    let (n, _) = socket.recv_from(&mut buffer).unwrap();
    let cookie = wire::read_challenge(&buffer[..n]).unwrap();
    socket.send_to(&wire::write_ask(cookie, &public, &sealed), running.address).unwrap();
    let (n, _) = socket.recv_from(&mut buffer).unwrap();
    let mut plain = Vec::new();
    made.open_answer(&buffer[..n], &mut plain).unwrap();
    let Some(net_wire::Datagram { message: Message::Refuse { code, problem }, .. }) = net_wire::read(&plain)
    else {
        panic!("not a refusal")
    };
    assert_eq!(code, "E0588");
    assert!(problem.contains("has 40 input actions") && problem.contains("1 to 32"), "{problem}");
    assert_eq!(running.stop().rooms.len(), 0);
}
