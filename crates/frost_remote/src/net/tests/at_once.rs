//! `AtOnce`: a press given ahead is seen and heard as it is made, once, and the world never
//! knows (`fixtures/atonce`).

use std::path::Path;
use std::time::{Duration, Instant};

use frost_core::{NetRequest, PlayerId, SoundRequest, Value};

use crate::net::link::OPENING;
use crate::net::NetHands;
use crate::session::Session;

const STEPS: u64 = 400;
/// The fixture's `delay`, and its `steps`.
const DELAY: u64 = 5;
const LIT: u64 = 3;

fn yard() -> Session {
    Session::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/atonce/game.toml")).unwrap()
}

/// What a player's finger does in a step: presses that fire, some while the gun rests or is
/// loaded, and one held.
fn finger(step: u64, player: u8) -> f32 {
    let at = step + u64::from(player) * 7;
    f32::from(u8::from(at % 23 < 4 || at % 170 > 140))
}

fn shots(session: &Session, player: u8) -> i32 {
    let world = &session.game.world;
    let one = world.named(&format!("shooter_{player}")).unwrap();
    match world.get(one, world.component("Shooter").unwrap(), "shots") {
        Ok(Value::I32(shots)) => shots,
        other => panic!("{other:?}"),
    }
}

/// Whether a player's flash is in the picture a window would show now.
fn lit(session: &mut Session, player: u8) -> bool {
    let mut lent = session.lent_at_once();
    let seen = session.game.world.drawn_faded(&mut lent, |world| {
        let flash = world.named(&format!("flash_{player}")).unwrap();
        world.get(flash, world.component("Opacity").unwrap(), "alpha").unwrap()
    });
    session.drew_at_once(lent);
    seen == Value::F32(1.0)
}

/// Two sessions with inputs given five steps ahead, over a line that has steps played again.
/// Each player's own flash and sound are there in the turn of the press, for as long as the
/// component says and never again for that shot; the other's come in their step; every shot is
/// heard once at each machine; and the worlds are the same to the bit as the game's alone.
#[test]
fn an_own_press_is_seen_and_heard_at_once_and_once_and_the_world_never_knows() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut alone = yard();
    // The steps each player's shots were in, and the checksums.
    let (mut fired, mut sums) = ([Vec::new(), Vec::new()], Vec::new());
    for step in 1..=STEPS {
        let before = [0, 1].map(|player| shots(&alone, player));
        for player in 0..2 {
            alone.game.input.set_player(PlayerId(player), &[finger(step, player)]);
        }
        alone.step().unwrap();
        for player in 0..2 {
            if shots(&alone, player) > before[usize::from(player)] {
                fired[usize::from(player)].push(step);
            }
            assert!(alone.lent_at_once().is_empty(), "nothing is given ahead in a game alone");
        }
        sums.push(alone.checksum());
    }
    assert!(fired.iter().all(|steps| steps.len() > 8), "{fired:?}");

    let port = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let mut both = [NetRequest::Host { address: None }, NetRequest::Join { address: None }].map(|request| {
        let mut session = yard();
        session.game.net_address = Some(format!("127.0.0.1:{port}"));
        session.game.net_asked.push(request);
        session.net_answer(NetHands::Held).unwrap();
        session.net_condition(90, 10, 0.0, 5);
        session
    });
    // Each frame of each window: the steps played and given, whether the own flash is lit, and
    // the sounds heard so far.
    let (begun, mut frames, mut cost) = (Instant::now(), [Vec::new(), Vec::new()], Duration::ZERO);
    while !both.iter().all(|session| session.net_live() && session.net_done(STEPS)) {
        for (player, session) in both.iter_mut().enumerate() {
            if !session.net_live() {
                session.net_answer(NetHands::Held).unwrap();
                continue;
            }
            let me = player as u8;
            session.net_hold(&[finger(session.net_next_given(), me)]);
            session.net_pump(NetHands::Held).unwrap();
            session.net_hold(&[finger(session.net_next_given(), me)]);
            session.net_step(NetHands::Held, STEPS).unwrap();
            let (sum, given) = (session.checksum(), session.net_next_given() - 1);
            let looked = Instant::now();
            let own = lit(session, me);
            cost += looked.elapsed();
            assert_eq!(session.checksum(), sum, "the world is as it was");
            let mine = |(_, request): &&(u64, SoundRequest)| matches!(request, SoundRequest::Play { player, .. } if *player == Some(PlayerId(me)));
            let heard = session.sound_requests().iter().filter(mine).count();
            frames[player].push((session.steps(), given, own, heard));
        }
        std::thread::sleep(Duration::from_millis(4));
        assert!(begun.elapsed() < Duration::from_secs(60), "never came to step {STEPS}");
    }
    println!("{cost:?} to lend and look at {} pictures", frames[0].len() + frames[1].len());
    for (player, session) in both.iter().enumerate() {
        let report = session.net_report().unwrap();
        assert!(report.counters.replayed > 50, "steps were played again: {:?}", report.counters);
        assert_eq!(report.sums[..STEPS as usize], sums[..]);
        assert_eq!(super::played(session).len(), fired[0].len() + fired[1].len(), "each shot heard once");
        let frames = &frames[player];
        // Those given a whole `delay` ahead: the game's first steps are not.
        for step in fired[player].iter().filter(|step| **step > 2 * DELAY) {
            let press = frames.iter().position(|(_, given, ..)| given >= step).unwrap();
            let (played, _, own, heard) = frames[press];
            let before = frames[press - 1].3;
            assert!(played < *step && own && heard == before + 1, "shot of {step}: {:?}", frames[press]);
            let after = frames[press..].iter().take_while(|(now, ..)| *now < step + 2 * LIT);
            let long = after.clone().filter(|(now, ..)| *now < played + LIT);
            assert!(long.clone().all(|(_, _, own, _)| *own), "for as long as it says");
            assert!(after.filter(|(now, ..)| *now >= played + LIT).all(|(_, _, own, _)| !own), "and once");
        }
    }
}

/// A press that would do nothing shows nothing, and what a script never made ready is shown in
/// its step alone.
#[test]
fn nothing_is_shown_of_a_press_the_script_is_not_ready_for() {
    let mut session = yard();
    let world = &mut session.game.world;
    let (flash, part) = (world.named("flash_0").unwrap(), world.component("AtOnce").unwrap());
    let ready = |world: &frost_core::World| world.at_once(Some(PlayerId(0))).next().unwrap().ready;
    assert!(!ready(world), "until the script says so");
    let mut early = 0;
    for ready in [false, true] {
        let mut rollback = crate::net::Rollback::new(&session, 12).unwrap();
        session.game.world.set(flash, part, "ready", Value::Bool(ready)).unwrap();
        let first = session.steps() + 1;
        rollback.guess(first + 2, PlayerId(0), vec![1.0, 0.0]);
        early += rollback.show_at_once(&session.game, PlayerId(0), first + 2).len();
        assert_eq!(early, usize::from(ready), "ready {ready}");
        // Another press of it, while the first has not had its step: nothing.
        rollback.guess(first + 4, PlayerId(0), vec![1.0, 0.0]);
        assert!(rollback.show_at_once(&session.game, PlayerId(0), first + 4).is_empty());
    }
}

/// A press that came too late to count in its step is given with a later one: the shot moves,
/// and is heard once, at the press.
#[test]
fn a_press_that_came_too_late_is_not_heard_again_when_it_counts() {
    let mut session = yard();
    session.step().unwrap();
    let (me, first) = (PlayerId(0), session.steps() + 1);
    let mut rollback = crate::net::Rollback::new(&session, 12).unwrap();
    let press = first + 3;
    let mut heard = 0;
    for step in first..first + 40 {
        // Four steps ahead; the click is a step long, and shorter than its way to the relay.
        let ahead = step + 3;
        rollback.guess(ahead, me, vec![f32::from(u8::from(ahead == press)), 0.0]);
        heard += rollback.show_at_once(&session.game, me, ahead).len();
        rollback.advance(&mut session).unwrap();
        // What counts of a step comes six steps after it: the click's step, and it is not in it.
        for player in (0..2).map(PlayerId).filter(|_| step >= first + 6) {
            let ruled = step - 6;
            let made = rollback.input_for(ruled, player.0);
            let counts = if ruled == press || player != me { vec![0.0, 0.0] } else { made };
            rollback.give(ruled, player, &counts).unwrap();
        }
    }
    assert_eq!((shots(&session, 0), heard), (1, 1), "one shot, heard at the press");
    assert_eq!(super::played(&session).len(), 0, "and not when its step came");
}

#[test]
fn a_name_a_game_has_not_is_said_as_it_loads() {
    let said = |fields: &str| {
        let project = "scene = \"s.toml\"\n[input]\nactions = [\"fire\"]\n".to_owned();
        let scene = format!("[flash]\nTransform = {{}}\nOpacity = {{}}\nAtOnce = {{ {fields} }}\n");
        let files = [("g.toml".to_owned(), project), ("s.toml".to_owned(), scene)];
        Session::from_files(Path::new("g.toml"), files).map(|_| ()).map_err(|error| error.to_string())
    };
    assert_eq!(said("action = \"fire\""), Ok(()), "in 2D too");
    let wrong = said("action = \"shoot\"").unwrap_err();
    assert!(wrong.starts_with("E0617") && wrong.contains("names the action `shoot`"), "{wrong}");
    let wrong = said("action = \"fire\", sound = \"bang.wav\"").unwrap_err();
    assert!(wrong.starts_with("E0617") && wrong.contains("names the sound `bang.wav`"), "{wrong}");
}
