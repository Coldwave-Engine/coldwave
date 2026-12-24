//! The relay under attack: what an independent review proved possible, each held to what
//! the relay must do instead. Every test here failed before its fix.

use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use x25519_dalek::{PublicKey, StaticSecret};

use super::client::Relayed;
use super::clock::CAP;
use super::secure::{exchange, seal_question, FRESH, HEADER};
use super::server::{At, Rate, Relay};
use super::tests::{create, input, next, settings, Running, GAME, WAIT};
use super::wire::{self, Ask};
use super::{handshake, MOST_ACTIONS};
use crate::net::wire::{self as net_wire, Input, Message};

fn open() -> super::settings::Settings {
    settings(&[("TOKENS", "open".into()), ("RATE_ADDRESS", "1000,1000,1000".into())])
}

/// A client in a room of its own for two, whose game begins with `begin_with` of them.
fn host(running: &Running, begin_with: u8) -> Relayed {
    let ask = create(2, begin_with, false);
    Relayed::connect(&running.pinned(&[]), "127.0.0.1:0", GAME, 1, 2, ask, WAIT).unwrap()
}

fn send_input(relayed: &mut Relayed, first: u64, actions: u16, values: &[f32], acks: &[(u8, u64)]) {
    let mut out = Vec::new();
    let input = Input { player: relayed.seat, first, actions, values, acks, played: first };
    net_wire::write_input(&mut out, relayed.session, relayed.seat, &input);
    relayed.send(&out);
}

/// H1: a seat's width is the room's, said when it was made and capped, so no datagram
/// makes the relay take memory (an `actions` of 65,535 alternating with 65,534 took 33 MB
/// each).
#[test]
fn a_seat_s_width_is_fixed_when_it_is_seated_and_capped() {
    let running = Running::start(open());
    let mut host = host(&running, 1);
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
    assert_eq!((relay.rooms[0].actions, held.to), (2, 1));
    assert_eq!(held.values.capacity(), CAP as usize * 2);
    assert_eq!(relay.counts.inputs_in, 1);
}

/// A checksum of a seat whose own input counts for nothing yet (it came back to a game under
/// way, or just says so) is compared with nobody's: it stopped the relay, and every room.
#[test]
fn a_checksum_with_nobody_to_compare_never_stops_the_relay() {
    let running = Running::start(open());
    let mut first = host(&running, 1);
    let code = first.room.code;
    input(&mut first, 1, 1, &[]);
    next(&mut first);
    let ask = Ask::Join { code };
    let mut late = Relayed::connect(&running.pinned(&[]), "127.0.0.1:0", GAME, 1, 2, ask, WAIT).unwrap();
    let say = |relayed: &mut Relayed, step: u64| {
        let sum = net_wire::write(relayed.session, relayed.seat, &Message::Sum { step, sum: 7 });
        relayed.send(&sum);
    };
    // Of a step before anyone's first, and of one while it is away, alone and with the other.
    say(&mut late, 0);
    say(&mut late, 60);
    say(&mut first, 0);
    first.send(&net_wire::write(first.session, first.seat, &Message::Bye { from: 2 }));
    say(&mut late, 120);
    std::thread::sleep(Duration::from_millis(50));
    host(&running, 1);
}

/// A mistake of the relay's own while it reads one player's datagram, made here by taking a
/// room's memory from it, ends that room, whose players are told, and no other.
#[test]
fn a_panic_ends_one_room_and_the_others_play_on() {
    let running = Running::start(open());
    let mut players: Vec<Relayed> = (0..2).map(|_| host(&running, 1)).collect();
    let ask = Ask::Join { code: players[0].room.code };
    players.push(Relayed::connect(&running.pinned(&[]), "127.0.0.1:0", GAME, 1, 2, ask, WAIT).unwrap());
    let mut relay = running.stop();
    let broken = relay.by_code[&players[0].room.code] as usize;
    relay.rooms[broken].held[0].values = Vec::new();
    let running = Running::of(relay);
    input(&mut players[0], 1, 1, &[]);
    for at in [0, 2] {
        let said = net_wire::read(&next(&mut players[at])).unwrap();
        let Message::Refuse { code, problem } = said.message else { panic!("{said:?}") };
        assert_eq!((code.as_str(), said.session), ("E0549", players[at].session));
        assert!(problem.contains("ask for a room again"), "{problem}");
    }
    input(&mut players[1], 1, 1, &[]);
    next(&mut players[1]);
    assert_eq!(running.stop().sizes(), (1, 1), "the other room and its player");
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
        relay.handle(&junk, At::Udp(SocketAddr::new(ip.into(), 4000)), now);
    }
    assert_eq!(relay.rates.len(), 0, "no address is kept before its cookie");
    let a: std::net::IpAddr = "2001:db8:1:2:3:4:5:6".parse().unwrap();
    let b: std::net::IpAddr = "2001:db8:1:2:ffff:4:5:7".parse().unwrap();
    assert_eq!(handshake::rate_key(a), handshake::rate_key(b));
    // Full: a new address with its cookie is not kept, and not answered.
    for k in 0..handshake::MOST_RATES as u32 {
        relay.rates.insert(
            std::net::Ipv4Addr::from(k).into(),
            Rate { firsts: 0, firsts_since: now, rooms: 0, rooms_since: now, clients: 1 },
        );
    }
    let from = At::Udp("[2001:db8:9::1]:4000".parse().unwrap());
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
        motions: 0,
        ask: create(2, 2, false),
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
        Ask::Join { code: host.room.code },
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
        guest.send(&bytes);
    }
    // It still plays: a step of the guest's goes through, once a new second of its rate
    // has begun.
    std::thread::sleep(Duration::from_millis(1_100));
    while host.receive().is_some() {}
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
    let address = At::Udp(host.line.address().unwrap());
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
    let minted = super::token::Token {
        expires: u64::MAX,
        room: None,
        game: GAME.into(),
        user: String::new(),
        owned: vec![],
    }
    .mint(&token_key);
    let read = super::token::Token::read(
        &super::token::Token::bytes_of(&minted).unwrap(),
        &[settings.key.token_key()],
    );
    assert!(read.is_ok());
    assert!(super::relay(&args).is_err(), "a key is never written over");
}

/// A game of more actions than a relay carries is refused with words: as it loads, when its
/// project names a relay (so by `frost check` and an export), else by its client before it
/// asks and by the relay when another client asks anyway: never dropped.
#[test]
fn a_game_of_more_actions_than_a_relay_carries_is_refused_in_words() {
    let running = Running::start(open());
    for actions in [0, MOST_ACTIONS as u16 + 1] {
        let error = Relayed::connect(
            &running.pinned(&[]),
            "127.0.0.1:0",
            GAME,
            1,
            actions,
            create(2, 2, false),
            WAIT,
        )
        .err()
        .unwrap();
        assert_eq!(error.code(), "E0588");
        assert!(
            error.to_string().contains(&format!("has {} input actions", actions.saturating_sub(1))),
            "{error}"
        );
    }
    assert_eq!(running.stop().counts.handshakes, 0, "nothing was asked");
    let load = |actions: usize, relay: &str| {
        let actions: Vec<String> = (0..actions).map(|n| format!("\"a{n}\"")).collect();
        let game = format!("id = \"com.example.many\"\nscene = \"scene.toml\"\n[net]\n{relay}\n[input]\nplayers = 2\nactions = [{}]\n", actions.join(", "));
        let files =
            [("game.toml".into(), game), ("scene.toml".into(), "[thing]\nTransform = {}\n".to_owned())];
        crate::session::Session::from_files(std::path::Path::new("game.toml"), files)
    };
    let key = super::secure::hex(&open().key.public());
    let relay = format!("relay = \"wss://relay.example.com\"\nrelay_key = \"{key}\"");
    let error = load(33, &relay).err().unwrap();
    assert!(error.to_string().starts_with("E0588: the game has 33 input actions"), "{error}");
    load(32, &relay).unwrap();
    load(33, "").unwrap();

    // Another client asks anyway: the relay answers the same refusal.
    let running = Running::start(open());
    let relay_public = running.settings.key.public();
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
    let secret = StaticSecret::from([43_u8; 32]);
    let public = PublicKey::from(&secret).to_bytes();
    let made = exchange(&secret, &relay_public, &public, &relay_public).unwrap();
    let asked = wire::Asked {
        game: GAME.into(),
        files: 1,
        actions: 40,
        motions: 0,
        ask: create(2, 2, false),
        token: vec![],
    };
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
    assert!(problem.contains("has 39 input actions") && problem.contains("at most 32"), "{problem}");
    assert_eq!(running.stop().rooms.len(), 0);
}

/// A client that says what it likes in its page's stead is held to one word a second after
/// a burst of four, each of at most 512 bytes and the next by its number, and a token that is
/// none is answered in words; the others are sent no more than that.
#[test]
fn a_page_s_words_are_held_to_their_size_their_number_and_their_rate() {
    let running = Running::start(open());
    let mut client = host(&running, 1);
    let (session, seat) = (client.session, client.seat);
    let began = Instant::now();
    let (mut out, mut taken, mut words, mut refused) = (Vec::new(), 0_u8, 0, 0);
    let (mut values, mut runs, mut acked) = (Vec::new(), Vec::new(), 0);
    for step in 1..=94 {
        input(&mut client, step, 1, &[(seat, acked)]);
        let number = u32::from(taken) + 1;
        let long = [&[wire::SAID][..], &[b'x'; 513]].concat();
        for (session, number, word) in [
            (session ^ 1, number, &b"\0a = 1"[..]),
            (session, number + 1, b"\0a = 1"),
            (session, 0, b"\0a = 1"),
            (session, number, &long),
            (session, number, b"\0"),
            (session, number, if step == 1 { b"\x01no token" } else { b"\0a = 1" }),
        ]
        .into_iter()
        .filter(|_| step <= 90)
        {
            wire::write_word(&mut out, session, seat, number, word);
            client.send(&out);
        }
        let turn = Instant::now();
        while turn.elapsed() < Duration::from_millis(25) {
            let Some(bytes) = client.receive() else {
                std::thread::sleep(Duration::from_millis(1));
                continue;
            };
            if let Some(said) = wire::read_runs(&bytes, 2, &mut values, &mut runs) {
                taken = said.words;
                for run in &runs {
                    let last = run.first + run.steps as u64 - 1;
                    words += usize::from(run.word.is_some() && last > acked);
                    acked = acked.max(last);
                }
            } else if let Some(net_wire::Datagram { message: Message::Refuse { code, .. }, .. }) =
                net_wire::read(&bytes)
            {
                assert_eq!(code, "E0585");
                refused += 1;
            }
        }
    }
    let most = 5 + began.elapsed().as_secs() as usize;
    println!("{taken} words taken in {:?}, {words} given a step, {refused} refused", began.elapsed());
    assert!((4..=most).contains(&usize::from(taken)), "{taken} of at most {most}");
    assert_eq!((words, refused), (usize::from(taken) - 1, 1), "each once, and the token never");
    assert!(running.stop().counts.dropped_unread >= 90 * 3, "a wrong session, too long, too short");
}
