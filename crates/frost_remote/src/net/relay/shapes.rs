//! One room, screens of other shapes: a page, a phone, a tablet and a desktop play one game
//! that fills its screen. The frame is part of what the world comes to (the interface stands
//! on its edges, scripts ask its size), so it is the project's on all of them.

use std::path::Path;

use frost_platform::{Devices, Key, Pointer};

use super::tests::{settings, Running};
use super::under_way::{agree, until, Machine};
use crate::net::link::OPENING;
use crate::session::Session;

const PROJECT: &str = r##"
id = "com.example.shapes"
scene = "scene.toml"
scripts = ["step.luau"]
[net]
begin_with = 1
[components]
Runner = { player = 0, taps = 0, wide = 0.0 }
[input]
actions = ["x", "y", "press"]
players = 4
[input.pointer]
x = "x"
y = "y"
[input.keys]
press = "MouseLeft"
[ui]
press = "press"
[window]
size = [1280, 720]
fit = "fill"
safe = "under"
"##;

/// Each player has a button at the frame's right edge, one over the other; a tap counts for
/// the player whose button it was. What the frame says of itself is in the world too.
const STEP: &str = r#"
function step()
    for _, one in each("Runner") do
        local width = frame.size()
        set(one, "Runner", "wide", width + frame.safe())
        for _ in events("tap_" .. get(one, "Runner", "player")) do
            set(one, "Runner", "taps", get(one, "Runner", "taps") + 1)
        end
    end
end
"#;

/// The middle of player `n`'s button, in from the right and the bottom of what a machine's
/// screen keeps clear, in the frame's units.
fn button(n: u8) -> (f32, f32) {
    (100.0, 100.0 + 120.0 * f32::from(n))
}

fn scene() -> String {
    (0..4)
        .map(|n| {
            format!(
                "[runner_{n}]\nRunner = {{ player = {n} }}\n[button_{n}]\nTransform = {{}}\n\
                 Node = {{ w = 120, h = 80 }}\nButton = {{ event = \"tap_{n}\" }}\nFor = {{ player = {n} }}\n\
                 Screen = {{}}\nAnchor = {{ x = 1, y = 0, dx = -40, dy = {} }}\n",
                60 + 120 * n
            )
        })
        .collect()
}

/// The game as a player's program or a page starts it on `screen`: in pixels, with what a
/// notch and a home bar cover from its left, top, right and bottom.
fn started(screen: ((u32, u32), [u32; 4])) -> Session {
    let files = [
        ("game.toml".to_owned(), PROJECT.to_owned()),
        ("scene.toml".into(), scene()),
        ("step.luau".into(), STEP.to_owned()),
    ];
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    session.set_safe_area(screen.1);
    if session.takes_shape() {
        let (width, height) = session.filled(screen);
        session.resize(width, height).unwrap();
    }
    if session.under() {
        session.set_safe(session.insets_in_frame(screen.0, screen.1)).unwrap();
    }
    session
}

#[test]
fn four_screens_of_other_shapes_play_one_game_and_a_tap_is_the_same_button_s_on_all() {
    const SCREENS: [((u32, u32), [u32; 4]); 4] =
        [((1161, 720), [0; 4]), ((844, 390), [47, 0, 47, 21]), ((1024, 768), [0; 4]), ((1280, 720), [0; 4])];
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let running = &Running::start(settings(&[("TOKENS", "open".into()), ("GAMES", "*".into())]));
    let (first, code) = Machine::seated(started(SCREENS[0]), running, None);
    let mut machines = vec![first];
    for screen in &SCREENS[1..] {
        machines.push(Machine::seated(started(*screen), running, Some(&code)).0);
    }
    until(&mut machines, "under way", |all| {
        all.iter().all(|machine| (0..4).all(|player| machine.person(player)))
    });

    let taps = |machine: &Machine, player: u8| {
        let world = machine.session.world();
        let runner = world.named(&format!("runner_{player}")).unwrap();
        world.get(runner, world.component("Runner").unwrap(), "taps").unwrap()
    };
    let mut left = Devices::default();
    left.keys.set(Key::named("MouseLeft").unwrap(), true);
    for player in 0..4u8 {
        let at = usize::from(player);
        let (screen, insets) = SCREENS[at];
        // Where that machine draws its button: at its own screen's edges, the frame as large
        // as fits its safe part.
        let (wide, tall) =
            ((screen.0 - insets[0] - insets[2]) as f32, (screen.1 - insets[1] - insets[3]) as f32);
        let scale = (wide / 1280.0).min(tall / 720.0);
        let (x, y) = button(player);
        let pointer = Pointer {
            x: (insets[0] as f32 + wide - x * scale) / screen.0 as f32,
            y: (insets[1] as f32 + tall - y * scale) / screen.1 as f32,
        };
        let over = Devices { pointer: Some(pointer), ..Devices::default() };
        let pressed = Devices { pointer: Some(pointer), ..left };
        for devices in [over, pressed, over] {
            machines[at].give(devices, screen);
            // Past the step that has it: how far ahead one gives is the line's and the load's.
            let to = machines[at].session.net_next_given() + 2;
            until(&mut machines, "a while on", |all| all.iter().all(|machine| machine.confirmed() > to));
        }
        let one = frost_core::Value::I32(1);
        until(&mut machines, "tapped", |all| all.iter().all(|machine| taps(machine, player) == one));
        for (one, machine) in machines.iter().enumerate() {
            for other in 0..4 {
                let told = frost_core::Value::I32(i32::from(other <= player));
                assert_eq!(taps(machine, other), told, "player {other}'s taps on machine {one}");
            }
        }
    }
    agree(&machines);
}
