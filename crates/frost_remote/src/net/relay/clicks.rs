//! A click is one click, however short, wherever the steps of the session it is made in stand:
//! a key that went down and came up while no step was given this player's input, or in a step
//! whose input came too late to count, is still pressed once, for everybody.

use std::path::Path;
use std::time::{Duration, Instant};

use frost_core::PlayerId;
use frost_platform::{Devices, Key};

use super::under_way::{agree, frame, relay, until, Machine};
use crate::net::link::OPENING;
use crate::session::Session;

const PROJECT: &str = r#"
id = "com.example.clicks"
scene = "scene.toml"
scripts = ["step.luau"]
[net]
begin_with = 2
[components]
Runner = { player = 0, down = 0.0, clicks = 0, lit = 0 }
[input]
actions = ["fire"]
players = 2
[input.keys]
fire = "Space"
"#;

const STEP: &str = r#"
function step()
    for _, one in each("Runner") do
        local now = input.get("fire", get(one, "Runner", "player"))
        if now > 0 and get(one, "Runner", "down") == 0 then
            set(one, "Runner", "clicks", get(one, "Runner", "clicks") + 1)
            set(one, "Runner", "lit", 4)
        end
        local lit = math.max(0, get(one, "Runner", "lit") - 1)
        set(one, "Runner", "lit", lit)
        set(one, "Opacity", "alpha", if lit > 0 then 1 else 0)
        set(one, "Runner", "down", now)
    end
end
"#;

/// What a click shows for three steps, at once for who made it.
const SCENE: &str = r#"
[a]
Opacity = { alpha = 0 }
Runner = { player = 0 }
AtOnce = { player = 0, action = "fire", ready = true }
[b]
Opacity = { alpha = 0 }
Runner = { player = 1 }
AtOnce = { player = 1, action = "fire", ready = true }
"#;

fn clickers(project: &str) -> Session {
    let files = [
        ("game.toml".into(), project.to_owned()),
        ("scene.toml".into(), SCENE.to_owned()),
        ("step.luau".into(), STEP.to_owned()),
    ];
    Session::from_files(Path::new("game.toml"), files).unwrap()
}

/// The clicks of player 1 in a machine's world.
fn clicks(machine: &Machine) -> i32 {
    let world = machine.session.world();
    let own = world.named("b").unwrap();
    match world.get(own, world.component("Runner").unwrap(), "clicks") {
        Ok(frost_core::Value::I32(clicks)) => clicks,
        other => panic!("{other:?}"),
    }
}

fn two(running: &super::tests::Running) -> Vec<Machine> {
    let (host, code) = Machine::seated(clickers(PROJECT), running, None);
    let mut machines = vec![host, Machine::seated(clickers(PROJECT), running, Some(&code)).0];
    until(&mut machines, "begun", |all| all.iter().all(|machine| machine.confirmed() > 30));
    assert_eq!(machines[1].session.shown_player(), PlayerId(1));
    machines
}

/// Space, down for the one frame that comes next.
fn click(machines: &mut [Machine]) {
    let mut down = Devices::default();
    down.keys.set(Key::named("Space").unwrap(), true);
    machines[1].give(down, (320, 180));
    frame(machines);
    machines[1].give(Devices::default(), (320, 180));
}

/// Plays on with no hand on the keys, and answers how often player 1's click began to be
/// shown at their own machine, once each time.
fn plays(machines: &mut [Machine], ms: u64) -> u32 {
    let (began, mut shown, mut times) = (Instant::now(), false, 0);
    while began.elapsed() < Duration::from_millis(ms) {
        let now = shown_at(&mut machines[1]);
        times += u32::from(now && !shown);
        shown = now;
        machines[1].give(Devices::default(), (320, 180));
        frame(machines);
    }
    times
}

/// Whether a window at this machine would show player 1's click now.
fn shown_at(machine: &mut Machine) -> bool {
    let session = &mut machine.session;
    let mut lent = session.lent_at_once();
    let seen = session.game.world.drawn_faded(&mut lent, |world| {
        world.get(world.named("b").unwrap(), world.component("Opacity").unwrap(), "alpha").unwrap()
    });
    session.drew_at_once(lent);
    seen == frost_core::Value::F32(1.0)
}

/// A machine that stood still plays what it missed first, and gives no input while it does.
#[test]
fn a_click_made_while_a_machine_catches_up_is_one_click() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let running = relay();
    let machines = &mut two(&running);
    for made in 1..=5 {
        // Its steps are slow, so what it missed is more than a frame of catching up.
        let slowed = |machines: &mut [Machine], micros| {
            let net = machines[1].session.net.as_mut().unwrap();
            net.rollback.as_mut().unwrap().slowed = Duration::from_micros(micros);
        };
        slowed(machines, 3_000);
        let began = Instant::now();
        while began.elapsed() < Duration::from_millis(500) {
            frame(&mut machines[..1]);
        }
        click(machines);
        slowed(machines, 0);
        plays(machines, 800);
        assert_eq!([clicks(&machines[0]), clicks(&machines[1])], [made; 2], "after click {made}");
    }
    agree(machines);
}

/// The line is long all at once: the input of the steps the click was in comes too late, and
/// the relay has ruled them without it.
#[test]
fn a_click_that_came_too_late_is_one_click_a_little_later() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let running = relay();
    let machines = &mut two(&running);
    for made in 1..=4 {
        machines[1].session.net_condition(40, 0, 0.0, 3);
        plays(machines, 1_500);
        let wrong = |machines: &[Machine]| machines[1].session.net_report().unwrap().counters.wrong;
        let before = wrong(machines);
        machines[1].session.net_condition(600, 0, 0.0, 3);
        click(machines);
        // Shown with the hand, and not again as it counts after all, half a second later.
        let shown = plays(machines, 700);
        machines[1].session.net_condition(40, 0, 0.0, 3);
        assert_eq!(shown + plays(machines, 1_500), 1, "click {made} is seen once");
        assert!(wrong(machines) > before, "click {made} came in time");
        assert_eq!([clicks(&machines[0]), clicks(&machines[1])], [made; 2], "after click {made}");
    }
    agree(machines);
}

/// Four who come in at once play as soon as they press: how far ahead their inputs are given
/// while the room begins is found once, not added to with each that is on its way there, and
/// what it is too much goes in two seconds, not in half a minute.
#[test]
fn who_comes_in_as_the_room_begins_gives_no_further_ahead_than_the_line_asks() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let running = &relay();
    let four = || {
        let project =
            PROJECT.replace("begin_with = 2", "begin_with = 1").replace("players = 2", "players = 4");
        clickers(&project)
    };
    let (host, code) = Machine::seated(four(), running, None);
    let mut machines = vec![host];
    machines.extend((0..3).map(|_| Machine::seated(four(), running, Some(&code)).0));
    let machines = &mut machines;
    let delays = |machines: &[Machine]| {
        let delay = |machine: &Machine| machine.session.net_report().map_or(0, |net| net.delay);
        machines.iter().map(delay).collect::<Vec<_>>()
    };
    let (began, mut most) = (Instant::now(), 0);
    while began.elapsed() < Duration::from_millis(1_500) {
        plays(machines, 50);
        most = most.max(delays(machines).into_iter().max().unwrap());
    }
    plays(machines, 2_500);
    let after = delays(machines);
    println!("at most {most} steps ahead as it began, then {after:?}");
    assert!(most <= 12 && after.iter().all(|delay| *delay <= 6), "{most} steps ahead, then {after:?}");
    agree(machines);
}
