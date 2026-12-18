//! Playing a session in real time: the keyboard and the pointer as the players' input and
//! the fixed steps
//! that the clock has made due. `frost dev` and the player both run their frames through
//! this, so a game plays the same in either.

use std::path::Path;
use std::time::Instant;

use frost_core::{ActionId, PlayerId};
use frost_platform::{Binding, Bindings, Devices, Key, Motion, Pad, Pointer, Relative, Stick, MOST_FINGERS};

use crate::error::RemoteError;
use crate::project::KeyBinding;
use crate::session::Session;

/// One player's share of the keyboard: the player, the keys, and the value each bound
/// action last had.
type Keyboard = (PlayerId, Bindings, Vec<(ActionId, f32)>);

/// One of the touch controls the player draws over the game ([`Play::controls`]). Where
/// and how large it is drawn is the renderer's to say, from the screen's size in points
/// and its safe area; this is what it is and where it takes a finger.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    /// Where a finger takes it: `[x, y, w, h]` in the units of a finger's place (-1 to 1
    /// across and up the frame).
    pub region: [f32; 4],
    /// A button and what it says, or a stick.
    pub kind: ControlKind,
    /// A finger holds it now.
    pub pressed: bool,
    /// Made from the game's actions, not written by it.
    pub made: bool,
}

/// What a [`Control`] is.
#[derive(Clone, Debug, PartialEq)]
pub enum ControlKind {
    /// A button, with what it says: the slot's `label`, or its press's action's name.
    Button(String),
    /// A stick: where the thumb came down while one holds it, in the units of a finger's
    /// place, and its way from there, held inside a circle of 1.
    Stick {
        /// Where the thumb came down, while one holds it.
        from: Option<(f32, f32)>,
        /// Its way from there.
        way: (f32, f32),
    },
}

impl Control {
    /// The control as the renderer draws it.
    #[cfg(feature = "render")]
    pub(crate) fn drawn(&self) -> frost_render::Control {
        let kind = match &self.kind {
            ControlKind::Button(words) => frost_render::ControlKind::Button(words.clone()),
            ControlKind::Stick { from, way } => frost_render::ControlKind::Stick { from: *from, way: *way },
        };
        frost_render::Control { region: self.region, kind, pressed: self.pressed, made: self.made }
    }
}

impl Slot {
    /// Whether the slot is there in `session` now, as its node says.
    fn there_in(&self, session: &Session) -> bool {
        self.while_node.as_ref().is_none_or(|(node, shown)| node_shown(session, node) == *shown)
            && (!self.while_menu || touch::menu_shown(session))
    }

    fn holds(&self, (x, y): (f32, f32)) -> bool {
        let [left, bottom, w, h] = self.region;
        x >= left && x <= left + w && y >= bottom && y <= bottom + h
    }
}

/// The real-time side of a running game. A frame is, in order: [`Play::input`],
/// whatever the program does between frames, [`Play::simulate`], and
/// [`Session::present`].
pub struct Play {
    /// The keys of each player that has any, and what the keyboard last gave each bound
    /// action. The keyboard writes an action only when that changes, so a value a
    /// protocol client set stays until a key is touched.
    players: Vec<Keyboard>,
    /// Previous physical input, used only to record device changes for binding labels.
    previous: Devices,
    /// The keys and fingers given since the step the game was at then: a frame may run no
    /// step (the display refreshes faster than the game steps), and what was pressed in it
    /// stays pressed until a step has read it, so a tap that came and went is not lost.
    /// The session's own count says whether a step ran, whoever asked for it.
    unstepped: (u64, Devices),
    /// The player and the two actions that are told where the pointer is, and where it
    /// last was. As with keys, the actions are written only when the pointer moves.
    pointer: Option<(PlayerId, [ActionId; 2], Option<Pointer>)>,
    /// The finger slots, in the order a finger looks for a free one.
    slots: Vec<Slot>,
    /// When the frame before this one was simulated.
    last: Instant,
    /// Real time that has passed and has not been simulated yet, in seconds.
    owed: f64,
    /// A script failed while stepping. Time stands still until [`Play::resume`].
    paused: bool,
    /// Raised when a change is ready to be taken in: the frame's steps stop at the next
    /// ([`Play::stop_when`]).
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// Whether "Running slow" is written over the picture ([`Play::tell_slow`]).
    tells_slow: bool,
    /// Steps owed so far while playing with peers: one in ten may go by.
    #[cfg_attr(not(feature = "net"), allow(dead_code))]
    turns: u64,
    /// How the pointer moved and the wheel turned since the last step, in the frame's units
    /// (`play/motion.rs`): the next step's, then none.
    motion: Motion,
    /// Whether the pointer's player's capture was last written as granted.
    captured: Option<bool>,
    /// A finger has touched the screen since the game started: the made touch controls
    /// are drawn from then on.
    touched: bool,
    /// The finger the pointer follows in place of the system's, and the step its press is
    /// lifted for as it passes to it or back (`Play::point`, `play/touch.rs`).
    pointing: (Option<u64>, Option<u64>),
    /// Each step plays the project's recorded input, not the live input
    /// ([`Play::replay_recording`]).
    recorded: bool,
    /// The keys the project binds to an action (`play/loose.rs`).
    #[cfg(feature = "protocol")]
    bound: Vec<Key>,
}

/// The keys one line of the project binds. A name that is not a key is an error that
/// carries the project file and the line.
pub(crate) fn binding(project: &Path, bound: &KeyBinding) -> Result<Binding, RemoteError> {
    let key = |name: &str| {
        Key::named(name).map_err(|error| RemoteError::Key {
            path: project.to_owned(),
            line: bound.line,
            error,
        })
    };
    Ok(match (&bound.negative, Stick::named(&bound.positive), Relative::named(&bound.positive)) {
        (Some(negative), ..) => Binding::Axis { negative: key(negative)?, positive: key(&bound.positive)? },
        (None, Some(stick), _) => Binding::Stick(stick),
        (None, None, Some(relative)) => Binding::Relative(relative),
        (None, None, None) => Binding::Button(key(&bound.positive)?),
    })
}

impl Play {
    /// Reads the keys the session's project binds. A name that is not a key is an error
    /// that carries the project file and the line.
    pub fn new(session: &Session) -> Result<Self, RemoteError> {
        let mut players: Vec<Keyboard> = Vec::new();
        for bound in session.keys() {
            let binding = binding(session.path(), bound)?;
            let action =
                session.action(&bound.action).expect("a project that binds an undeclared action is refused");
            let player = PlayerId(bound.player);
            let at = players.iter().position(|(known, _, _)| *known == player).unwrap_or_else(|| {
                players.push((player, Bindings::new(), Vec::new()));
                players.len() - 1
            });
            players[at].1.bind(action, binding);
        }
        for (_, bindings, held) in &mut players {
            *held = bindings.values(Devices::default().keys, Pad::REST, Motion::NONE).collect();
        }
        let pointer = session.pointer().map(|bound| {
            let action = |name| {
                session.action(name).expect("a project that points at an undeclared action is refused")
            };
            (PlayerId(bound.player), [action(&bound.x), action(&bound.y)], None)
        });
        let slots = session
            .fingers()
            .iter()
            .map(|slot| {
                let action = |name| {
                    session
                        .action(name)
                        .expect("a project whose finger slot names an undeclared action is refused")
                };
                let place = [&slot.x, &slot.y].map(|name| name.as_deref().map(action));
                let press = slot.press.as_deref().map(action);
                let named = slot.press.clone().or_else(|| slot.x.clone()).unwrap_or_default();
                Slot {
                    player: PlayerId(slot.player),
                    actions: (place, press),
                    region: slot.region,
                    stick: slot.stick,
                    look: slot.look,
                    shown: slot.shown,
                    label: slot.label.clone().unwrap_or(named),
                    while_node: slot.while_node.clone(),
                    there: slot.while_node.is_none(),
                    generated: slot.generated,
                    corner: slot.corner,
                    while_menu: slot.while_menu,
                    holder: None,
                    origin: None,
                    place: None,
                    finger: None,
                    pressed: false,
                }
            })
            .collect();
        Ok(Self {
            players,
            previous: Devices::default(),
            unstepped: (0, Devices::default()),
            pointer,
            slots,
            last: Instant::now(),
            owed: 0.0,
            paused: false,
            stop: None,
            tells_slow: false,
            turns: 0,
            motion: Motion::NONE,
            captured: None,
            touched: false,
            pointing: (None, None),
            recorded: false,
            #[cfg(feature = "protocol")]
            bound: loose::bound(session)?,
        })
    }

    /// Plays the project's recorded input from now on, step by step in real time, in place
    /// of the live input: a window that shows the game as `frost bench` plays it, so the
    /// two measure the same thing (`frost dev --replay`).
    pub fn replay_recording(&mut self) {
        self.recorded = true;
    }

    /// Starts the clock: call it when the first frame is about to run, so the time spent
    /// loading is not played back.
    pub fn start(&mut self) {
        self.last = Instant::now();
        self.owed = 0.0;
    }

    /// Gives each player the values of that player's keys and buttons that are down now
    /// and of the gamepad with the player's number,
    /// and the pointer's player where the pointer is: x from -1 at the left edge to 1 at
    /// the right, y from -1 at the bottom to 1 at the top. `area` is the drawing area's
    /// size in pixels: the frame is in its middle at its own shape, and a pointer beside
    /// the frame is at the frame's nearest edge.
    pub fn input(&mut self, session: &mut Session, devices: Devices, area: (u32, u32)) {
        let _span = frost_profile::span("input");
        let (at, kept) = self.unstepped;
        let kept = if at == session.steps() { kept } else { Devices::default() };
        let devices = Devices {
            keys: devices.keys.with(kept.keys),
            fingers: devices.fingers.with(kept.fingers),
            ..devices
        };
        self.unstepped = (session.steps(), devices);
        self.arrange(session);
        self.fingers(session, devices, area);
        // The first finger is the pointer with "MouseLeft", unless a made control holds it,
        // or it holds a slot and another finger pressed where none is (`Play::point`).
        let first = devices.fingers.iter().next().map(|finger| finger.id);
        let on_a_slot =
            first.is_some_and(|id| self.slots.iter().any(|s| s.generated && s.holder == Some(id)));
        let mut keys = devices.keys;
        if let (true, Ok(left)) = (on_a_slot, Key::named("MouseLeft")) {
            keys.set(left, false);
        }
        let pointer = match self.point(session.steps(), devices, &mut keys) {
            Some(pointer) => pointer,
            None => devices.pointer.filter(|_| !on_a_slot),
        };
        if let (Some((player, [x, y], last)), Some(now)) = (&mut self.pointer, pointer) {
            let (now, safe) = now.in_safe(area, session.fit_insets());
            let now = now.in_frame(safe, session.frame_size());
            if *last != Some(now) {
                *last = Some(now);
                session.set_input_device(*player, false);
                session.set_input(*player, *x, (now.x * 2.0 - 1.0).clamp(-1.0, 1.0));
                session.set_input(*player, *y, (1.0 - now.y * 2.0).clamp(-1.0, 1.0));
            }
        }
        self.take_motion(session, devices, area);
        self.looked(session.frame_size());
        let motion = self.motion;
        for (player, bindings, held) in &mut self.players {
            // A player's pad is the one with the player's number.
            let pad = devices.pads.get(usize::from(player.0)).copied().unwrap_or(Pad::REST);
            let old_pad = self.previous.pads.get(usize::from(player.0)).copied().unwrap_or(Pad::REST);
            // A pad that came to the player's seat or went from it is said to the game.
            if pad.there() != old_pad.there() {
                session.pad_said(*player, pad.there());
            }
            let used = |now: (frost_core::ActionId, f32), old: (frost_core::ActionId, f32)| {
                now.1 != 0.0 && now.1 != old.1
            };
            if bindings
                .values(keys, Pad::REST, motion)
                .zip(bindings.values(self.previous.keys, Pad::REST, Motion::NONE))
                .any(|(now, old)| used(now, old))
            {
                session.set_input_device(*player, false);
            }
            if bindings
                .values(frost_platform::Keys::none(), pad, Motion::NONE)
                .zip(bindings.values(frost_platform::Keys::none(), old_pad, Motion::NONE))
                .any(|(now, old)| used(now, old))
            {
                session.set_input_device(*player, true);
            }
            for (held, (action, value)) in held.iter_mut().zip(bindings.values(keys, pad, motion)) {
                if held.1 != value {
                    held.1 = value;
                    session.set_input(*player, action, value);
                }
            }
        }
        #[cfg(feature = "protocol")]
        self.tell_loose(session, keys);
        self.previous = Devices { keys, ..devices };
    }

    /// The fingers on the screen into the game's finger slots. A finger's place is in the
    /// game's frame, as the pointer's is: -1 to 1 across and up, and a finger over the
    /// bars beside the frame at the frame's nearest edge. A finger that comes down takes
    /// the first free slot, in the project's order, whose region holds that place, and
    /// keeps it until it lifts, wherever it goes; a finger in no free slot's region is no
    /// slot's. A slot's actions are written only when they change, as keys' are.
    fn fingers(&mut self, session: &mut Session, devices: Devices, area: (u32, u32)) {
        if self.slots.is_empty() {
            return;
        }
        let frame = session.frame_size();
        let mut down = [None; MOST_FINGERS];
        for (place, finger) in down.iter_mut().zip(devices.fingers.iter()) {
            let (at, safe) = finger.at.in_safe(area, session.fit_insets());
            let at = at.in_frame(safe, frame);
            *place =
                Some((finger.id, ((at.x * 2.0 - 1.0).clamp(-1.0, 1.0), (1.0 - at.y * 2.0).clamp(-1.0, 1.0))));
        }
        self.touched |= down.iter().any(Option::is_some);
        let place_of = |id: u64| down.iter().flatten().find(|(held, _)| *held == id).map(|(_, place)| *place);
        for slot in &mut self.slots {
            // A slot that is not there now (its node says so) lets its finger go.
            slot.there = slot.there_in(session);
            if slot.holder.is_some_and(|id| place_of(id).is_none()) || !slot.there {
                slot.holder = None;
            }
        }
        for (id, place) in down.iter().flatten() {
            if self.slots.iter().any(|slot| slot.holder == Some(*id)) {
                continue;
            }
            // A made slot leaves a finger on a shown interface node to the pointer, and a
            // written slot one on a shown button, in a game that has a pointer; in one with
            // none the slot is the only way the finger reaches the game.
            let any = |made: bool| self.slots.iter().any(|slot| slot.generated == made);
            let pointed = self.pointer.is_some();
            let on_a_node = pointed && any(true) && on_node(session, *place, false);
            let on_button = pointed && any(false) && on_node(session, *place, true);
            if let Some(slot) = self.slots.iter_mut().find(|slot| {
                let left = if slot.generated { on_a_node } else { on_button };
                slot.there && slot.holder.is_none() && slot.holds(*place) && !left
            }) {
                session.set_input_device(slot.player, false);
                slot.holder = Some(*id);
                slot.origin = Some(*place);
            }
        }
        // A stick's reach is in the frame's heights; a finger's place is 2 across the width
        // and 2 up the height, so its way is measured in the picture's proportions.
        let aspect = frame.0 as f32 / frame.1.max(1) as f32;
        for slot in &mut self.slots {
            let finger = slot.holder.and_then(place_of);
            slot.finger = finger;
            let ([x, y], press) = slot.actions;
            let now = match (finger, slot.stick, slot.origin) {
                (Some((across, up)), Some(reach), Some((from_x, from_y))) => {
                    let way = ((across - from_x) * aspect / 2.0 / reach, (up - from_y) / 2.0 / reach);
                    let length = (way.0 * way.0 + way.1 * way.1).sqrt();
                    let fit = if length > 1.0 { 1.0 / length } else { 1.0 };
                    Some((way.0 * fit, way.1 * fit))
                }
                (place, _, _) => place,
            };
            // A made stick may have one way only: a paddle's.
            let ways = [x, y];
            if let Some((across, up)) = now.filter(|_| x.is_some() || y.is_some()) {
                if slot.place != Some((across, up)) {
                    slot.place = Some((across, up));
                    for (action, value) in ways.iter().zip([across, up]) {
                        if let Some(action) = action {
                            session.set_input(slot.player, *action, value);
                        }
                    }
                }
            }
            // A stick let go is at rest; a place stays where the finger left it.
            if let (None, Some(_)) = (now, slot.stick) {
                if slot.place.take().is_some() {
                    for action in ways.iter().flatten() {
                        session.set_input(slot.player, *action, 0.0);
                    }
                }
            }
            if slot.pressed != now.is_some() {
                slot.pressed = now.is_some();
                if let Some(press) = press {
                    session.set_input(slot.player, press, if slot.pressed { 1.0 } else { 0.0 });
                }
            }
            if now.is_none() {
                slot.origin = None;
            }
        }
    }

    /// Runs one fixed step now, on the input last given ([`Play::input`]), whatever the
    /// clock says: how a host that drives the clock asks for each step. The motion owed
    /// is spent with it, as the clock's step spends it. A failed step is returned.
    pub fn step(&mut self, session: &mut Session) -> Result<(), RemoteError> {
        session.step()?;
        self.spend_motion(session);
        Ok(())
    }

    /// Writes "Running slow" over the picture while catch-up time is discarded: for the
    /// person who makes the game (`frost dev`). A player of it is not told, and time is
    /// discarded there the same way.
    pub fn tell_slow(&mut self) {
        self.tells_slow = true;
    }

    /// Lets time move again, after a reload or a restart that worked.
    pub fn resume(&mut self) {
        self.paused = false;
    }

    /// Whether a failed script has stopped time.
    pub fn paused(&self) -> bool {
        self.paused
    }
}

impl Session {
    /// Records whether a player's last-used device was a pad, for script key labels.
    pub fn set_input_device(&mut self, player: PlayerId, pad: bool) {
        self.game.input.set_pad(player, pad);
    }

    /// Records whether the device holds a player's pointer captured, as recorded input.
    pub fn set_input_captured(&mut self, player: PlayerId, captured: bool) {
        self.game.input.set_captured(player, captured);
    }

    /// Whether the game asked for a player's pointer to be captured (`input.capture`).
    pub fn capture_asked(&self, player: PlayerId) -> bool {
        self.game.world.captures(player)
    }
}

mod clock;
#[cfg(feature = "protocol")]
mod loose;
mod motion;
mod touch;
use touch::{node_shown, on_node, Slot};

#[cfg(test)]
impl Play {
    /// A frame of the real loop as the tests play one: the devices given, then a step, so
    /// what was pressed in it is read and a release in the next frame shows at once.
    pub(crate) fn frame(&mut self, session: &mut Session, devices: Devices, area: (u32, u32)) {
        self.input(session, devices, area);
        self.step(session).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use frost_platform::Keys;

    use super::*;

    #[test]
    fn device_hint_changes_on_use_but_not_on_release_or_held_input() {
        let mut session = Session::from_files(Path::new("game.toml"), [
            ("game.toml".into(), "scene = 'scene.toml'\n[input]\nactions = ['use']\n[input.keys]\nuse = ['Space', 'PadA']\n".into()),
            ("scene.toml".into(), String::new()),
        ]).unwrap();
        let mut play = Play::new(&session).unwrap();
        let mut devices = Devices::default();
        devices.pads[0] = Pad::standard(1, [0.0; 4]);
        play.frame(&mut session, devices, (320, 180));
        assert!(session.game.input.uses_pad(PlayerId(0)));
        devices.keys.set(Key::named("Space").unwrap(), true);
        play.frame(&mut session, devices, (320, 180));
        assert!(!session.game.input.uses_pad(PlayerId(0)), "a held pad does not steal focus");
        devices.pads[0] = Pad::REST;
        play.frame(&mut session, devices, (320, 180));
        assert!(!session.game.input.uses_pad(PlayerId(0)), "releasing a pad is not using it");
        devices.pads[0] = Pad::standard(1, [0.0; 4]);
        play.frame(&mut session, devices, (320, 180));
        assert!(session.game.input.uses_pad(PlayerId(0)));
    }

    #[test]
    fn the_fixture_s_keys_drive_player_0_and_leave_protocol_input_alone() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d/game.toml");
        let mut session = Session::load(&fixture).unwrap();
        let mut play = Play::new(&session).unwrap();
        let (move_x, jump) = (session.action("move_x").unwrap(), session.action("jump").unwrap());
        let held = |play: &Play| {
            assert_eq!(play.players[0].0, PlayerId(0));
            let mut held = play.players[0].2.clone();
            held.sort_by_key(|(action, _)| *action);
            held
        };

        let mut keys = Keys::none();
        keys.set(Key::named("D").unwrap(), true);
        keys.set(Key::named("Space").unwrap(), true);
        play.frame(&mut session, Devices { keys, ..Devices::default() }, (320, 180));
        assert_eq!(held(&play), [(move_x, 1.0), (jump, 1.0)]);
        keys.set(Key::named("A").unwrap(), true);
        keys.set(Key::named("Space").unwrap(), false);
        play.frame(&mut session, Devices { keys, ..Devices::default() }, (320, 180));
        assert_eq!(held(&play), [(move_x, 0.0), (jump, 0.0)], "both directions cancel");

        // A value set some other way stays until a key that drives the action changes.
        session.set_input(PlayerId(0), jump, 1.0);
        play.frame(&mut session, Devices { keys, ..Devices::default() }, (320, 180));
        assert_eq!(held(&play), [(move_x, 0.0), (jump, 0.0)], "the keyboard did not write again");
    }

    #[test]
    fn two_players_share_the_keyboard() {
        let project = "scene = \"s.toml\"\nscripts = [\"read.luau\"]\n[components]\nSeen = { p0 = 0.0, p1 = 0.0 }\n[input]\nactions = [\"move\"]\nplayers = 2\n[input.keys]\nmove = [{ negative = \"S\", positive = \"W\" }, { player = 1, negative = \"Down\", positive = \"Up\" }]\n";
        let script = "function step(dt)\n  local e = find(\"seen\")\n  set(e, \"Seen\", \"p0\", input.get(\"move\"))\n  set(e, \"Seen\", \"p1\", input.get(\"move\", 1))\nend";
        let files = [
            ("g.toml".to_owned(), project.to_owned()),
            ("s.toml".to_owned(), "[seen]\nSeen = {}\n".to_owned()),
            ("read.luau".to_owned(), script.to_owned()),
        ];
        let mut session = Session::from_files(Path::new("g.toml"), files).unwrap();
        let mut play = Play::new(&session).unwrap();
        let mut keys = Keys::none();
        keys.set(Key::named("W").unwrap(), true);
        keys.set(Key::named("Down").unwrap(), true);
        play.frame(&mut session, Devices { keys, ..Devices::default() }, (320, 180));
        session.step().unwrap();
        let world = session.world();
        let (seen, entity) = (world.component("Seen").unwrap(), world.living().next().unwrap());
        assert_eq!(world.get(entity, seen, "p0"), Ok(frost_core::Value::F32(1.0)));
        assert_eq!(world.get(entity, seen, "p1"), Ok(frost_core::Value::F32(-1.0)));
    }

    /// A session whose project declares `fingers` (TOML for the list) over six actions:
    /// move_x, move_y, move, aim_x, aim_y, aim.
    fn with_fingers(fingers: &str) -> (Session, Play, [ActionId; 6]) {
        let project = format!(
            "scene = \"s.toml\"\n[input]\nactions = [\"move_x\", \"move_y\", \"move\", \"aim_x\", \"aim_y\", \"aim\"]\nfingers = {fingers}\n"
        );
        let files = [("g.toml".to_owned(), project), ("s.toml".to_owned(), String::new())];
        let session = Session::from_files(Path::new("g.toml"), files).unwrap();
        let play = Play::new(&session).unwrap();
        let actions =
            ["move_x", "move_y", "move", "aim_x", "aim_y", "aim"].map(|name| session.action(name).unwrap());
        (session, play, actions)
    }
    const HALVES: &str = "[{ region = { x = -1, y = -1, w = 1, h = 2 }, x = \"move_x\", y = \"move_y\", press = \"move\" }, { region = { x = 0, y = -1, w = 1, h = 2 }, x = \"aim_x\", y = \"aim_y\", press = \"aim\" }]";

    fn read(session: &Session, actions: [ActionId; 6]) -> [f32; 6] {
        actions.map(|action| session.game.input.get(PlayerId(0), action))
    }

    #[test]
    fn a_finger_takes_the_slot_whose_region_it_comes_down_in_and_keeps_it() {
        let (mut session, mut play, actions) = with_fingers(HALVES);
        let mut devices = Devices::default();
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session, actions), [0.0; 6], "no finger, nothing written");
        // A thumb on the left half, another on the right: each slot its own, y up.
        devices.fingers.down(3, Pointer { x: 0.25, y: 0.5 });
        devices.fingers.down(8, Pointer { x: 0.75, y: 0.25 });
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session, actions), [-0.5, 0.0, 1.0, 0.5, 0.5, 1.0]);
        // The left thumb slides over to the right half: it keeps its slot.
        devices.fingers.down(3, Pointer { x: 0.625, y: 0.5 });
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session, actions), [0.25, 0.0, 1.0, 0.5, 0.5, 1.0]);
        // It lifts: the press goes, the place stays where it was, as the pointer's does.
        devices.fingers.up(3);
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session, actions), [0.25, 0.0, 0.0, 0.5, 0.5, 1.0]);
        // A new finger on the right half: the right slot is taken, the left one's region
        // does not hold it, so it is no slot's.
        devices.fingers.down(4, Pointer { x: 0.9, y: 0.5 });
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session, actions), [0.25, 0.0, 0.0, 0.5, 0.5, 1.0]);
        // The right thumb lifts and comes down again: a new touch takes the free slot.
        devices.fingers.up(8);
        devices.fingers.up(4);
        play.frame(&mut session, devices, (320, 180));
        devices.fingers.down(5, Pointer { x: 0.875, y: 0.75 });
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session, actions), [0.25, 0.0, 0.0, 0.75, -0.5, 1.0]);
    }

    #[test]
    fn overlapping_regions_go_to_the_first_free_slot_in_order() {
        // The first slot is the whole frame, the second the right half.
        let (mut session, mut play, actions) = with_fingers("[{ region = { x = -1, y = -1, w = 2, h = 2 }, x = \"move_x\", y = \"move_y\", press = \"move\" }, { region = { x = 0, y = -1, w = 1, h = 2 }, x = \"aim_x\", y = \"aim_y\", press = \"aim\" }]");
        let mut devices = Devices::default();
        devices.fingers.down(1, Pointer { x: 0.75, y: 0.5 });
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(
            read(&session, actions),
            [0.5, 0.0, 1.0, 0.0, 0.0, 0.0],
            "the first slot, though both hold it"
        );
        devices.fingers.down(2, Pointer { x: 0.75, y: 0.5 });
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(
            read(&session, actions),
            [0.5, 0.0, 1.0, 0.5, 0.0, 1.0],
            "the second finger, the next free one"
        );
    }

    #[test]
    fn a_finger_on_the_bars_is_at_the_frames_edge_and_takes_a_slot_there() {
        // A window twice as wide as the frame: the frame is its middle half, with bars
        // either side, where a thumb on a phone rests.
        let (mut session, mut play, actions) = with_fingers(HALVES);
        let mut devices = Devices::default();
        devices.fingers.down(1, Pointer { x: 0.05, y: 0.5 });
        devices.fingers.down(2, Pointer { x: 0.98, y: 0.1 });
        play.frame(&mut session, devices, (1280, 360));
        assert_eq!(read(&session, actions), [-1.0, 0.0, 1.0, 1.0, 0.8, 1.0]);
    }

    #[test]
    fn a_finger_no_region_holds_is_no_slots() {
        let (mut session, mut play, actions) = with_fingers("[{ region = { x = -1, y = -1, w = 0.5, h = 0.5 }, x = \"move_x\", y = \"move_y\", press = \"move\" }]");
        let mut devices = Devices::default();
        devices.fingers.down(1, Pointer { x: 0.5, y: 0.5 });
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session, actions), [0.0; 6]);
        devices.fingers.down(2, Pointer { x: 0.125, y: 0.875 });
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session, actions)[..3], [-0.75, -0.75, 1.0], "the corner the region holds");
    }

    #[test]
    fn a_stick_is_the_thumbs_way_from_where_it_came_down_and_rests_when_it_lifts() {
        // A stick on the left half reaching a quarter of the frame's height (45 of 180
        // pixels), and a button on the right half.
        let (mut session, mut play, actions) = with_fingers("[{ region = { x = -1, y = -1, w = 1, h = 2 }, x = \"move_x\", y = \"move_y\", press = \"move\", stick = 0.25, shown = true }, { region = { x = 0, y = -1, w = 1, h = 2 }, press = \"aim\", shown = true }]");
        let mut devices = Devices::default();
        devices.fingers.down(1, Pointer { x: 0.25, y: 0.5 });
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session, actions), [0.0, 0.0, 1.0, 0.0, 0.0, 0.0], "down: the stick's middle");
        // 22.5 pixels right (half its reach) and 45 up (all of it): pushed past the circle,
        // so held on it.
        devices.fingers.down(1, Pointer { x: 0.25 + 22.5 / 320.0, y: 0.25 });
        play.frame(&mut session, devices, (320, 180));
        let [x, y, press, ..] = read(&session, actions);
        let length = (x * x + y * y).sqrt();
        assert!((length - 1.0).abs() < 1e-5 && (x / y - 0.5).abs() < 1e-5 && press == 1.0, "{x} {y}");
        // A thumb on the button: its press, no place.
        devices.fingers.down(2, Pointer { x: 0.75, y: 0.5 });
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session, actions)[3..], [0.0, 0.0, 1.0]);
        // Both shown: the stick from where the thumb came down, pushed all the way, and
        // the button, named by its action, pressed.
        let shown = play.controls(&session);
        assert_eq!(shown.len(), 2);
        let ControlKind::Stick { from, way } = shown[0].kind else { panic!("{:?}", shown[0]) };
        assert_eq!(from, Some((-0.5, 0.0)), "the stick from where the thumb came down");
        assert!(((way.0 * way.0 + way.1 * way.1).sqrt() - 1.0).abs() < 1e-5, "{way:?}");
        let button = Control {
            region: [0.0, -1.0, 1.0, 2.0],
            kind: ControlKind::Button("aim".into()),
            pressed: true,
            made: false,
        };
        assert_eq!(shown[1], button);
        // The stick lets go: at rest, no press.
        devices.fingers.up(1);
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session, actions)[..3], [0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_game_played_by_touch_replays_from_its_recording_with_no_fingers() {
        // A stick and a button drive a thing; the session's recording, put in the project
        // file, plays the same steps to the same checksum with no fingers and no overlay:
        // the slots' values are the input, the drawn controls are not.
        let project = |recording: &str| {
            format!("scene = \"s.toml\"\nscripts = [\"walk.luau\"]\n[components]\nSeen = {{ x = 0.0, y = 0.0, n = 0.0 }}\n[input]\nactions = [\"move_x\", \"move_y\", \"move\", \"jump\"]\nfingers = [{{ region = {{ x = -1, y = -1, w = 1, h = 2 }}, x = \"move_x\", y = \"move_y\", press = \"move\", stick = 0.2, shown = true }}, {{ region = {{ x = 0, y = -1, w = 1, h = 2 }}, press = \"jump\", shown = true }}]\n{recording}\n")
        };
        let script = "function step(dt)\n  local e = find(\"seen\")\n  set(e, \"Seen\", \"x\", get(e, \"Seen\", \"x\") + input.get(\"move_x\"))\n  set(e, \"Seen\", \"y\", get(e, \"Seen\", \"y\") + input.get(\"move_y\"))\n  set(e, \"Seen\", \"n\", get(e, \"Seen\", \"n\") + input.get(\"jump\"))\nend";
        let files = |recording: &str| {
            [
                ("g.toml".to_owned(), project(recording)),
                ("s.toml".to_owned(), "[seen]\nSeen = {}\n".to_owned()),
                ("walk.luau".to_owned(), script.to_owned()),
            ]
        };
        let mut touched = Session::from_files(Path::new("g.toml"), files("")).unwrap();
        let mut play = Play::new(&touched).unwrap();
        let mut devices = Devices::default();
        let thumbs = [(0.25, 0.5, None), (0.3, 0.4, Some(0.8)), (0.2, 0.55, Some(0.7)), (0.27, 0.5, None)];
        for (x, y, button) in thumbs {
            devices.fingers.down(1, Pointer { x, y });
            match button {
                Some(across) => devices.fingers.down(2, Pointer { x: across, y: 0.5 }),
                None => devices.fingers.up(2),
            }
            for _ in 0..5 {
                play.input(&mut touched, devices, (320, 180));
                touched.step().unwrap();
            }
        }
        devices.fingers.up(1);
        play.input(&mut touched, devices, (320, 180));
        touched.step().unwrap();
        assert!(!play.controls(&touched).is_empty());
        let mut replayed = Session::from_files(Path::new("g.toml"), files(&touched.recording())).unwrap();
        for _ in 0..touched.steps() {
            replayed.step_recorded().unwrap();
        }
        assert_eq!(replayed.checksum(), touched.checksum());
        let seen = |session: &Session| {
            let world = session.world();
            let (seen, entity) = (world.component("Seen").unwrap(), world.named("seen").unwrap());
            ["x", "y", "n"].map(|field| world.get(entity, seen, field).unwrap())
        };
        assert_eq!(seen(&replayed), seen(&touched));
        assert_ne!(seen(&touched)[0], frost_core::Value::F32(0.0), "the stick moved the thing");
    }

    #[test]
    fn a_slot_is_there_only_while_its_node_says_and_a_finger_on_it_then_presses_nothing() {
        // A button there only while the panel is not shown, and one only while it is.
        let project = "scene = \"s.toml\"\n[input]\nactions = [\"move\", \"aim\"]\nfingers = [{ region = { x = -1, y = -1, w = 1, h = 2 }, press = \"move\", shown = true, while_hidden = \"panel\" }, { region = { x = 0, y = -1, w = 1, h = 2 }, press = \"aim\", shown = true, label = \"GO\", while_shown = \"panel\" }]\n";
        let scene = "[panel]\nTransform = {}\nScreen = {}\nNode = { w = 100, h = 40 }\n";
        let files = [("g.toml".to_owned(), project.to_owned()), ("s.toml".to_owned(), scene.to_owned())];
        let mut session = Session::from_files(Path::new("g.toml"), files).unwrap();
        let mut play = Play::new(&session).unwrap();
        let [go, aim] = ["move", "aim"].map(|name| session.action(name).unwrap());
        let mut devices = Devices::default();
        devices.fingers.down(1, Pointer { x: 0.25, y: 0.5 });
        devices.fingers.down(2, Pointer { x: 0.75, y: 0.5 });
        play.frame(&mut session, devices, (320, 180));
        let held = |session: &Session| [go, aim].map(|action| session.game.input.get(PlayerId(0), action));
        assert_eq!(held(&session), [0.0, 1.0], "the panel is shown: only GO is there");
        let labels: Vec<_> = play.controls(&session).into_iter().map(|control| control.kind).collect();
        assert_eq!(labels, [ControlKind::Button("GO".into())]);
        // The panel is hidden: GO lets its finger go, and the other is there for a new one.
        let world = session.world_mut();
        let (panel, node) = (world.named("panel").unwrap(), world.component("Node").unwrap());
        world.set(panel, node, "shown", frost_core::Value::Bool(false)).unwrap();
        devices.fingers.up(1);
        devices.fingers.up(2);
        play.frame(&mut session, devices, (320, 180));
        devices.fingers.down(3, Pointer { x: 0.25, y: 0.5 });
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(held(&session), [1.0, 0.0]);
        assert_eq!(play.controls(&session).len(), 1);
    }

    #[test]
    fn a_slot_must_name_declared_actions_and_have_room() {
        let refused = |fingers: &str| {
            let project = format!(
                "scene = \"s.toml\"\n[input]\nactions = [\"x\", \"y\", \"p\"]\nfingers = {fingers}\n"
            );
            let files = [("g.toml".to_owned(), project), ("s.toml".to_owned(), String::new())];
            Session::from_files(Path::new("g.toml"), files)
                .err()
                .map(|error| error.to_string())
                .unwrap_or_default()
        };
        assert!(refused(
            "[{ region = { x = -1, y = -1, w = 2, h = 2 }, x = \"x\", y = \"y\", press = \"tap\" }]"
        )
        .contains("is \"tap\", which is not an action"));
        assert!(refused(
            "[{ region = { x = -1, y = -1, w = 0, h = 2 }, x = \"x\", y = \"y\", press = \"p\" }]"
        )
        .contains("has no room"));
        let nine = ["{ region = { x = -1, y = -1, w = 2, h = 2 }, x = \"x\", y = \"y\", press = \"p\" }"; 9]
            .join(", ");
        assert!(refused(&format!("[{nine}]")).contains("at most 8"));
        // A place needs both its parts; a stick needs a place and a reach above 0.
        let half = "[{ region = { x = -1, y = -1, w = 2, h = 2 }, x = \"x\", press = \"p\" }]";
        assert!(refused(half).contains("input.fingers[0]"), "{}", refused(half));
        let button_stick = "[{ region = { x = -1, y = -1, w = 2, h = 2 }, press = \"p\", stick = 0.2 }]";
        assert!(refused(button_stick).contains("input.fingers[0].stick"));
        let no_reach =
            "[{ region = { x = -1, y = -1, w = 2, h = 2 }, x = \"x\", y = \"y\", press = \"p\", stick = 0 }]";
        assert!(refused(no_reach).contains("input.fingers[0].stick"));
    }

    #[test]
    fn the_pointer_is_two_axes_and_its_buttons_are_keys() {
        let project = "scene = \"s.toml\"\n[input]\nactions = [\"aim_x\", \"aim_y\", \"fire\"]\npointer = { x = \"aim_x\", y = \"aim_y\" }\n[input.keys]\nfire = [\"Space\", \"MouseLeft\"]\n";
        let files = [("g.toml".to_owned(), project.to_owned()), ("s.toml".to_owned(), String::new())];
        let mut session = Session::from_files(Path::new("g.toml"), files).unwrap();
        let mut play = Play::new(&session).unwrap();
        let [x, y, fire] = ["aim_x", "aim_y", "fire"].map(|name| session.action(name).unwrap());
        let read = |session: &Session| [x, y, fire].map(|action| session.game.input.get(PlayerId(0), action));
        let mut devices = Devices::default();
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session), [0.0, 0.0, 0.0], "a pointer nobody has seen is not written");

        // A quarter of the way across and a quarter of the way down, the button held: a
        // finger on a touch screen arrives as exactly this.
        devices.pointer = Some(Pointer { x: 0.25, y: 0.25 });
        devices.keys.set(Key::named("MouseLeft").unwrap(), true);
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session), [-0.5, 0.5, 1.0], "y is up");
        devices.pointer = Some(Pointer { x: 1.5, y: 2.0 });
        devices.keys = Keys::none();
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session), [1.0, -1.0, 0.0], "outside the frame is its nearest edge");

        // A window twice as wide as the frame's shape: the frame is its middle half.
        devices.pointer = Some(Pointer { x: 0.375, y: 0.25 });
        play.frame(&mut session, devices, (1280, 360));
        assert_eq!(read(&session), [-0.5, 0.5, 0.0], "a quarter into the frame, not into the window");
        devices.pointer = Some(Pointer { x: 0.1, y: 0.5 });
        play.frame(&mut session, devices, (1280, 360));
        assert_eq!(read(&session), [-1.0, 0.0, 0.0], "over the bar is the frame's edge");
        devices.pointer = Some(Pointer { x: 1.5, y: 2.0 });
        play.frame(&mut session, devices, (320, 180));

        // A client that moved the pointer keeps its place until the real one moves.
        session.set_input(PlayerId(0), x, 0.125);
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session)[0], 0.125);
        devices.pointer = Some(Pointer { x: 0.5, y: 0.5 });
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session), [0.0, 0.0, 0.0]);
    }

    #[test]
    fn each_player_s_gamepad_is_the_one_with_the_player_s_number() {
        let project = "scene = \"s.toml\"\n[input]\nactions = [\"move\", \"jump\"]\nplayers = 2\n[input.keys]\nmove = [{ negative = \"A\", positive = \"D\" }, \"PadLeftX\", { player = 1, key = \"PadLeftX\" }]\njump = [\"PadA\", { player = 1, key = \"PadA\" }]\n";
        let files = [("g.toml".to_owned(), project.to_owned()), ("s.toml".to_owned(), String::new())];
        let mut session = Session::from_files(Path::new("g.toml"), files).unwrap();
        let mut play = Play::new(&session).unwrap();
        let (walk, jump) = (session.action("move").unwrap(), session.action("jump").unwrap());
        let read = |session: &Session, player| {
            [walk, jump].map(|action| session.game.input.get(PlayerId(player), action))
        };

        // Pad 0 pushes right; pad 1 pushes left and holds A; a third pad is nobody's.
        let mut devices = Devices::default();
        devices.pads[0] = Pad::standard(0, [1.0, 0.0, 0.0, 0.0]);
        devices.pads[1] = Pad::standard(1, [-1.0, 0.0, 0.0, 0.0]);
        devices.pads[2] = Pad::standard(1, [1.0, 0.0, 0.0, 0.0]);
        play.frame(&mut session, devices, (320, 180));
        assert_eq!((read(&session, 0), read(&session, 1)), ([1.0, 0.0], [-1.0, 1.0]));

        // The keyboard and the pad drive the one action together.
        devices.keys.set(Key::named("A").unwrap(), true);
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(read(&session, 0), [0.0, 0.0], "left on the keys cancels right on the stick");
        devices.pads = [Pad::REST; 4];
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(
            (read(&session, 0), read(&session, 1)),
            ([-1.0, 0.0], [0.0, 0.0]),
            "an unplugged pad lets go"
        );
    }

    #[test]
    fn a_key_name_that_is_not_a_key_is_reported_with_the_project_line() {
        let project =
            "scene = \"scene.toml\"\n[input]\nactions = [\"jump\"]\n[input.keys]\njump = \"Spacebar\"\n";
        let files = [("game.toml".to_owned(), project.to_owned()), ("scene.toml".to_owned(), String::new())];
        let session = Session::from_files(Path::new("game.toml"), files).unwrap();
        let error = Play::new(&session).err().unwrap();
        assert!(
            error.to_string().starts_with("game.toml line 5: E0602: \"Spacebar\" is not a key name."),
            "{error}"
        );
    }

    #[test]
    fn a_failing_script_stops_time_until_play_is_resumed() {
        let project = "scene = \"scene.toml\"\nscripts = [\"bad.luau\"]\n";
        let files = [
            ("game.toml".to_owned(), project.to_owned()),
            ("scene.toml".to_owned(), String::new()),
            ("bad.luau".to_owned(), "function step(dt) error(\"no\") end".to_owned()),
        ];
        let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
        let mut play = Play::new(&session).unwrap();
        play.owed = 0.055;
        let failure =
            play.simulate(&mut session, Instant::now()).expect("three steps were due and the first failed");
        assert!(failure.starts_with("E0302 bad.luau line 1"), "{failure}");
        assert!(play.paused());
        play.owed = 0.055;
        assert_eq!(
            play.simulate(&mut session, Instant::now()),
            None,
            "paused: nothing runs, nothing is said twice"
        );
        assert_eq!(session.steps(), 1);

        session.reload("bad.luau", "function step(dt) end").unwrap();
        play.resume();
        play.owed = 0.055;
        assert_eq!(play.simulate(&mut session, Instant::now()), None);
        assert_eq!(session.steps(), 4, "three more steps: a twentieth of a second at sixty a second");
    }

    #[test]
    fn a_change_taken_in_owes_no_time_and_the_next_frame_runs_one_step() {
        let files = [
            ("game.toml".to_owned(), "scene = \"scene.toml\"\n".to_owned()),
            ("scene.toml".to_owned(), String::new()),
        ];
        let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
        let mut play = Play::new(&session).unwrap();
        // A frame that a reload held up for half a second: four steps were owed.
        play.owed = 0.5;
        play.took_in();
        let now = play.last;
        assert_eq!(play.simulate(&mut session, now), None);
        assert_eq!(session.steps(), 1, "one step, with the new code, and then the picture");
        let now = play.last + std::time::Duration::from_millis(100);
        assert_eq!(play.simulate(&mut session, now), None);
        assert_eq!(session.steps(), 5, "and then time is owed as ever");
    }

    #[test]
    fn a_press_in_a_frame_that_runs_no_step_is_read_by_the_next_step() {
        let project =
            "scene = \"scene.toml\"\n[input]\nactions = [\"jump\"]\n[input.keys]\njump = \"Space\"\n";
        let files = [("game.toml".to_owned(), project.to_owned()), ("scene.toml".to_owned(), String::new())];
        let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
        let mut play = Play::new(&session).unwrap();
        let jump = session.action("jump").unwrap();
        let mut space = Keys::none();
        space.set(Key::named("Space").unwrap(), true);
        let pressed = Devices { keys: space, ..Devices::default() };
        // A frame with the key down that runs no step, then one with it up.
        play.input(&mut session, pressed, (320, 180));
        play.input(&mut session, Devices::default(), (320, 180));
        assert_eq!(session.input(PlayerId(0), jump), 1.0, "still pressed: no step has read it");
        play.step(&mut session).unwrap();
        play.input(&mut session, Devices::default(), (320, 180));
        assert_eq!(session.input(PlayerId(0), jump), 0.0, "let go once a step has read it");
    }

    #[test]
    fn the_clock_runs_at_the_session_s_rate_and_not_at_all_when_it_is_0() {
        let files = [
            ("game.toml".to_owned(), "scene = \"scene.toml\"\n".to_owned()),
            ("scene.toml".to_owned(), String::new()),
        ];
        let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
        let mut play = Play::new(&session).unwrap();
        // Exactly a tenth of a second, independent of when this thread is scheduled.
        let after = |play: &mut Play, session: &mut Session, rate: f32| {
            session.set_rate(rate);
            let before = session.steps();
            play.owed = 0.0;
            let now = play.last + std::time::Duration::from_millis(100);
            assert_eq!(play.simulate(session, now), None);
            session.steps() - before
        };
        assert_eq!(after(&mut play, &mut session, 1.0), 4, "normal speed is capped after a stall");
        assert_eq!(after(&mut play, &mut session, 0.5), 3);
        assert_eq!(after(&mut play, &mut session, 2.0), 4, "fast forward obeys the same cap");
        assert_eq!(after(&mut play, &mut session, 0.0), 0);
        assert_eq!(play.owed, 0.0, "a paused game owes nothing when it plays again");
        let paused_at = session.steps();
        session.step().unwrap();
        assert_eq!(session.steps(), paused_at + 1, "a paused game still steps when told to");
        for (asked, set) in [(-1.0, 0.0), (0.01, 0.1), (9.0, 4.0), (f32::NAN, 0.0)] {
            session.set_rate(asked);
            assert_eq!(session.rate(), set);
        }
    }
}
