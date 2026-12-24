//! `MouseLook`: what a player's own window draws while their inputs are given ahead.

use std::path::Path;
use std::time::{Duration, Instant};

use frost_core::{quat, NetRequest, Place, PlayerId, World};

use crate::net::link::OPENING;
use crate::net::NetHands;
use crate::session::Session;

const STEPS: u64 = 80;
const DELAY: u64 = 4;

/// Two walkers, each with a camera behind them that their mouse turns.
fn walkers(looks: &str) -> Session {
    let project = format!("scene = \"s.toml\"\nspace = \"3d\"\nscripts = [\"c.luau\"]\n[components]\nWalker = {{ player = 0, yaw = 0.0, pitch = 0.0 }}\n[input]\nplayers = 2\nactions = [\"go\", \"look_x\", \"look_y\"]\n[net]\nstart = \"s.toml\"\ndelay = {DELAY}\nwindow = 12\n");
    let one = |player: u8| {
        format!("[walker_{player}]\nTransform = {{ x = {player}.0 }}\nWalker = {{ player = {player} }}\n[eye_{player}]\nTransform = {{}}\nCamera = {{}}\nFor = {{ player = {player} }}\n{looks}\n").replace("WALKER", &format!("walker_{player}"))
    };
    let script = r#"
function step(dt)
    for _, one in each("Walker") do
        local player = get(one, "Walker", "player")
        local yaw = get(one, "Walker", "yaw") - input.get("look_x", player) * 0.2
        local pitch = math.clamp(get(one, "Walker", "pitch") + input.get("look_y", player) * 0.1, -40, 60)
        set(one, "Walker", "yaw", yaw)
        set(one, "Walker", "pitch", pitch)
        set(one, "Transform", "z", get(one, "Transform", "z") - input.get("go", player) * dt)
        local x, y, z = get(one, "Transform", "x"), get(one, "Transform", "y"), get(one, "Transform", "z")
        local qx, qy, qz, qw = quat.turn(yaw, pitch, 0)
        local dx, dy, dz = quat.rotate(qx, qy, qz, qw, 0.8, 0, 3)
        local eye = find("eye_" .. player)
        for field, value in { x = x + dx, y = y + 1.5 + dy, z = z + dz, qx = qx, qy = qy, qz = qz, qw = qw } do
            set(eye, "Transform", field, value)
        end
    end
end
"#;
    let scene = one(0) + &one(1);
    let files = [("g.toml", project), ("s.toml", scene), ("c.luau", script.to_owned())];
    Session::from_files(Path::new("g.toml"), files.map(|(name, text)| (name.to_owned(), text))).unwrap()
}

const ROUND: &str = "MouseLook = { right = \"look_x\", up = \"look_y\", right_degrees = 0.2, up_degrees = 0.1, lowest = -40, highest = 60, around = \"WALKER\", height = 1.5 }";

/// What a player's hands do for a step: a mouse that swings about, past the pitch's limits,
/// rests and starts again.
fn hands(step: u64, player: u8) -> [f32; 3] {
    let n = (step + u64::from(player) * 13) as f32;
    let resting = step % 20 > 15;
    let look = if resting { 0.0 } else { 1.0 };
    [0.0, look * (n * 0.7).sin() * 60.0 + look * 25.0, look * (n * 0.09).cos() * 90.0]
}

/// The eye of a player, from the middle of what it goes round.
fn eye(world: &World, player: u8) -> Place {
    let of = |name: &str| world.place(world.named(&format!("{name}_{player}")).unwrap()).unwrap();
    let (eye, walker) = (of("eye"), of("walker"));
    Place { at: [0, 1, 2].map(|axis| eye.at[axis] - walker.at[axis]), ..eye }
}

/// Degrees between two eyes, and metres.
fn apart(one: Place, other: Place) -> (f64, f64) {
    let [x, y, z, w] = one.turn;
    let turned = quat::mul([-x, -y, -z, w], other.turn);
    let gap = (0..3).map(|axis| (one.at[axis] - other.at[axis]).powi(2)).sum::<f64>().sqrt();
    (turned[..3].iter().map(|n| n * n).sum::<f64>().sqrt() * 2.0_f64.to_degrees(), gap)
}

/// Two sessions whose inputs are given four steps ahead. What each window would draw is, frame
/// by frame, the turn of the same game with no delay at all, and the worlds are the same to
/// the bit as if nothing had been drawn.
#[test]
fn a_look_given_ahead_is_seen_at_once_and_once_and_the_world_never_knows() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let port = std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    // The same game alone: the eyes after each step, and the checksums.
    let mut alone = walkers(ROUND);
    let mut eyes = vec![[0, 1].map(|player| eye(&alone.game.world, player))];
    let mut sums = Vec::new();
    for step in 1..=STEPS + 2 * DELAY {
        for player in 0..2 {
            alone.game.input.set_player(PlayerId(player), &hands(step, player));
        }
        alone.step().unwrap();
        assert!(alone.looked().is_none(), "nothing is given ahead in a game alone");
        eyes.push([0, 1].map(|player| eye(&alone.game.world, player)));
        sums.push(alone.checksum());
    }
    let mut both = [NetRequest::Host { address: None }, NetRequest::Join { address: None }].map(|request| {
        let mut session = walkers(ROUND);
        session.game.net_address = Some(format!("127.0.0.1:{port}"));
        session.game.net_asked.push(request);
        session.net_answer(NetHands::Held).unwrap();
        session
    });
    let (begun, mut drawn, mut late, mut cost) = (Instant::now(), [0; 2], 0.0_f64, Duration::ZERO);
    while !both.iter().all(|session| session.net_live() && session.net_done(STEPS)) {
        for (player, session) in both.iter_mut().enumerate() {
            if !session.net_live() {
                session.net_answer(NetHands::Held).unwrap();
                continue;
            }
            // A frame of a window: what came is heard, and a step is played. Each gives the
            // step it gives what the hands hold then.
            session.net_hold(&hands(session.net_next_given(), player as u8));
            session.net_pump(NetHands::Held).unwrap();
            session.net_hold(&hands(session.net_next_given(), player as u8));
            session.net_step(NetHands::Held, STEPS).unwrap();
            let (played, given) = (session.steps(), session.net_next_given() - 1);
            let (sum, looked) = (session.checksum(), Instant::now());
            let turned = session.looked();
            cost += looked.elapsed();
            let world = &mut session.game.world;
            let shown = world.drawn_at(turned, |world| eye(world, player as u8));
            let (degrees, metres) = apart(shown, eyes[given as usize][player]);
            assert!(degrees < 0.001 && metres < 0.0001, "step {played} of {given}: {degrees} {metres}");
            late = late.max(apart(eye(world, player as u8), eyes[given as usize][player]).0);
            assert_eq!(world.checksum(), sum, "the world is as it was");
            drawn[player] += u64::from(given == played + DELAY);
        }
        assert!(begun.elapsed() < Duration::from_secs(60), "never came to step {STEPS}");
    }
    println!("frames {drawn:?}; undrawn the eye is up to {late:.1} degrees late; {cost:?} for them all");
    assert!(drawn.iter().all(|frames| *frames >= 60) && late > 20.0);
    for session in &both {
        assert_eq!(session.net_report().unwrap().sums[..STEPS as usize], sums[..STEPS as usize]);
    }
}

#[test]
fn an_action_a_game_has_not_is_said_as_it_loads() {
    let said = |looks: &str| {
        let project = "scene = \"s.toml\"\nspace = \"3d\"\n[input]\nactions = [\"look_x\"]\n".to_owned();
        let scene = format!("[eye]\nTransform = {{}}\nCamera = {{}}\nMouseLook = {{ {looks} }}\n");
        let files = [("g.toml".to_owned(), project), ("s.toml".to_owned(), scene)];
        Session::from_files(Path::new("g.toml"), files).map(|_| ()).map_err(|error| error.to_string())
    };
    assert_eq!(said("right = \"look_x\""), Ok(()));
    let wrong = said("right = \"look_x\", up = \"look_y\"").unwrap_err();
    assert!(wrong.starts_with("E0617") && wrong.contains("names the action `look_y`"), "{wrong}");
    let none = said("degrees = 1").unwrap_err();
    assert!(none.contains("degrees"), "{none}");
    assert!(said("height = 1").unwrap_err().contains("names no action"));
}
