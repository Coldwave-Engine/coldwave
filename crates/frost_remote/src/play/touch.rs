//! The touch controls as a running game has them: which are drawn now, and which part of
//! the screen an interface node keeps for the pointer.

use frost_core::{ActionId, PlayerId, World};
use frost_platform::{Devices, MOST_FINGERS};

use super::{Control, ControlKind, Play};
use crate::session::Session;

/// One finger slot as it plays: whose actions and which, where a finger takes it, the
/// finger that holds it, and what its actions were last given.
pub(super) struct Slot {
    pub(super) player: PlayerId,
    /// Its place across and up (none for a button), and its press (none for a stick
    /// that needs none).
    pub(super) actions: ([Option<ActionId>; 2], Option<ActionId>),
    /// `[x, y, w, h]` in the units of its place.
    pub(super) region: [f32; 4],
    /// A stick's reach, in the frame's heights: its place is then the finger's way from
    /// where it came down.
    pub(super) stick: Option<f32>,
    /// A look surface: its finger's way is the mouse's motion ([`Play::looked`]).
    pub(super) look: bool,
    /// Drawn over the game ([`Play::controls`]).
    pub(super) shown: bool,
    /// What a drawn button says.
    pub(super) label: String,
    /// There only while the node of this name is shown (`true`) or is not (`false`).
    pub(super) while_node: Option<(String, bool)>,
    /// There now: drawn and taking a finger ([`Play::input`] looks each frame).
    pub(super) there: bool,
    /// Made from the actions, not written: drawn once a finger has touched (from the
    /// start on a phone), and leaving a finger on a shown interface node to the pointer.
    pub(super) generated: bool,
    /// A made corner button, moved clear of what the screen shows ([`Play::arrange`]).
    pub(super) corner: bool,
    /// There only while a menu's button is shown.
    pub(super) while_menu: bool,
    pub(super) holder: Option<u64>,
    /// Where the finger came down, for a stick.
    pub(super) origin: Option<(f32, f32)>,
    /// What was last written of its place.
    pub(super) place: Option<(f32, f32)>,
    /// Where its finger is, while one holds it.
    pub(super) finger: Option<(f32, f32)>,
    pub(super) pressed: bool,
}

impl Play {
    /// The look surfaces' fingers, each moved since the frame before, as the mouse's motion
    /// the next step is owed (`MouseDeltaX`, `MouseDeltaY`, in the frame's pixels, up as 1),
    /// which the step spends as it spends the mouse's: a finger dragged on one is the mouse.
    pub(super) fn looked(&mut self, session: &Session) {
        let (wide, tall) = session.frame_size();
        let frame = (wide as f32, tall as f32);
        let (wide, tall) = self.beyond.map_or(frame, |beyond| beyond.size(frame));
        for slot in self.slots.iter_mut().filter(|slot| slot.look) {
            if let (Some((x, y)), Some((was_x, was_y))) = (slot.finger, slot.place) {
                self.motion.0[2] += (x - was_x) * wide / 2.0;
                self.motion.0[3] += (y - was_y) * tall / 2.0;
            }
            slot.place = slot.finger;
        }
    }
}

/// Whether the entity named `name` is an interface node that is shown now to the player the
/// program shows: its `Node`'s `shown`, and its `For`. No such entity, or one with no
/// `Node`, is not shown.
pub(super) fn node_shown(session: &Session, name: &str) -> bool {
    let world = &session.game.world;
    let (Some(entity), Some(node)) = (world.named(name), world.component("Node")) else { return false };
    world.eyes(session.shown_player()).see(entity)
        && matches!(world.get(entity, node, "shown"), Ok(frost_core::Value::Bool(true)))
}

/// A place at the nearest edge when it is past one.
pub(super) fn held((x, y): (f32, f32)) -> (f32, f32) {
    (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0))
}

/// Whether a finger's place (-1 to 1 across and up the frame) is on an interface node
/// that is shown and has a `Rect` (a panel, a button): a menu's, which the pointer uses.
/// With `buttons`, only on a shown `Button` that is not `off`: what a written slot leaves
/// to the pointer, since its region is the game's own and may lie under a panel.
fn on_node(
    world: &World,
    (player, (wide, tall)): (PlayerId, (f32, f32)),
    (x, y): (f32, f32),
    buttons: bool,
) -> bool {
    let (button, eyes) = (world.component("Button"), world.eyes(player));
    if buttons && button.is_none() {
        return false;
    }
    let off = |entity, button| matches!(world.get(entity, button, "off"), Ok(frost_core::Value::Bool(true)));
    let a_button = |entity| button.is_some_and(|button| world.has(entity, button) && !off(entity, button));
    let (Some(node), Some(rect), Some(place), Some(screen)) = (
        world.component("Node"),
        world.component("Rect"),
        world.component("Transform"),
        world.component("Screen"),
    ) else {
        return false;
    };
    let number = |entity, component, field| match world.get(entity, component, field) {
        Ok(frost_core::Value::F32(value)) => value,
        _ => 0.0,
    };
    let (x, y) = ((x + 1.0) / 2.0 * wide, (y + 1.0) / 2.0 * tall);
    world.entities(rect).any(|entity| {
        let shown = |at| matches!(world.get(at, node, "shown"), Ok(frost_core::Value::Bool(true)));
        // A node in a hidden node is hidden too.
        let mut at = Some(entity);
        for _ in 0..32 {
            let Some(here) = at else { break };
            if !shown(here) {
                return false;
            }
            at = match world.get(here, node, "parent") {
                Ok(frost_core::Value::Str(parent)) if !parent.is_empty() => world.named(&parent),
                _ => None,
            };
        }
        let (middle_x, middle_y) = (number(entity, place, "x"), number(entity, place, "y"));
        let (w, h) = (number(entity, rect, "w"), number(entity, rect, "h"));
        (!buttons || a_button(entity))
            && eyes.see(entity)
            && world.has(entity, screen)
            && (x - middle_x).abs() <= w / 2.0
            && (y - middle_y).abs() <= h / 2.0
    })
}

/// Where the made corner buttons may go, in the order they are tried: the top corners
/// and the top row inward, then the same lower down, a little smaller (under a HUD's
/// row). `[x, y, w, h]` in a finger's units.
const PLACES: [[f32; 4]; 12] = [
    [0.75, 0.7, 0.25, 0.3],
    [-1.0, 0.7, 0.25, 0.3],
    [0.5, 0.7, 0.25, 0.3],
    [-0.75, 0.7, 0.25, 0.3],
    [0.8, 0.35, 0.2, 0.25],
    [-1.0, 0.35, 0.2, 0.25],
    [0.6, 0.35, 0.2, 0.25],
    [-0.8, 0.35, 0.2, 0.25],
    [0.8, 0.05, 0.2, 0.25],
    [-1.0, 0.05, 0.2, 0.25],
    [0.6, 0.05, 0.2, 0.25],
    [-0.8, 0.05, 0.2, 0.25],
];

impl Play {
    /// The fingers on the screen into the game's finger slots. A finger's place is in the
    /// game's frame, as the pointer's is: -1 to 1 across and up, and a finger over the
    /// bars beside the frame at the frame's nearest edge. On a window that shows more than
    /// the frame, the slots are laid out in its safe part, and a stick is pushed there. A finger that comes down takes
    /// the first free slot, in the project's order, whose region holds that place, and
    /// keeps it until it lifts, wherever it goes; a finger in no free slot's region is no
    /// slot's. A slot's actions are written only when they change, as keys' are.
    pub(super) fn fingers(&mut self, session: &mut Session, devices: Devices, area: (u32, u32)) {
        if self.slots.is_empty() {
            return;
        }
        let (frame, beyond) = (session.frame_size(), self.beyond);
        let sides = (frame.0 as f32, frame.1.max(1) as f32);
        let mut down = [None; MOST_FINGERS];
        for (place, finger) in down.iter_mut().zip(devices.fingers.iter()) {
            let (at, safe) = finger.at.in_safe(area, session.fit_insets());
            let at = at.in_frame(safe, frame);
            let at = (at.x * 2.0 - 1.0, 1.0 - at.y * 2.0);
            *place = Some((finger.id, at, held(beyond.map_or(at, |beyond| beyond.across(sides, at)))));
        }
        self.touched |= down.iter().any(Option::is_some);
        // Where a finger is among the slots, and in the frame.
        let of = |id: u64| down.iter().flatten().find(|(held, ..)| *held == id);
        let place_of = |id: u64| of(id).map(|(_, _, place)| *place);
        for slot in &mut self.slots {
            // A slot that is not there now (its node says so) lets its finger go.
            slot.there = slot.there_in(session);
            if slot.holder.is_some_and(|id| place_of(id).is_none()) || !slot.there {
                slot.holder = None;
            }
        }
        for (id, at, place) in down.iter().flatten() {
            if self.slots.iter().any(|slot| slot.holder == Some(*id)) {
                continue;
            }
            // A made slot leaves a finger on a shown interface node to the pointer, and a
            // written slot one on a shown button, in a game that has a pointer; in one with
            // none the slot is the only way the finger reaches the game.
            let any = |made: bool| self.slots.iter().any(|slot| slot.generated == made);
            let pointed = self.pointer.is_some();
            let at = if beyond.is_some() { *at } else { *place };
            let (made, written) = (pointed && any(true), pointed && any(false));
            let (eyes, game) = (session.shown_player(), &mut session.game);
            let (on_a_node, on_button) = game.interface.on_screen(&mut game.world, |world| {
                let on = |buttons| on_node(world, (eyes, sides), at, buttons);
                (made && on(false), written && on(true))
            });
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
        let (wide, tall) = beyond.map_or(sides, |beyond| beyond.size(sides));
        let (wide, tall) = (wide / sides.1, tall / sides.1);
        for slot in &mut self.slots {
            let finger = slot.holder.and_then(place_of);
            slot.finger = finger;
            let ([x, y], press) = slot.actions;
            let now = match (finger, slot.stick, slot.origin) {
                (Some((across, up)), Some(reach), Some((from_x, from_y))) => {
                    let way = ((across - from_x) * wide / 2.0 / reach, (up - from_y) * tall / 2.0 / reach);
                    let length = (way.0 * way.0 + way.1 * way.1).sqrt();
                    let fit = if length > 1.0 { 1.0 / length } else { 1.0 };
                    Some((way.0 * fit, way.1 * fit))
                }
                _ => slot.holder.and_then(of).map(|(_, at, _)| held(*at)),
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
}

impl Session {
    /// Whether a menu is up for the player the program shows: an interface button (a node
    /// with `Button`) is shown to them.
    pub fn menu_up(&self) -> bool {
        let world = &self.game.world;
        let (Some(button), Some(node)) = (world.component("Button"), world.component("Node")) else {
            return false;
        };
        let eyes = world.eyes(self.shown_player());
        world.entities(button).any(|entity| {
            matches!(world.get(entity, node, "shown"), Ok(frost_core::Value::Bool(true))) && eyes.see(entity)
        })
    }
}

/// Whether two `[x, y, w, h]` regions overlap.
fn overlap([ax, ay, aw, ah]: [f32; 4], [bx, by, bw, bh]: [f32; 4]) -> bool {
    ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
}

impl Play {
    /// The pointer for a finger that pressed while the fingers before it hold finger slots
    /// (two thumbs on two sticks, and a third finger on a button): the system's pointer
    /// follows the first finger down, which is on a stick, so the first finger that holds
    /// no slot is the pointer instead, its place the pointer's and its press `MouseLeft`,
    /// for as long as that is so. The press is lifted for one step as the pointer passes
    /// to that finger and for one as it leaves it (where the finger lifted), so that
    /// whatever reads the pointer sees it go down on what the finger touched and let go
    /// of it there: an interface button is used by the finger that pressed it, whichever
    /// finger. `None` with no such finger: the pointer is the system's, as ever.
    pub(super) fn point(
        &mut self,
        steps: u64,
        devices: frost_platform::Devices,
        keys: &mut frost_platform::Keys,
    ) -> Option<Option<frost_platform::Pointer>> {
        let left = frost_platform::Key::named("MouseLeft").ok()?;
        let holds = |id: u64| self.slots.iter().any(|slot| slot.holder == Some(id));
        let led = devices.pointer.and_then(|at| devices.fingers.iter().find(|finger| finger.at == at));
        let on_slots = devices.fingers.iter().any(|finger| holds(finger.id));
        let free = devices.fingers.iter().find(|finger| !holds(finger.id));
        let other = free.filter(|_| on_slots && led.is_none_or(|led| holds(led.id)));
        if other.map(|finger| finger.id) != self.pointing.0 {
            self.pointing = (other.map(|finger| finger.id), Some(steps));
        }
        if self.pointing.1.is_some_and(|since| steps <= since) {
            // Not pressed for this step: at the new finger's place, or where the old lifted.
            keys.set(left, false);
            return Some(other.map(|finger| finger.at));
        }
        self.pointing.1 = None;
        let other = other?;
        keys.set(left, true);
        Some(Some(other.at))
    }

    /// Puts each made corner button no finger holds in the first of `PLACES` that
    /// nothing shown on the screen (a score, hearts, a title: `Painter::screen_boxes`) and
    /// no corner button before it lies on; one with no such place keeps the one it has.
    /// The player calls it before each frame's input; a picture taken with no player
    /// (`frost run --touch`) calls it first.
    pub fn arrange(&mut self, session: &mut Session) {
        if !self.slots.iter().any(|slot| slot.corner) {
            return;
        }
        let (game, beyond) = (&mut session.game, self.beyond);
        let (wide, tall) = (game.size.0.max(1) as f32, game.size.1.max(1) as f32);
        // A place of the frame in a finger's units.
        let place = |x: f32, y: f32| {
            let at = (x / wide * 2.0 - 1.0, y / tall * 2.0 - 1.0);
            beyond.map_or(at, |beyond| beyond.across((wide, tall), at))
        };
        // The screen's things in a finger's units, a little larger: a margin round each.
        let painter = &mut game.painter;
        let boxes = game.interface.on_screen(&mut game.world, |world| painter.screen_boxes(world));
        let mut taken: Vec<[f32; 4]> = boxes
            .into_iter()
            .map(|[left, bottom, right, top]| {
                let ((x0, y0), (x1, y1)) = (place(left, bottom), place(right, top));
                [x0 - 0.02, y0 - 0.02, x1 - x0 + 0.04, y1 - y0 + 0.04]
            })
            .collect();
        // And what a phone's notch, island and home bar cover of a frame under them.
        let [left, right, top, bottom] = game.safe_now();
        let (l, r, t, b) = (left / wide * 2.0, right / wide * 2.0, top / tall * 2.0, bottom / tall * 2.0);
        taken.extend(
            [[-1.0, -1.0, l, 2.0], [1.0 - r, -1.0, r, 2.0], [-1.0, 1.0 - t, 2.0, t], [-1.0, -1.0, 2.0, b]]
                .into_iter()
                .filter(|[_, _, w, h]| *w > 0.0 && *h > 0.0),
        );
        for slot in self.slots.iter_mut().filter(|slot| slot.corner) {
            if slot.holder.is_some() {
                taken.push(slot.region);
                continue;
            }
            if let Some(place) =
                PLACES.iter().find(|place| !taken.iter().any(|thing| overlap(**place, *thing)))
            {
                slot.region = *place;
            }
            taken.push(slot.region);
        }
    }

    /// The touch controls to draw over the game: the slots the project shows (`shown =
    /// true`) that are there in `session` now (a game held at a step takes no input, and is
    /// drawn as its nodes say all the same). The player's picture, not the game's: nothing
    /// of the world.
    /// Made slots are drawn once a finger has touched the screen, and from the start on a
    /// phone.
    pub fn controls(&self, session: &Session) -> Vec<Control> {
        let drawn = self.touched || frost_platform::PHONE;
        let shown = self
            .slots
            .iter()
            .filter(|slot| slot.shown && (drawn || !slot.generated) && slot.there_in(session));
        shown
            .map(|slot| {
                let held = slot.finger.is_some();
                let kind = match slot.stick {
                    None => ControlKind::Button(slot.label.clone()),
                    Some(_) => ControlKind::Stick {
                        from: slot.origin.filter(|_| held),
                        way: slot.place.filter(|_| held).unwrap_or((0.0, 0.0)),
                    },
                };
                Control { region: slot.region, kind, pressed: slot.pressed, made: slot.generated }
            })
            .collect()
    }

    /// Draws the made touch controls as if a finger had touched the screen: what a phone
    /// shows, for a picture taken with none (`frost run --touch`).
    pub fn touch(&mut self) {
        self.touched = true;
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use frost_core::PlayerId;
    use frost_platform::{Devices, Pointer};

    use super::*;

    /// A game with a stick (move_x, move_y), a JUMP button and a pointer whose press is
    /// "MouseLeft", none of them written as `fingers`: the engine makes the slots.
    fn made(scene: &str) -> (Session, Play) {
        let project = "scene = \"s.toml\"\n[input]\nactions = [\"move_x\", \"move_y\", \"jump\", \"aim_x\", \"aim_y\", \"tap\"]\npointer = { x = \"aim_x\", y = \"aim_y\" }\n[input.keys]\nmove_x = { negative = \"A\", positive = \"D\" }\nmove_y = { negative = \"S\", positive = \"W\" }\njump = \"Space\"\ntap = \"MouseLeft\"\n[input.touch]\ntap = \"none\"\n";
        let files = [("g.toml".to_owned(), project.to_owned()), ("s.toml".to_owned(), scene.to_owned())];
        let session = Session::from_files(Path::new("g.toml"), files).unwrap();
        let play = Play::new(&session).unwrap();
        (session, play)
    }

    /// A first-person game (it looks with the mouse's motion, walks with W and fires with
    /// J) on a touch screen: a finger dragged on the right half is the mouse moving, given
    /// to the game as `MouseDeltaX` and `MouseDeltaY` in the frame's pixels, and no draw.
    #[test]
    fn a_finger_dragged_on_the_look_surface_is_the_mouse_moving() {
        let project = "scene = \"s.toml\"\n[window]\nsize = [320, 180]\n[input]\nactions = [\"turn\", \"tilt\", \"walk\", \"fire\"]\n[input.keys]\nturn = \"MouseDeltaX\"\ntilt = \"MouseDeltaY\"\nwalk = \"W\"\nfire = \"J\"\n";
        let files = [("g.toml".to_owned(), project.to_owned()), ("s.toml".to_owned(), String::new())];
        let mut session = Session::from_files(Path::new("g.toml"), files).unwrap();
        let mut play = Play::new(&session).unwrap();
        let [turn, tilt] = ["turn", "tilt"].map(|name| session.action(name).unwrap());
        let read = |session: &Session| [turn, tilt].map(|action| session.input(PlayerId(0), action));
        let mut devices = Devices::default();
        devices.fingers.down(1, Pointer { x: 0.75, y: 0.75 });
        play.input(&mut session, devices, (320, 180));
        assert_eq!(read(&session), [0.0, 0.0], "a finger that came down has not moved");
        // A twentieth of the width right and a tenth of the height up: 16 and 18 of the
        // frame's pixels, as the mouse's own motion is told.
        devices.fingers = Default::default();
        devices.fingers.down(1, Pointer { x: 0.8, y: 0.65 });
        play.input(&mut session, devices, (320, 180));
        let [right, up] = read(&session);
        assert!((right - 16.0).abs() < 1e-3 && (up - 18.0).abs() < 1e-3, "{right} {up}");
        assert!(
            play.controls(&session)
                .iter()
                .all(|control| control.region[0] < 0.0 || !matches!(control.kind, ControlKind::Stick { .. })),
            "the surface is not drawn"
        );
    }

    /// Online every machine holds every player's menu: one player's, open, takes the touch
    /// controls from under nobody else's thumbs.
    #[test]
    fn a_node_for_another_player_shows_and_hides_no_touch_control() {
        let project = "scene = \"s.toml\"\n[input]\nplayers = 2\nactions = [\"fire\", \"shut\"]\nfingers = [\n  { region = { x = 0, y = -1, w = 1, h = 2 }, press = \"fire\", while_hidden = \"menu\" },\n  { region = { x = -1, y = -1, w = 1, h = 2 }, press = \"shut\", while_shown = \"menu\" },\n]\n";
        let scene = "[menu]\nTransform = {}\nScreen = {}\nNode = { w = 20, h = 20 }\nButton = {}\nFor = { player = 1 }\n";
        let files = [("g.toml".to_owned(), project.to_owned()), ("s.toml".to_owned(), scene.to_owned())];
        let mut session = Session::from_files(Path::new("g.toml"), files).unwrap();
        let play = Play::new(&session).unwrap();
        let there =
            |session: &Session| play.slots.iter().map(|slot| slot.there_in(session)).collect::<Vec<_>>();
        assert_eq!((there(&session), session.menu_up()), (vec![true, false], false));
        session.show_player(PlayerId(1)).unwrap();
        assert_eq!((there(&session), session.menu_up()), (vec![false, true], true));
    }

    #[test]
    fn made_controls_are_drawn_once_a_finger_touches() {
        let (mut session, mut play) = made("");
        assert_eq!(session.fingers().len(), 2, "a stick and a button; the pointer's tap is `none`");
        assert_eq!(
            play.controls(&session).len(),
            usize::from(frost_platform::PHONE) * 2,
            "a desktop draws none"
        );
        let mut devices = Devices::default();
        devices.fingers.down(1, Pointer { x: 0.25, y: 0.5 });
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(play.controls(&session).len(), 2);
    }

    #[test]
    fn a_finger_on_a_control_is_the_control_s_and_not_the_pointer() {
        let (mut session, mut play) = made("");
        let [aim_x, tap, jump] = ["aim_x", "tap", "jump"].map(|name| session.action(name).unwrap());
        let read = |session: &Session, action| session.input(PlayerId(0), action);
        // A thumb on JUMP: the platform says it is the pointer with MouseLeft down.
        let mut devices = Devices::default();
        devices.fingers.down(1, Pointer { x: 0.9, y: 0.9 });
        devices.pointer = Some(Pointer { x: 0.9, y: 0.9 });
        devices.keys.set(frost_platform::Key::named("MouseLeft").unwrap(), true);
        play.frame(&mut session, devices, (320, 180));
        assert_eq!((read(&session, jump), read(&session, tap), read(&session, aim_x)), (1.0, 0.0, 0.0));
        // Lifted, then a finger where no control is: the pointer, pressing as ever.
        devices.fingers.up(1);
        devices.keys = frost_platform::Keys::none();
        play.frame(&mut session, devices, (320, 180));
        devices.fingers.down(2, Pointer { x: 0.5, y: 0.05 });
        devices.pointer = Some(Pointer { x: 0.5, y: 0.05 });
        devices.keys.set(frost_platform::Key::named("MouseLeft").unwrap(), true);
        play.frame(&mut session, devices, (320, 180));
        assert_eq!((read(&session, jump), read(&session, tap), read(&session, aim_x)), (0.0, 1.0, 0.0));
    }

    #[test]
    fn a_finger_on_a_shown_interface_node_is_left_to_the_pointer() {
        // A button in the middle of the right half, where JUMP's slot is.
        let scene = "[ok]\nTransform = {}\nRect = {}\nNode = { w = 60, h = 40 }\nAnchor = { x = 0.75, y = 0.5 }\nScreen = {}\n";
        let (mut session, mut play) = made(scene);
        let [jump, tap] = ["jump", "tap"].map(|name| session.action(name).unwrap());
        let mut devices = Devices::default();
        devices.fingers.down(1, Pointer { x: 0.75, y: 0.5 });
        devices.pointer = Some(Pointer { x: 0.75, y: 0.5 });
        devices.keys.set(frost_platform::Key::named("MouseLeft").unwrap(), true);
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(session.input(PlayerId(0), jump), 0.0, "the node's, not JUMP's");
        assert_eq!(session.input(PlayerId(0), tap), 1.0, "the pointer pressed it");
    }

    #[test]
    fn a_tap_on_a_button_under_a_written_slot_uses_the_button() {
        // A 2D port's shape: written slots over the whole frame, the pointer's press the
        // interface's, and a button in the middle. A phone's tap on the button is a finger
        // down there for a few frames, then lifted; each frame the platform gives what
        // `Devices::touch` makes of it: the finger, the pointer where it is, MouseLeft held.
        let project = "scene = \"s.toml\"\nscripts = [\"count.luau\"]\n[components]\nSeen = { clicks = 0.0 }\n[ui]\npress = \"fire\"\n[input]\nactions = [\"aim_x\", \"aim_y\", \"fire\", \"t_x\", \"t_y\", \"t_btn\"]\npointer = { x = \"aim_x\", y = \"aim_y\" }\nfingers = [{ region = { x = -1, y = -1, w = 2, h = 2 }, x = \"t_x\", y = \"t_y\", press = \"t_btn\" }]\n[input.keys]\nfire = \"MouseLeft\"\n";
        let scene = "[seen]\nSeen = {}\n[ok]\nTransform = {}\nRect = {}\nNode = { w = 60, h = 40 }\nAnchor = { x = 0.5, y = 0.5 }\nScreen = {}\nButton = { event = \"settings\" }\n";
        let script = "function step(dt)\n  local e = find(\"seen\")\n  set(e, \"Seen\", \"clicks\", get(e, \"Seen\", \"clicks\") + #events(\"settings\"))\nend";
        let files = [
            ("g.toml".to_owned(), project.to_owned()),
            ("s.toml".to_owned(), scene.to_owned()),
            ("count.luau".to_owned(), script.to_owned()),
        ];
        let mut session = Session::from_files(Path::new("g.toml"), files).unwrap();
        let mut play = Play::new(&session).unwrap();
        let t_btn = session.action("t_btn").unwrap();
        let left = frost_platform::Key::named("MouseLeft").unwrap();
        let at = Pointer { x: 0.5, y: 0.5 };
        let mut devices = Devices::default();
        let mut frame = |devices: Devices, session: &mut Session| {
            play.input(session, devices, (320, 180));
            session.step().unwrap();
        };
        frame(devices, &mut session);
        devices.fingers.down(7, at);
        devices.pointer = Some(at);
        devices.keys.set(left, true);
        for _ in 0..12 {
            frame(devices, &mut session);
        }
        assert_eq!(
            session.input(PlayerId(0), t_btn),
            0.0,
            "the slot leaves the button's finger to the pointer"
        );
        devices.fingers.up(7);
        devices.keys.set(left, false);
        for _ in 0..3 {
            frame(devices, &mut session);
        }
        let world = session.world();
        let (seen, entity) = (world.component("Seen").unwrap(), world.named("seen").unwrap());
        assert_eq!(
            world.get(entity, seen, "clicks"),
            Ok(frost_core::Value::F32(1.0)),
            "the tap used the button"
        );
    }

    /// A written slot over the whole frame: a finger that lands on a shown button is
    /// the pointer's alone, one on a panel with no `Button`, on a hidden button or on an
    /// `off` one is the slot's, as is one where no node is.
    #[test]
    fn a_written_slot_leaves_a_finger_on_a_shown_button_to_the_pointer() {
        let project = "scene = \"s.toml\"\n[ui]\npress = \"fire\"\n[input]\nactions = [\"aim_x\", \"aim_y\", \"fire\", \"t_x\", \"t_y\", \"t_btn\"]\npointer = { x = \"aim_x\", y = \"aim_y\" }\nfingers = [{ region = { x = -1, y = -1, w = 2, h = 2 }, x = \"t_x\", y = \"t_y\", press = \"t_btn\" }]\n[input.keys]\nfire = \"MouseLeft\"\n";
        // A button at the middle, a panel at the left, a hidden button at the right and an
        // `off` button at the top, each 60 by 40 on a 320 by 180 frame.
        let node = |name: &str, x: f32, y: f32, more: &str| {
            format!("[{name}]\nTransform = {{}}\nRect = {{}}\nNode = {{ w = 60, h = 40{more} }}\nAnchor = {{ x = {x}, y = {y} }}\nScreen = {{}}\n")
        };
        let scene = [
            node("ok", 0.5, 0.5, "") + "Button = { event = \"ok\" }\n",
            node("panel", 0.15, 0.5, ""),
            node("gone", 0.85, 0.5, ", shown = false") + "Button = { event = \"gone\" }\n",
            node("dim", 0.5, 0.85, "") + "Button = { event = \"dim\", off = true }\n",
        ]
        .concat();
        let files = [("g.toml".to_owned(), project.to_owned()), ("s.toml".to_owned(), scene)];
        let mut session = Session::from_files(Path::new("g.toml"), files).unwrap();
        let mut play = Play::new(&session).unwrap();
        session.step().unwrap();
        let [t_btn, fire] = ["t_btn", "fire"].map(|name| session.action(name).unwrap());
        let left = frost_platform::Key::named("MouseLeft").unwrap();
        // Where each finger lands (-1 to 1 across and up) and whether the slot takes it.
        let places = [
            ((0.0, 0.0), false, "on the shown button"),
            ((-0.7, 0.0), true, "on a panel, no button"),
            ((0.7, 0.0), true, "on a hidden button"),
            ((0.0, -0.7), true, "on an off button"),
            ((0.0, 0.9), true, "where no node is"),
        ];
        for (id, ((x, y), slot, what)) in (1..).zip(places) {
            // What a phone gives: the finger, the pointer where it is (down from the top),
            // and MouseLeft held.
            let at = Pointer { x: (x + 1.0) / 2.0, y: (1.0 - y) / 2.0 };
            let mut devices = Devices { pointer: Some(at), ..Devices::default() };
            devices.fingers.down(id, at);
            devices.keys.set(left, true);
            play.input(&mut session, devices, (320, 180));
            session.step().unwrap();
            let pressed = (session.input(PlayerId(0), t_btn), session.input(PlayerId(0), fire));
            assert_eq!(pressed, (f32::from(u8::from(slot)), 1.0), "a finger {what}");
            devices.fingers.up(id);
            devices.keys.set(left, false);
            devices.pointer = None;
            play.input(&mut session, devices, (320, 180));
            session.step().unwrap();
        }
    }

    /// A written slot over a shown button in a game with no pointer (a 3D template's START
    /// slot, pressing `[ui] accept`): the slot is the only way the finger reaches the game,
    /// so it keeps the finger, and the tap uses the button.
    #[test]
    fn a_written_slot_keeps_a_finger_on_a_button_the_pointer_cannot_press() {
        let project = "scene = \"s.toml\"\nscripts = [\"count.luau\"]\n[components]\nSeen = { clicks = 0.0 }\n[ui]\naccept = \"start\"\n[input]\nactions = [\"start\"]\nfingers = [{ region = { x = -0.5, y = -0.5, w = 1, h = 1 }, press = \"start\" }]\n[input.keys]\nstart = \"Enter\"\n";
        let scene = "[seen]\nSeen = {}\n[go]\nTransform = {}\nRect = {}\nNode = { w = 60, h = 40 }\nAnchor = { x = 0.5, y = 0.5 }\nScreen = {}\nButton = { event = \"go\" }\n";
        let script = "function step(dt)\n  local e = find(\"seen\")\n  set(e, \"Seen\", \"clicks\", get(e, \"Seen\", \"clicks\") + #events(\"go\"))\nend";
        let files = [
            ("g.toml".to_owned(), project.to_owned()),
            ("s.toml".to_owned(), scene.to_owned()),
            ("count.luau".to_owned(), script.to_owned()),
        ];
        let mut session = Session::from_files(Path::new("g.toml"), files).unwrap();
        let mut play = Play::new(&session).unwrap();
        let start = session.action("start").unwrap();
        let left = frost_platform::Key::named("MouseLeft").unwrap();
        let at = Pointer { x: 0.5, y: 0.5 };
        let mut devices = Devices::default();
        let mut frame = |devices: Devices, session: &mut Session| {
            play.input(session, devices, (320, 180));
            session.step().unwrap();
        };
        frame(devices, &mut session);
        // A tap on the button: the finger, the pointer where it is, MouseLeft held.
        devices.fingers.down(7, at);
        devices.pointer = Some(at);
        devices.keys.set(left, true);
        frame(devices, &mut session);
        assert_eq!(session.input(PlayerId(0), start), 1.0, "the slot takes the finger on the button");
        devices.fingers.up(7);
        devices.keys.set(left, false);
        for _ in 0..3 {
            frame(devices, &mut session);
        }
        let world = session.world();
        let (seen, entity) = (world.component("Seen").unwrap(), world.named("seen").unwrap());
        assert_eq!(world.get(entity, seen, "clicks"), Ok(frost_core::Value::F32(1.0)), "the tap started it");
    }

    #[test]
    fn a_made_corner_button_moves_clear_of_what_the_screen_shows() {
        // A score in the top right corner of a 320 by 180 frame, and hearts in the top left.
        let project =
            "scene = \"s.toml\"\n[window]\nsize = [320, 180]\n[input]\nactions = [\"jump\", \"pause\"]\n";
        let scene = "[score]\nTransform = { x = 300, y = 170 }\nRect = { w = 30, h = 16 }\nScreen = {}\n[hearts]\nTransform = { x = 30, y = 170 }\nRect = { w = 60, h = 16 }\nScreen = {}\n";
        let files = [("g.toml".to_owned(), project.to_owned()), ("s.toml".to_owned(), scene.to_owned())];
        let mut session = Session::from_files(Path::new("g.toml"), files).unwrap();
        let mut play = Play::new(&session).unwrap();
        play.touch();
        let pause = |play: &Play, session: &Session| {
            play.controls(session)
                .into_iter()
                .find(|control| control.kind == ControlKind::Button("pause".into()))
                .unwrap()
                .region
        };
        assert_eq!(pause(&play, &session), [0.75, 0.7, 0.25, 0.3], "made in the top right corner");
        play.arrange(&mut session);
        let moved = pause(&play, &session);
        assert_eq!(moved, [0.5, 0.7, 0.25, 0.3], "the first place in the top row clear of both");
        // A finger there presses it.
        let mut devices = Devices::default();
        devices.fingers.down(1, Pointer { x: 0.8, y: 0.05 });
        play.frame(&mut session, devices, (320, 180));
        assert_eq!(session.input(PlayerId(0), session.action("pause").unwrap()), 1.0);
    }

    /// Two thumbs held on two sticks and a third finger on a button: the system's
    /// pointer is the first thumb's, and the button is used by the finger that pressed it.
    #[test]
    fn a_button_answers_a_third_finger_while_two_hold_their_sticks() {
        let project = "scene = \"s.toml\"\nscripts = [\"count.luau\"]\n[components]\nSeen = { clicks = 0.0 }\n[ui]\npress = \"fire\"\n[input]\nactions = [\"aim_x\", \"aim_y\", \"fire\", \"move_x\", \"move_y\", \"move\", \"look_x\", \"look_y\", \"look\"]\npointer = { x = \"aim_x\", y = \"aim_y\" }\nfingers = [{ region = { x = -1, y = -1, w = 1, h = 2 }, x = \"move_x\", y = \"move_y\", press = \"move\" }, { region = { x = 0, y = -1, w = 1, h = 2 }, x = \"look_x\", y = \"look_y\", press = \"look\" }]\n[input.keys]\nfire = \"MouseLeft\"\n";
        let scene = "[seen]\nSeen = {}\n[pause]\nTransform = {}\nRect = {}\nNode = { w = 60, h = 40 }\nAnchor = { x = 0.75, y = 0.5 }\nScreen = {}\nButton = { event = \"pause\" }\n";
        let script = "function step(dt)\n  local e = find(\"seen\")\n  set(e, \"Seen\", \"clicks\", get(e, \"Seen\", \"clicks\") + #events(\"pause\"))\nend";
        let files = [
            ("g.toml".to_owned(), project.to_owned()),
            ("s.toml".to_owned(), scene.to_owned()),
            ("count.luau".to_owned(), script.to_owned()),
        ];
        let mut session = Session::from_files(Path::new("g.toml"), files).unwrap();
        let mut play = Play::new(&session).unwrap();
        let clicks = |session: &Session| {
            let world = &session.game.world;
            let (seen, part) = (world.named("seen").unwrap(), world.component("Seen").unwrap());
            world.get(seen, part, "clicks").unwrap()
        };
        let sticks = ["move_x", "move", "look_x", "look"].map(|name| session.action(name).unwrap());
        let held = |session: &Session| sticks.map(|action| session.input(PlayerId(0), action));
        let fire = session.action("fire").unwrap();
        // What a phone gives: every finger, and the pointer with MouseLeft for the first.
        let first = Pointer { x: 0.25, y: 0.5 };
        let mut devices = Devices { pointer: Some(first), ..Devices::default() };
        devices.keys.set(frost_platform::Key::named("MouseLeft").unwrap(), true);
        devices.fingers.down(1, first);
        play.frame(&mut session, devices, (320, 180));
        devices.fingers.down(2, Pointer { x: 0.95, y: 0.9 });
        for _ in 0..3 {
            play.frame(&mut session, devices, (320, 180));
        }
        let thumbs = [-0.5, 1.0, 0.9, 1.0];
        assert_eq!((held(&session), clicks(&session)), (thumbs, frost_core::Value::F32(0.0)));
        for taps in 1..=2 {
            // A third finger comes down on the button, stays a few frames, and lifts.
            devices.fingers.down(7 + taps, Pointer { x: 0.75, y: 0.5 });
            for _ in 0..4 {
                play.frame(&mut session, devices, (320, 180));
                assert_eq!(held(&session), thumbs, "the thumbs keep their sticks");
            }
            assert_eq!(session.input(PlayerId(0), fire), 1.0, "the finger on the button presses it");
            assert_eq!(
                clicks(&session),
                frost_core::Value::F32(f32::from(taps as u8 - 1)),
                "not used until it lifts"
            );
            devices.fingers.up(7 + taps);
            for _ in 0..3 {
                play.frame(&mut session, devices, (320, 180));
            }
            assert_eq!(
                clicks(&session),
                frost_core::Value::F32(f32::from(taps as u8)),
                "used by the finger that pressed it"
            );
            assert_eq!(held(&session), thumbs);
        }
        // A third finger that slides off the button before it lifts uses nothing.
        devices.fingers.down(20, Pointer { x: 0.75, y: 0.5 });
        for _ in 0..3 {
            play.frame(&mut session, devices, (320, 180));
        }
        devices.fingers.down(20, Pointer { x: 0.75, y: 0.05 });
        play.frame(&mut session, devices, (320, 180));
        devices.fingers.up(20);
        for _ in 0..3 {
            play.frame(&mut session, devices, (320, 180));
        }
        assert_eq!(clicks(&session), frost_core::Value::F32(2.0));
    }
}
