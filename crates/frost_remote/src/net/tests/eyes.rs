//! A player's own eyes in a game with peers (`For`; `session/eyes.rs`): two sessions of
//! `fixtures/eyes` on 127.0.0.1 hold one world and each shows its own player's picture.

use std::path::Path;
use std::time::{Duration, Instant};

use frost_core::{Haptic, NetRequest, PlayerId, SoundRequest};

use crate::net::link::OPENING;
use crate::net::rollback::same;
use crate::net::NetHands;
use crate::play::Play;
use crate::session::Session;

/// The step the pictures are of.
const STEPS: u64 = 80;

fn yard() -> Session {
    Session::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/eyes/game.toml")).unwrap()
}

/// What a session shows now; None on a machine with no graphics adapter.
fn picture(session: &mut Session) -> Option<Vec<u8>> {
    match session.pixels() {
        Ok((_, _, rgba)) => Some(rgba),
        Err(error) if error.code() == "E0201" => None,
        Err(error) => panic!("{error}"),
    }
}

#[test]
fn both_programs_of_a_game_hold_one_checksum_while_each_shows_its_own_player() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let port = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut both = [yard(), yard()];
    for (session, request) in
        both.iter_mut().zip([NetRequest::Host { address: None }, NetRequest::Join { address: None }])
    {
        session.game.net_address = Some(format!("127.0.0.1:{port}"));
        session.game.net_asked.push(request);
        session.net_answer(NetHands::Recorded).unwrap();
        assert_eq!(session.shown_player(), PlayerId(0), "until the game begins it is a game alone");
    }
    let begun = Instant::now();
    while !both.iter().all(|session| session.net_live() && session.net_done(STEPS)) {
        for session in &mut both {
            if session.net_live() {
                session.net_step(NetHands::Recorded, STEPS).unwrap();
                session.net_pump(NetHands::Recorded).unwrap();
            } else {
                session.net_answer(NetHands::Recorded).unwrap();
            }
        }
        assert!(begun.elapsed() < Duration::from_secs(60), "never came to step {STEPS}");
    }
    assert_eq!(both.each_ref().map(Session::shown_player), [PlayerId(0), PlayerId(1)]);

    let mut alone = yard();
    let truth: Vec<u64> = (0..STEPS).map(|_| (alone.step_recorded().unwrap(), alone.checksum()).1).collect();
    for session in &both {
        assert_eq!(session.net_report().unwrap().sums[..STEPS as usize], truth);
        assert_eq!((session.steps(), session.checksum()), (STEPS, alone.checksum()));
    }
    // The picture of each is the one a game alone shows of its player, and they differ.
    let seen: Vec<_> = both.iter_mut().map(picture).collect();
    let (one, mut other) = (picture(&mut alone), yard());
    other.show_player(PlayerId(1)).unwrap();
    (0..STEPS).for_each(|_| other.step_recorded().unwrap());
    assert_eq!(other.checksum(), alone.checksum(), "whose eyes are shown is nothing of the world");
    assert!(seen == [one, picture(&mut other)], "each shows what its player sees");
    assert!(seen[0].is_none() || seen[0] != seen[1]);

    // The mouse at each machine is held when the game asks for the player it plays.
    let play = Play::new(&alone).unwrap();
    for session in both.iter_mut().chain([&mut alone]) {
        session.game.world.capture(PlayerId(1), true);
    }
    assert_eq!(both.each_ref().map(|session| play.capture_wanted(session)), [false, true]);
    assert!(!play.capture_wanted(&alone), "alone it is the pointer's player who is asked for");

    // Out of the game with the others, a program shows player 0 again.
    both[1].net_leave();
    assert_eq!((both[1].shown_player(), play.capture_wanted(&both[1])), (PlayerId(0), false));
}

#[test]
fn a_player_a_game_has_not_is_refused_and_the_one_shown_stays_through_a_load() {
    let mut game = yard();
    let refused = game.show_player(PlayerId(2)).unwrap_err();
    assert_eq!(refused.to_string(), "E0415: this game has no player named \"2\". It has: 0, 1.");
    assert_eq!(game.shown_player(), PlayerId(0));
    game.show_player(PlayerId(1)).unwrap();
    let first = picture(&mut game);
    game.reset().unwrap();
    assert_eq!(game.shown_player(), PlayerId(1));
    assert!(picture(&mut game) == first, "a game loaded again shows the same player");
}

/// Over a network one person sits at each machine: what player 0's bindings read is theirs,
/// until the game binds something to the player they play.
#[test]
fn a_player_with_no_bindings_of_their_own_plays_with_player_0_s() {
    let game = |more: &str| {
        let project = format!("scene = \"s.toml\"\n[input]\nplayers = 3\nactions = [\"fire\", \"aim_x\", \"aim_y\"]\npointer = {{ x = \"aim_x\", y = \"aim_y\" }}\n[input.keys]\nfire = [\"Space\"{more}]\n");
        let files = [("g.toml".to_owned(), project), ("s.toml".to_owned(), String::new())];
        let mut session = Session::from_files(Path::new("g.toml"), files).unwrap();
        for (action, value) in [("fire", 1.0), ("aim_x", 0.5)] {
            let action = session.action(action).unwrap();
            session.set_input(PlayerId(0), action, value);
        }
        session
    };
    let mut plain = game("");
    assert_eq!([0, 1, 2].map(|me| plain.held_by(PlayerId(me))), [[1.0, 0.5, 0.0, 0.0]; 3]);
    // What a client holds for the player goes before what the devices do.
    let aim = plain.action("aim_x").unwrap();
    plain.set_input(PlayerId(2), aim, -1.0);
    assert_eq!(plain.held_by(PlayerId(2)), [1.0, -1.0, 0.0, 0.0]);
    let bound = game(", { player = 1, key = \"F\" }");
    assert_eq!([1, 2].map(|me| bound.held_by(PlayerId(me))), [[0.0; 4], [1.0, 0.5, 0.0, 0.0]]);
}

/// A machine that holds its person's pointer says so with their keys: every machine reads
/// `input.captured` of that player the same at the same step, and that Escape let it go.
#[test]
fn a_pointer_held_at_one_machine_is_read_as_held_at_all() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let port = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    // Each change of who is held is one more digit: player 0 is 1 and player 1 is 2.
    let script = "state.last = 0\nfunction step()\n  local now = (input.captured(0) and 1 or 0) + (input.captured(1) and 2 or 0)\n  if state.last ~= now then\n    state.last = now\n    set(find(\"book\"), \"Seen\", \"held\", get(find(\"book\"), \"Seen\", \"held\") * 10 + now)\n  end\nend";
    let project = "scene = \"s.toml\"\nscripts = [\"c.luau\"]\n[components]\nSeen = { held = 0.0 }\n[input]\nplayers = 2\nactions = [\"fire\"]\n[input.keys]\nfire = \"Space\"\n[net]\nstart = \"s.toml\"\n";
    let game = |request| {
        let files = [("g.toml", project), ("s.toml", "[book]\nSeen = {}\n"), ("c.luau", script)];
        let files = files.map(|(name, text)| (name.to_owned(), text.to_owned()));
        let mut session = Session::from_files(Path::new("g.toml"), files).unwrap();
        session.game.net_address = Some(format!("127.0.0.1:{port}"));
        session.game.net_asked.push(request);
        session.net_answer(NetHands::Held).unwrap();
        session
    };
    let mut both = [NetRequest::Host { address: None }, NetRequest::Join { address: None }].map(game);
    let begun = Instant::now();
    // The guest's mouse is held, then let go, and then the host's is held.
    for (upto, held) in [(20, [false, false]), (40, [false, true]), (60, [false, false]), (80, [true, false])]
    {
        while !both.iter().all(|session| session.net_live() && session.net_done(upto)) {
            for (session, held) in both.iter_mut().zip(held) {
                if session.net_live() {
                    // As `Play` says it: of the player the pointer is bound to, here none.
                    session.set_input_captured(PlayerId(0), held);
                    session.net_step(NetHands::Held, upto).unwrap();
                    session.net_pump(NetHands::Held).unwrap();
                } else {
                    session.net_answer(NetHands::Held).unwrap();
                }
            }
            assert!(begun.elapsed() < Duration::from_secs(60), "never came to step {upto}");
        }
    }
    let [one, other] = both.each_ref().map(|session| session.net_report().unwrap().sums[..80].to_vec());
    assert_eq!(one, other);
    for session in &both {
        let world = &session.game.world;
        let (book, seen) = (world.named("book").unwrap(), world.component("Seen").unwrap());
        assert_eq!(world.get(book, seen, "held").unwrap(), frost_core::Value::F32(201.0));
    }
}

/// The same through the window's own clock, as a page or a desktop plays: the guest holds a
/// key its game binds to player 0 alone, down since before the game began, lets it go and
/// presses it again; and the paddle of the guest's player goes on each time.
#[test]
fn a_guest_s_own_keys_steer_the_player_they_play() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let port = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let court = || {
        let link = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/duel/link.toml");
        let mut session = Session::load(&link).unwrap();
        session.game.net_address = Some(format!("127.0.0.1:{port}"));
        session.game.net_relay = None;
        session.game.net_begin_with = Some(2);
        session
    };
    let mut both = [court(), court()].map(|session| (crate::Play::new(&session).unwrap(), session));
    for ((_, session), request) in
        both.iter_mut().zip([NetRequest::Host { address: None }, NetRequest::Join { address: None }])
    {
        session.game.net_asked.push(request);
    }
    let (begun, mut keys) = (Instant::now(), frost_platform::Keys::none());
    keys.set(frost_platform::Key::named("S").unwrap(), true);
    let at = |session: &Session| {
        let world = &session.game.world;
        let (paddle, transform) = (world.named("paddle_1")?, world.component("Transform")?);
        world.get(paddle, transform, "y").ok()
    };
    while !both.iter().all(|(_, session)| session.net_report().is_some_and(|net| net.confirmed > 60)) {
        for (n, (play, session)) in both.iter_mut().enumerate() {
            // Down for eight steps in sixteen: three times 40 units of the way.
            let down = n == 1 && session.steps() / 8 % 2 == 0;
            let keys = if down { keys } else { frost_platform::Keys::none() };
            let devices = frost_platform::Devices { keys, ..Default::default() };
            play.input(session, devices, (640, 360));
            assert_eq!(play.simulate(session, Instant::now()), None);
        }
        std::thread::sleep(Duration::from_millis(2));
        assert!(begun.elapsed() < Duration::from_secs(60), "never came to step 60");
    }
    for (_, session) in &both {
        let y = at(session);
        let went = matches!(y, Some(frost_core::Value::F32(y)) if y < 80.0);
        assert!(went, "the guest's paddle goes on with each press: {y:?}");
    }
}

/// A step predicted a hit by one player and the inputs that came made it the other's: that
/// one has heard nothing yet, so the click of the step played again is not left out.
#[test]
fn a_sound_for_one_player_is_not_the_sound_heard_for_another() {
    let click = |player, volume| SoundRequest::Play {
        name: "hit.wav".into(),
        volume,
        pitch: 1.0,
        pan: 0.0,
        player: Some(PlayerId(player)),
    };
    assert!(same(&click(1, 1.0), &click(1, 0.5)));
    assert!(!same(&click(0, 1.0), &click(1, 1.0)));
    let buzz = |player| SoundRequest::Haptic(Haptic::Medium, player);
    assert!(same(&buzz(None), &buzz(None)) && !same(&buzz(None), &buzz(Some(PlayerId(0)))));
}
