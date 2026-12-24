//! Games under way in a relay's room, each session played by the window's own clock as a
//! page or a desktop plays: whoever comes late takes a seat, whoever leaves gives theirs
//! back to the game's bot, and nobody waits for a slow one.

use std::path::Path;
use std::time::{Duration, Instant};

use frost_core::PlayerId;
use frost_platform::{Devices, Motion};

use super::client::Answer;
use super::tests::{settings, Running};
use crate::net::link::OPENING;
use crate::session::Session;
use crate::Play;

/// One player's machine.
pub(super) struct Machine {
    play: Play,
    pub(super) session: Session,
}

impl Machine {
    /// In a room of `running`: a new one, or the one of this code.
    pub(super) fn seated(session: Session, running: &Running, code: Option<&str>) -> (Self, String) {
        Self::seated_with(session, running, code, "")
    }

    /// With a connect token.
    pub(super) fn seated_with(
        mut session: Session,
        running: &Running,
        code: Option<&str>,
        token: &str,
    ) -> (Self, String) {
        let (relay, key) = (running.address.to_string(), super::secure::hex(&running.settings.key.public()));
        let (_, code) = session.net_room(Some((&relay, &key, token)), code, Duration::from_secs(5)).unwrap();
        (Self { play: Play::new(&session).unwrap(), session }, code)
    }

    /// In any room of `running`, as `net.join()` asks.
    fn anywhere(mut session: Session, running: &Running) -> (Self, String) {
        let (relay, key) = (running.address.to_string(), super::secure::hex(&running.settings.key.public()));
        let asking = session.net_ask(super::Seat::Any, Some((&relay, &key, ""))).unwrap();
        let Answer::Room(relayed) = asking.wait(Duration::from_secs(5)).unwrap() else { panic!("a list") };
        let code = relayed.room.code();
        session.net = Some(Box::new(session.net_seated(relayed).unwrap()));
        (Self { play: Play::new(&session).unwrap(), session }, code)
    }

    pub(super) fn confirmed(&self) -> u64 {
        self.session.net_report().map_or(0, |net| net.confirmed)
    }

    /// The checksum of a confirmed step, of those since it came in.
    fn sum(&self, step: u64) -> Option<u64> {
        let net = self.session.net_report()?;
        net.sums.get(step.checked_sub(net.from + 1)? as usize).copied()
    }

    /// What this machine's mouse and keys say from now on, over a drawing area `area`.
    pub(super) fn give(&mut self, devices: Devices, area: (u32, u32)) {
        self.play.input(&mut self.session, devices, area);
    }

    pub(super) fn person(&self, player: u8) -> bool {
        self.session.game.played.person(PlayerId(player))
    }
}

/// A frame of every machine; and the engine's word when one fails.
pub(super) fn frame(machines: &mut [Machine]) {
    for machine in machines {
        assert_eq!(machine.play.simulate(&mut machine.session, Instant::now()), None);
    }
    std::thread::sleep(Duration::from_millis(2));
}

pub(super) fn until(machines: &mut [Machine], what: &str, done: impl Fn(&[Machine]) -> bool) {
    let begun = Instant::now();
    while !done(machines) {
        frame(machines);
        let state = || {
            let one = |m: &Machine| format!("{:?} {:?}", m.confirmed(), m.session.net_words());
            machines.iter().map(one).collect::<Vec<_>>()
        };
        assert!(begun.elapsed() < Duration::from_secs(40), "never {what}: {:?}", state());
    }
}

/// Every two machines have one checksum at every step both confirmed.
pub(super) fn agree(machines: &[Machine]) {
    let first = &machines[0];
    for (at, other) in machines.iter().enumerate().skip(1) {
        let both = 1..=first.confirmed().min(other.confirmed());
        let pairs = both.filter_map(|step| Some((step, first.sum(step)?, other.sum(step)?)));
        let mut compared = 0;
        for (step, one, two) in pairs {
            assert_eq!(one, two, "machine {at} at step {step}");
            compared += 1;
        }
        assert!(compared > 60, "machine {at}: {compared} steps compared");
        assert!(other.session.net.as_ref().unwrap().desync.is_none(), "machine {at}");
    }
}

pub(super) fn relay() -> Running {
    Running::start(settings(&[("TOKENS", "open".into()), ("GAMES", "*".into())]))
}

/// One person begins with bots in three seats. A second comes while the relay still holds
/// every input, a third when it does not and takes the game's moment from another; each
/// takes a seat over from its bot within two seconds. One leaves and the bot goes on; one
/// more comes into that seat.
#[test]
fn whoever_comes_late_takes_a_seat_over_from_its_bot_and_gives_it_back() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let running = relay();
    let court = || {
        let bots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/duel/bots.toml");
        Session::load(&bots).unwrap()
    };
    let (first, code) = Machine::seated(court(), &running, None);
    let mut machines = vec![first];
    until(&mut machines, "under way", |all| all[0].confirmed() > 60);
    assert!(machines[0].person(0) && !machines[0].person(1));

    for (seat, at) in [(1, 60), (2, super::clock::CAP + 90)] {
        until(&mut machines, "that far", |all| all[0].confirmed() > at);
        let came = Instant::now();
        let (late, _) = Machine::seated(court(), &running, Some(&code));
        assert_eq!(late.session.net.as_ref().unwrap().me, seat);
        machines.push(late);
        until(&mut machines, "a person", |all| all.iter().all(|machine| machine.person(seat)));
        println!(
            "seat {seat} taken after {:?}: {:?}",
            came.elapsed(),
            machines[usize::from(seat)].session.net.as_ref().unwrap().joined
        );
        assert!(came.elapsed() < Duration::from_secs(2), "{:?}", came.elapsed());
    }
    let to = machines[0].confirmed() + 120;
    until(&mut machines, "two seconds together", |all| all.iter().all(|machine| machine.confirmed() > to));
    agree(&machines);

    // The second leaves: its seat is the bot's again at once, and no one waited.
    drop(machines.remove(1));
    until(&mut machines, "left", |all| all.iter().all(|machine| !machine.person(1)));
    assert_eq!(machines[0].session.net_words().as_deref(), Some("player 2 left"));
    let (again, _) = Machine::seated(court(), &running, Some(&code));
    assert_eq!(again.session.net.as_ref().unwrap().me, 1, "the seat that was left");
    machines.push(again);
    until(&mut machines, "back", |all| all.iter().all(|machine| machine.person(1)));
    let to = machines[0].confirmed() + 90;
    until(&mut machines, "together again", |all| all.iter().all(|machine| machine.confirmed() > to));
    agree(&machines);
}

/// The relay closes a room it failed on: whoever plays there is told why, in words.
#[test]
fn a_room_the_relay_failed_on_ends_for_its_player_in_words() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let bots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/duel/bots.toml");
    let running = relay();
    let (first, _) = Machine::seated(Session::load(&bots).unwrap(), &running, None);
    let mut machines = [first];
    until(&mut machines, "under way", |all| all[0].confirmed() > 30);
    let mut relay = running.stop();
    relay.rooms[0].held[0].values = Vec::new();
    let _running = Running::of(relay);
    let [mut machine] = machines;
    let begun = Instant::now();
    let said = loop {
        assert!(begun.elapsed() < Duration::from_secs(5), "never told");
        if let Some(said) = machine.play.simulate(&mut machine.session, Instant::now()) {
            break said;
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    assert!(said.contains("E0549") && said.contains("ask for a room again"), "{said}");
}

/// Sixteen people, the most a room has, with as many actions as a step may have, all of them
/// moving: more than a datagram holds. One is 400 ms away over a line that loses 5 in 100. The
/// other fifteen never wait, and all come to one checksum at every step.
#[test]
fn nobody_waits_for_a_slow_player() {
    const SIXTEEN: &str = r#"
id = "com.example.sixteen"
scene = "scene.toml"
scripts = ["step.luau"]
[net]
window = 12
[components]
Runner = { player = 0, x = 0.0 }
[input]
actions = ACTIONS
players = 16
"#;
    const STEP: &str = r#"
function step(dt)
    for _, one in each("Runner") do
        local player = get(one, "Runner", "player")
        local way = if input.person(player) then input.get("a31", player) else 0.25
        set(one, "Runner", "x", get(one, "Runner", "x") * 0.99 + way)
    end
end
"#;
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let running = Running::start(settings(&[
        ("TOKENS", "open".into()),
        ("GAMES", "*".into()),
        ("RATE_ADDRESS", "100,100,100".into()),
    ]));
    let scene: String = (0..16).map(|n| format!("[runner_{n}]\nRunner = {{ player = {n} }}\n")).collect();
    let actions: Vec<String> = (0..32).map(|n| format!("a{n}")).collect();
    let project = SIXTEEN.replace("ACTIONS", &format!("{actions:?}"));
    let game = || {
        Session::from_files(
            Path::new("game.toml"),
            [
                ("game.toml".into(), project.clone()),
                ("scene.toml".into(), scene.clone()),
                ("step.luau".into(), STEP.to_owned()),
            ],
        )
        .unwrap()
    };
    let (first, code) = Machine::seated(game(), &running, None);
    let mut machines = vec![first];
    for _ in 1..16 {
        machines.push(Machine::seated(game(), &running, Some(&code)).0);
    }
    until(&mut machines, "begun", |all| all.iter().all(|machine| machine.confirmed() > 0));
    let slow = 15;
    machines[slow].session.net_condition(400, 40, 0.05, 5);
    let (began, stalls) =
        (Instant::now(), |machine: &Machine| machine.session.net_report().unwrap().counters.stalls);
    let before: Vec<_> = machines.iter().map(|machine| (stalls(machine), machine.confirmed())).collect();
    while began.elapsed() < Duration::from_secs(12) {
        // Each holds its key by dice of its own, so that a guess is often wrong, and turns
        // everything else at every step.
        for (n, machine) in machines.iter_mut().enumerate() {
            let next = machine.session.net_next_given();
            let mut held: [f32; 32] =
                std::array::from_fn(|k| (next * 31 + k as u64 * 7) as f32 % 97.0 / 97.0);
            held[31] = (next / (7 + n as u64) % 3) as f32 - 1.0;
            machine.session.net_hold(&held);
        }
        frame(&mut machines);
    }
    let mut waited = Vec::new();
    for (machine, (stalls_before, confirmed)) in machines.iter().zip(&before) {
        waited.push(stalls(machine) - stalls_before);
        let steps = machine.confirmed() - confirmed;
        println!(
            "player {}: {steps} steps confirmed in 12 s, {} waits, {:?}",
            machine.session.net.as_ref().unwrap().me,
            waited.last().unwrap(),
            machine.session.net_report().unwrap().counters
        );
    }
    assert!(waited[..slow].iter().all(|waits| *waits == 0), "the others never wait: {waited:?}");
    let least =
        machines[..slow].iter().zip(&before).map(|(m, (_, from))| m.confirmed() - from).min().unwrap();
    assert!(least > 600, "{least} steps in 12 seconds");
    agree(&machines);
}

/// What a line does to what a machine sends: how late, how unevenly (ms), and lost.
type Condition = (u64, u64, f64);

/// What a coming cost the inputs of who was there, and of who came: how many steps the relay
/// ruled for them, since theirs came late, and the most in a row; and the steps a second.
#[derive(Debug, Clone, Copy)]
struct Cost {
    there: (i32, i32),
    came: (i32, i32),
    pace: f64,
}

/// One plays alone, another comes in after `alone`, and they play three seconds more.
fn joined(running: &Running, alone: Duration, there: Condition, came: Condition) -> Cost {
    const PAIR: &str = r#"
id = "com.example.pair"
scene = "scene.toml"
scripts = ["step.luau"]
[net]
window = 12
begin_with = 1
[components]
Lamp = { player = 0, last = 0.0, lost = 0, row = 0, worst = 0 }
[input]
actions = ["move"]
players = 2
"#;
    // Every step's input is another than the last's, so the same again is one of the relay's.
    const STEP: &str = r#"
function step(dt)
    for _, one in each("Lamp") do
        local player = get(one, "Lamp", "player")
        local now = input.get("move", player)
        local dead = input.person(player) and now == get(one, "Lamp", "last")
        local row = if dead then get(one, "Lamp", "row") + 1 else 0
        set(one, "Lamp", "row", row)
        set(one, "Lamp", "worst", math.max(row, get(one, "Lamp", "worst")))
        set(one, "Lamp", "lost", get(one, "Lamp", "lost") + if dead then 1 else 0)
        set(one, "Lamp", "last", now)
    end
end
"#;
    let seated = |code: Option<&str>, (latency, jitter, loss): Condition| {
        let files = [
            ("game.toml".into(), PAIR.to_owned()),
            ("scene.toml".into(), "[a]\nLamp = { player = 0 }\n[b]\nLamp = { player = 1 }\n".to_owned()),
            ("step.luau".into(), STEP.to_owned()),
        ];
        let game = Session::from_files(Path::new("game.toml"), files).unwrap();
        let (mut machine, code) = Machine::seated(game, running, code);
        machine.session.net_condition(latency, jitter, loss, 1);
        (machine, code)
    };
    let of = |machine: &Machine, name: &str| {
        let world = &machine.session.game.world;
        let (lamp, one) = (world.component("Lamp").unwrap(), world.named(name).unwrap());
        ["lost", "worst"].map(|field| match world.get(one, lamp, field).unwrap() {
            frost_core::Value::I32(steps) => steps,
            other => panic!("{other:?}"),
        })
    };
    let play = |machines: &mut [Machine], long: Duration| {
        let began = Instant::now();
        while began.elapsed() < long {
            for machine in machines.iter_mut() {
                let next = machine.session.net_next_given();
                machine.session.net_hold(&[(next % 7) as f32 / 7.0]);
            }
            frame(machines);
        }
        began.elapsed().as_secs_f64()
    };
    let (first, code) = seated(None, there);
    let mut machines = vec![first];
    play(&mut machines, alone);
    let (before, from) = (of(&machines[0], "a"), machines[0].confirmed());
    machines.push(seated(Some(&code), came).0);
    let seconds = play(&mut machines, Duration::from_secs(3));
    let (a, b) = (of(&machines[0], "a"), of(&machines[0], "b"));
    Cost {
        there: (a[0] - before[0], a[1]),
        came: (b[0], b[1]),
        pace: (machines[0].confirmed() - from) as f64 / seconds,
    }
}

fn crowd() -> Running {
    let many = [("TOKENS", "open"), ("GAMES", "*"), ("RATE_ADDRESS", "1000,1000,1000")];
    Running::start(settings(&many.map(|(key, value)| (key, value.to_owned()))))
}

/// Whoever plays keeps their keys when another comes: an input that is late is a press lost.
/// And the two do not hurry the game's time between them.
#[test]
fn nobody_loses_their_keys_when_another_comes() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let running = crowd();
    let one = |n: u64| joined(&running, Duration::from_millis(700 + 3 * n), (0, 0, 0.0), (5 * n, 0, 0.0));
    let all: Vec<Cost> = (0..6).map(one).collect();
    println!("{all:#?}");
    assert!(all.iter().all(|cost| cost.there.1 <= 6 && cost.came.1 <= 12), "a tenth of a second, a fifth");
    assert!(all.iter().all(|cost| (58.0..62.5).contains(&cost.pace)));
}

/// Many joins, near and far, on a machine with as many rooms at once as `FROST_JOINS_ROOMS`
/// (docs/multiplayer.md): `cargo test --release -p frost_remote --features relay --lib
/// what_another_coming_costs -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement"]
fn what_another_coming_costs() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let rooms = std::env::var("FROST_JOINS_ROOMS").ok().and_then(|n| n.parse().ok()).unwrap_or(6_u64);
    let running = &crowd();
    let (near, far) = ((0, 0, 0.0), (100, 20, 0.01));
    for (what, there, came) in [
        ("both near", near, near),
        ("100 ms and jitter to who comes", near, far),
        ("100 ms and jitter to who is there", far, near),
        ("100 ms and jitter to both", far, far),
    ] {
        let mut all: Vec<Cost> = std::thread::scope(|scope| {
            let room = |room: u64| {
                let one = move |n: u64| {
                    joined(running, Duration::from_millis(700 + 17 * n + 5 * room), there, came)
                };
                scope.spawn(move || (0..4).map(one).collect::<Vec<_>>())
            };
            let rooms: Vec<_> = (0..rooms).map(room).collect();
            rooms.into_iter().flat_map(|room| room.join().unwrap()).collect()
        });
        all.sort_by_key(|cost| cost.there.1);
        let (middle, last) = (all[all.len() / 2], all[all.len() - 1]);
        let came = all.iter().map(|cost| cost.came.1).max().unwrap();
        let pace = all.iter().map(|cost| cost.pace).fold(0.0, f64::max);
        println!(
            "{what}, {} joins: dead inputs in a row of who was there {} in the middle join, {} at most ({} in all in that one); of who came {came} at most; {pace:.1} steps a second at most",
            all.len(), middle.there.1, last.there.1, last.there.0
        );
    }
}

/// A field like a game of many players has: 24 characters, eight of them people's, a
/// hundred crates of 3D physics and a hundred things scripts keep tables about.
const FIELD: &str = r#"
id = "com.example.field"
space = "3d"
scene = "scene.toml"
scripts = ["field.luau"]
[net]
window = 12
begin_with = 1
[physics]
[components]
Runner = { player = 0 }
Loot = { kind = "tin", worth = 1 }
[input]
actions = ["x", "z", "jump", "fire"]
players = 8
recording = [{ steps = 40, x = 1.0 }, { steps = 40, x = -1.0, z = 1.0 }, { steps = 40, z = -1.0 }, { steps = 36000 }]
"#;

const RUNS: &str = r#"
state.about = {}
function step(dt)
    state.n = (state.n or 0) + 1
    for _, one in each("Runner") do
        local player = get(one, "Runner", "player")
        local x, z = math.sin(state.n / 60 + player), math.cos(state.n / 60 + player)
        if player < 8 and input.person(player) then
            x, z = input.get("x", player), input.get("z", player)
        end
        set(one, "Mover", "vx", x * 4)
        set(one, "Mover", "vz", z * 4)
        set(one, "Mover", "vy", if get(one, "Mover", "grounded") then 0 else get(one, "Mover", "vy") - 9.81 * dt)
        local key = tostring(one)
        state.about[key] = state.about[key] or { health = 100, shield = 50, ammo = { 30, 5, 0 }, holds = "slipper", hits = {}, seen = 0 }
        state.about[key].seen += 1
    end
    for _, loot in each("Loot") do
        local key = tostring(loot)
        state.about[key] = state.about[key] or { kind = "tin", owner = -1, until_step = 0, x = 0.0, z = 0.0 }
        state.about[key].x = get(loot, "Transform", "x")
    end
end
"#;

fn field_scene() -> String {
    let mut scene =
        String::from("[ground]\nTransform = { y = -0.5 }\nCollider = { w = 120, h = 1, d = 120 }\n");
    for n in 0..24 {
        let (x, z) = (n % 6 * 4 - 10, n / 6 * 4 - 8);
        scene += &format!("[runner_{n}]\nTransform = {{ x = {x}, y = 1, z = {z} }}\nCollider = {{ shape = \"capsule\", w = 0.6, h = 1.8 }}\nMover = {{}}\nRunner = {{ player = {n} }}\n");
    }
    for n in 0..100 {
        let (x, z) = (n % 10 * 3 - 14, n / 10 * 3 - 14);
        scene += &format!("[crate_{n}]\nTransform = {{ x = {x}, y = 2, z = {z} }}\nCollider = {{ w = 1, h = 1, d = 1 }}\nBody = {{}}\n");
        scene += &format!("[loot_{n}]\nTransform = {{ x = {z}, y = 0.5, z = {x} }}\nLoot = {{}}\n");
    }
    scene
}

/// What joining costs a game like the ones this is for, once it is ten seconds in: the
/// moment's size, making it and landing it, and the time from the link to a person in the
/// seat over a line 25 ms away that loses 1 in 100.
#[test]
#[ignore = "a measurement: cargo test --release -p frost_remote --features relay --lib net::relay::under_way::what -- --ignored --nocapture"]
fn what_coming_late_costs() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let running = relay();
    if let Some(folder) = std::env::var_os("FROST_FIELD") {
        let folder = std::path::PathBuf::from(folder);
        std::fs::create_dir_all(&folder).unwrap();
        for (name, text) in [("game.toml", FIELD), ("scene.toml", &field_scene()), ("field.luau", RUNS)] {
            std::fs::write(folder.join(name), text).unwrap();
        }
    }
    let game = || {
        Session::from_files(
            Path::new("game.toml"),
            [
                ("game.toml".into(), FIELD.to_owned()),
                ("scene.toml".into(), field_scene()),
                ("field.luau".into(), RUNS.to_owned()),
            ],
        )
        .unwrap()
    };
    let (first, code) = Machine::seated(game(), &running, None);
    let mut machines = vec![first];
    until(&mut machines, "ten seconds in", |all| all[0].confirmed() > 600);
    let kept = machines[0].session.game.keep();
    let made = Instant::now();
    let bytes = machines[0].session.moment_to_join(&kept);
    println!("the moment: {} bytes, made in {:?}", bytes.len(), made.elapsed());
    let mut fresh = game();
    let put = Instant::now();
    fresh.put_moment(&bytes).unwrap();
    println!("put into a game just loaded in {:?}", put.elapsed());
    for seat in 1..=2 {
        let session = game();
        let came = Instant::now();
        let (mut late, _) = Machine::seated(session, &running, Some(&code));
        late.session.net_condition(25, 5, 0.01, 9);
        machines[0].session.net_condition(25, 5, 0.01, 8);
        machines.push(late);
        until(&mut machines, "a person", |all| all.iter().all(|machine| machine.person(seat)));
        println!(
            "seat {seat} played by a person after {:?}: {:?}",
            came.elapsed(),
            machines[usize::from(seat)].session.net.as_ref().unwrap().joined
        );
    }
    let to = machines[0].confirmed() + 120;
    until(&mut machines, "two seconds together", |all| all.iter().all(|machine| machine.confirmed() > to));
    agree(&machines);
}

/// Whoever opened a room's link is told so as the game loads, so that its first `on_scene`
/// asks for that room and not for any.
#[test]
fn a_game_loaded_from_a_link_knows_its_room_in_its_first_on_scene() {
    let load = || {
        let key = super::secure::hex(&[9; 32]);
        let game = format!("id = \"com.example.link\"\nscene = \"scene.toml\"\nscripts = [\"a.luau\"]\n[net]\nrelay = \"wss://relay.example.com\"\nrelay_key = \"{key}\"\n[input]\nplayers = 2\nactions = [\"go\"]\n");
        let script = "function on_scene() net.join(net.state().invited) end\nfunction step() end\n";
        let files = [
            ("game.toml", game),
            ("scene.toml", "[thing]\nTransform = {}\n".into()),
            ("a.luau", script.into()),
        ];
        Session::from_files(Path::new("game.toml"), files.map(|(name, text)| (name.to_owned(), text)))
            .unwrap()
    };
    let asked =
        |address: Option<&str>| vec![frost_core::NetRequest::Join { address: address.map(str::to_owned) }];
    let mut session = load();
    session.step().unwrap();
    assert_eq!(session.game.net_asked, asked(None));
    crate::net::invite("K7MX2Q");
    let mut session = load();
    session.step().unwrap();
    assert_eq!(session.game.net_asked, asked(Some("K7MX2Q")));
    assert_eq!(session.net_state().invited.as_deref(), Some("K7MX2Q"));
    session.net_answer(crate::NetHands::Recorded).unwrap();
    assert_eq!(session.net_state().invited, None, "asked once");
}

/// A program that asks for any room gets one it can play from step 1: past that it would be
/// handed the game's moment by a stranger, and C++ reads that. A browser's page may be.
#[test]
fn a_program_that_names_no_room_is_never_handed_a_strangers_moment() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let running = relay();
    let court = || {
        let bots = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/duel/bots.toml");
        Session::load(&bots).unwrap()
    };
    let (first, code) = Machine::anywhere(court(), &running);
    let mut machines = vec![first];
    until(&mut machines, "under way", |all| all[0].confirmed() > 60);
    let (second, same) = Machine::anywhere(court(), &running);
    assert_eq!(same, code, "a room as young as this one is played from step 1");
    machines.push(second);
    until(&mut machines, "past the inputs", |all| all[0].confirmed() > super::clock::CAP);
    let (third, other) = Machine::anywhere(court(), &running);
    assert_ne!(other, code, "a room of its own");
    assert!(machines[1].session.net.as_ref().unwrap().joined.is_none(), "by the inputs alone");
    drop(third);
    agree(&machines);
}

const TWO: &str = r#"
id = "com.example.slow"
scene = "scene.toml"
scripts = ["step.luau"]
[net]
delay = 0
window = 12
[components]
Runner = { player = 0, x = 0.0 }
[input]
actions = ["look"]
players = 2
[input.keys]
look = ["MouseDeltaX"]
[window]
size = [320, 180]
"#;
const TURNS: &str = r#"
function step(dt)
    for _, one in each("Runner") do
        local turned = input.get("look", get(one, "Runner", "player"))
        set(one, "Runner", "x", get(one, "Runner", "x") + turned)
    end
end
"#;

/// A game for two, each of whom turns a runner of their own by the pointer's motion.
fn lookers() -> Session {
    lookers_of(TWO)
}

fn lookers_of(project: &str) -> Session {
    let files = [
        ("game.toml".into(), project.to_owned()),
        ("scene.toml".into(), "[a]\nRunner = { player = 0 }\n[b]\nRunner = { player = 1 }\n".to_owned()),
        ("step.luau".into(), TURNS.to_owned()),
    ];
    Session::from_files(Path::new("game.toml"), files).unwrap()
}

/// How far a player's pointer turned their runner so far, in a machine's world.
fn turned(session: &Session, player: PlayerId) -> f32 {
    let world = &session.game.world;
    let own = world.named(["a", "b"][usize::from(player.0)]).unwrap();
    match world.get(own, world.component("Runner").unwrap(), "x") {
        Ok(frost_core::Value::F32(x)) => x,
        other => panic!("{other:?}"),
    }
}

/// A machine too slow for all the steps it plays again: its input is given a few steps ahead,
/// so it plays fewer, keeps the time, and holds nobody up; and once it is fast again they go.
/// The pointer's way is each player's once, however that number moves meanwhile.
#[test]
fn a_slow_machine_gives_its_input_ahead_and_takes_it_back_when_it_is_fast() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let running = &crowd();
    // Each on a thread of its own: a slow one takes no time of the other's.
    let (say, told_code) = std::sync::mpsc::channel();
    let play = |slow: bool, code: Option<String>, say: Option<std::sync::mpsc::Sender<String>>| {
        let (mut machine, code) = Machine::seated(lookers(), running, code.as_deref());
        if let Some(say) = say {
            say.send(code).unwrap();
        }
        machine.session.net_condition(80, 5, 0.0, 3);
        until(std::slice::from_mut(&mut machine), "begun", |all| all[0].confirmed() > 0);
        let (mut told, mut way, mut seen) = (Vec::new(), 0.0, 0.0);
        for (each, long) in [(0, 4), (2_500, 8), (0, 14)] {
            let rollback = machine.session.net.as_mut().unwrap().rollback.as_mut().unwrap();
            rollback.slowed = Duration::from_micros(if slow { each } else { 0 });
            let (began, mut deepest) = (Instant::now(), 0);
            // What a phase comes to: its last three seconds.
            let (mut from, last) = (None, Duration::from_secs(long - 3));
            while began.elapsed() < Duration::from_secs(long) {
                // Moved while the number does, and not in the last second: the way is played then.
                let step = machine.session.net_next_given();
                let still = long == 4 || long == 14 && began.elapsed() > last + Duration::from_secs(2);
                let moved = if still { 0 } else { step * 31 % 97 };
                way += moved as f32;
                let devices = Devices { motion: Motion([0.0, 0.0, moved as f32, 0.0]), ..Devices::default() };
                machine.play.input(&mut machine.session, devices, (320, 180));
                frame(std::slice::from_mut(&mut machine));
                // What a `MouseLook` draws: played and given, never back and never far behind.
                let net = machine.session.net.as_ref().unwrap();
                let me = PlayerId(net.me);
                let ahead = net.rollback.as_ref().unwrap().given_ahead(me);
                let shown = turned(&machine.session, me) + ahead.map(|values| values[0]).sum::<f32>();
                assert!(shown >= seen && way - shown < 97.0 * 60.0, "slow {slow}: {seen} {shown} {way}");
                seen = shown;
                if began.elapsed() > last {
                    let report = machine.session.net_report().unwrap();
                    from.get_or_insert((report.confirmed, report.counters.stalls));
                    deepest = deepest.max(report.played - report.confirmed);
                }
            }
            let report = machine.session.net_report().unwrap();
            let (confirmed, stalls) = from.unwrap();
            told.push((report.delay, deepest, report.confirmed - confirmed, report.counters.stalls - stalls));
        }
        println!("slow {slow}: (delay, deepest lead, steps in 3 s, waits) {told:?}");
        let me = machine.session.shown_player();
        assert_eq!(turned(&machine.session, me), way, "slow {slow}: the way the pointer made, once");
        (machine.session.net_report().unwrap().sums, told)
    };
    let ((one, fast), (other, slow)) = std::thread::scope(|scope| {
        let first = scope.spawn(|| play(false, None, Some(say)));
        let slow = play(true, Some(told_code.recv().unwrap()), None);
        (first.join().unwrap(), slow)
    });
    assert!(fast.iter().chain(&slow).all(|(.., steps, waits)| (170..=190).contains(steps) && *waits == 0));
    assert!(fast.iter().all(|(delay, ..)| *delay == 0), "who has room gives nothing ahead");
    assert_eq!((slow[0].0, slow[2].0), (0, 0), "nor does it before and after");
    assert!((2..=6).contains(&slow[1].0) && slow[1].1 < slow[0].1, "fewer to play again");
    let both = one.len().min(other.len());
    assert!(both > 1_300 && one[..both] == other[..both], "{both} steps the same");
}

/// What a pointer went in steps whose input came too late to count is given with the next one:
/// ruled and guessed none at those steps, never the one before again, so the way arrives whole
/// and nobody ever sees more of it than was made.
#[test]
fn a_way_that_came_too_late_arrives_whole_with_the_next() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let running = crowd();
    let (host, code) = Machine::seated(lookers(), &running, None);
    let mut machines = vec![host, Machine::seated(lookers(), &running, Some(&code)).0];
    until(&mut machines, "begun", |all| all.iter().all(|machine| machine.confirmed() > 0));
    let (mover, mut way, mut wrong) = (PlayerId(1), 0.0, 0);
    // The mover's line is long for a while, after a step with motion: what they give comes late.
    for (line, each, long) in [(40, 1, 1_500), (600, 8, 700), (40, 8, 1_500), (40, 0, 1_500)] {
        machines[1].session.net_condition(line, 0, 0.0, 3);
        let began = Instant::now();
        while began.elapsed() < Duration::from_millis(long) {
            let Machine { play, session } = &mut machines[1];
            let moved = if each > 0 && session.net_next_given() % each == 0 { 64.0 } else { 0.0 };
            way += moved;
            let devices = Devices { motion: Motion([0.0, 0.0, moved, 0.0]), ..Devices::default() };
            play.input(session, devices, (320, 180));
            frame(&mut machines);
            let seen = [&machines[0], &machines[1]].map(|machine| turned(&machine.session, mover));
            assert!(seen.iter().all(|seen| *seen <= way), "{seen:?} of {way}, a line of {line} ms");
        }
        // The other player's hands are at rest, so what this machine had wrong is its own late input.
        let counted = machines[1].session.net_report().unwrap().counters.wrong;
        println!("a line of {line} ms: {} of its inputs came too late to count", counted - wrong);
        assert!(line == 40 || counted > wrong, "some came too late");
        wrong = counted;
    }
    assert_eq!([0, 1].map(|at| turned(&machines[at].session, mover)), [way; 2]);
    agree(&machines);
}

/// The way to a button is no look: what a pointer went before the game began, while a room under
/// way was taken in, and while a scene loaded is let go, and what it goes after is whole.
#[test]
fn what_is_moved_while_no_step_is_given_is_let_go() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let running = crowd();
    // Moves the pointer of one 64 pixels a frame: how much of it counts.
    let moves = |machines: &mut Vec<Machine>, mover: usize, done: &dyn Fn(&[Machine]) -> bool| {
        let (began, mut way) = (Instant::now(), 0.0);
        while !done(machines) {
            assert!(began.elapsed() < Duration::from_secs(20), "never done");
            let Machine { play, session } = &mut machines[mover];
            way += if session.net_begins() { 0.0 } else { 64.0 };
            let devices = Devices { motion: Motion([0.0, 0.0, 64.0, 0.0]), ..Devices::default() };
            play.input(session, devices, (320, 180));
            frame(machines);
        }
        way
    };
    let rests = |machines: &mut Vec<Machine>, mover: usize, way: f32| {
        let Machine { play, session } = &mut machines[mover];
        play.input(session, Devices::default(), (320, 180));
        let to = machines[mover].confirmed() + 30;
        until(machines, "at rest", |all| all.iter().all(|machine| machine.confirmed() > to));
        let player = machines[mover].session.shown_player();
        let seen: Vec<f32> = machines.iter().map(|machine| turned(&machine.session, player)).collect();
        assert!(way > 0.0 && seen.iter().all(|seen| *seen == way), "{seen:?} of {way}");
    };

    // The first waits half a second for the second, whose coming begins the game.
    let (host, code) = Machine::seated(lookers(), &running, None);
    let mut machines = vec![host];
    let began = Instant::now();
    let waited = moves(&mut machines, 0, &|_| began.elapsed() > Duration::from_millis(500));
    assert_eq!(waited, 0.0, "nothing begun");
    machines.push(Machine::seated(lookers(), &running, Some(&code)).0);
    let mut way = moves(&mut machines, 0, &|all| all[0].confirmed() > 60);
    rests(&mut machines, 0, way);
    // A scene loads for half a second: what was moved meanwhile comes with the first frame after.
    std::thread::sleep(Duration::from_millis(500));
    let to = machines[0].confirmed() + 60;
    way += moves(&mut machines, 0, &|all| all[0].confirmed() > to) - 64.0;
    rests(&mut machines, 0, way);

    // One lands in a game under way, by the moment another sends.
    let alone = TWO.replace("[net]\n", "[net]\nbegin_with = 1\n");
    let (host, code) = Machine::seated(lookers_of(&alone), &running, None);
    let mut machines = vec![host];
    until(&mut machines, "past the inputs", |all| all[0].confirmed() > super::clock::CAP + 30);
    machines.push(Machine::seated(lookers_of(&alone), &running, Some(&code)).0);
    let to = machines[0].confirmed() + 90;
    let way = moves(&mut machines, 1, &|all| all[1].confirmed() > to);
    assert!(machines[1].session.net.as_ref().unwrap().joined.is_some(), "by the moment");
    rests(&mut machines, 1, way);
    agree(&machines);
}
