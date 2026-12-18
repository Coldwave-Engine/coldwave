//! The touch controls a game gets when its project writes no `[input] fingers`: made from
//! its actions and their keys, the same every time for the same file.
//!
//! - Axes (an action bound to two keys, or to a pad's stick) become sticks: an `_x` and a
//!   `_y` of one name are one stick, and otherwise an axis across (Left/Right, A/D,
//!   `PadLeftX`) and one up (Up/Down, W/S, `PadLeftY`) share one. The first stick is on the
//!   left half, a second on the right.
//! - A `[input] pointer` with an action on `MouseLeft` becomes an aim pad on the right: the
//!   finger's place is the pointer's and the press is that action.
//! - Menu actions (pause, start, restart, menu, back, accept and the like, or one bound
//!   only to Escape, Enter, Tab, PadStart or PadSelect) become small buttons in the top
//!   corners.
//! - Every other button is a large one on the right, the first in the bottom corner where
//!   the thumb rests, the next beside it, then above.
//! - An action bound to the mouse's motion (`MouseDeltaX`, `MouseDeltaY`), as a
//!   first-person game looks, makes the right half a look surface: a finger dragged there
//!   is the mouse moving, and the right half's buttons a row above it. It takes the right
//!   half from a second stick (a pad's look), which is then left out.
//! - An action bound to nothing, or only to the mouse's buttons, gets nothing: a finger is
//!   the pointer with `MouseLeft` already, and the interface answers it.
//!
//! `[input.touch]` moves one action's control: `jump = "left"`, `"right"`, `"corner"` or
//! `"none"`. `frost check --explain-touch` prints what was made, as `fingers` to copy.

use super::input::{FingerSlot, KeyBinding};
use super::profile::plural;
use super::Project;

/// Where `[input.touch]` puts an action's control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// On the left half: a stick, or a button.
    Left,
    /// On the right half.
    Right,
    /// A small button in a top corner.
    Corner,
    /// No control at all.
    None,
}

impl Place {
    /// What `[input.touch]` may write.
    pub(crate) const NAMES: [&'static str; 4] = ["left", "right", "corner", "none"];

    /// The place a word names.
    pub(crate) fn named(name: &str) -> Option<Self> {
        let at = Self::NAMES.iter().position(|known| *known == name)?;
        Some([Place::Left, Place::Right, Place::Corner, Place::None][at])
    }
}

/// How far a thumb goes for a full push on a made stick, in the frame's heights: 3/16,
/// about a thumb's width on a phone held on its side.
pub(crate) const REACH: f32 = 0.1875;
/// The top corners' buttons, in the order they are taken: `[x, y, w, h]` in a finger's
/// units (-1 to 1 across and up).
const CORNERS: [[f32; 4]; 4] =
    [[0.75, 0.7, 0.25, 0.3], [-1.0, 0.7, 0.25, 0.3], [0.5, 0.7, 0.25, 0.3], [-0.75, 0.7, 0.25, 0.3]];
/// The most large buttons on one half.
const MOST_ON_A_SIDE: usize = 4;
/// A menu's actions that stay a corner button by default: what pauses play.
const PAUSE: &[&str] = &["pause", "menu"];
/// Words that make a button a menu's, as a whole name or one of its `_` parts.
const MENU: &[&str] = &[
    "pause", "menu", "start", "resume", "restart", "retry", "quit", "exit", "back", "cancel", "options",
    "settings", "select", "accept", "confirm", "ok",
];
/// Keys that only a menu is driven by.
const MENU_KEYS: &[&str] = &["Escape", "Enter", "Tab", "Backspace", "PadStart", "PadSelect", "Back"];
/// Keys whose axis is across, and up.
const ACROSS_KEYS: &[&str] = &["Left", "Right", "A", "D", "PadLeft", "PadRight"];
const UP_KEYS: &[&str] = &["Up", "Down", "W", "S", "PadUp", "PadDown"];

/// Which way an axis goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Across,
    Up,
    Either,
}

/// What an action is to a touch screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Axis(Way),
    Button,
    Menu,
    /// Bound to `MouseLeft`: a finger presses it already.
    Tap,
    Skip,
}

/// A stick being made: its actions and the half it is on.
#[derive(Debug)]
struct Stick {
    x: Option<String>,
    y: Option<String>,
    place: Option<Place>,
    player: u8,
}

/// What one half of the screen holds.
#[derive(Debug, Default)]
struct Side {
    /// A stick, or an aim pad (a place slot with the pointer's actions).
    stick: Option<FingerSlot>,
    buttons: Vec<String>,
}

/// The touch controls made for a project: the slots, and what they are, counted.
#[derive(Debug, Default)]
pub(crate) struct Layout {
    pub(crate) slots: Vec<FingerSlot>,
    /// What each slot is for, in words: a comment of `--explain-touch`.
    why: Vec<String>,
    sticks: usize,
    pads: usize,
    looks: usize,
    buttons: usize,
    corners: usize,
    /// Actions that got no control though they could have had one, and why.
    left_out: Vec<String>,
}

/// An action's keys of one player.
fn bound<'a>(keys: &'a [KeyBinding], action: &'a str, player: u8) -> impl Iterator<Item = &'a KeyBinding> {
    keys.iter().filter(move |bound| bound.action == action && bound.player == player)
}

/// What `action` of `player` is to a touch screen, from its keys and then its name.
fn role(project: &Project, action: &str, player: u8) -> Role {
    let keys: Vec<_> = bound(&project.keys, action, player).collect();
    if keys.is_empty() {
        return Role::Skip;
    }
    let stick = |bound: &KeyBinding| {
        bound.negative.is_none() && frost_platform::Stick::named(&bound.positive).is_some()
    };
    if keys.iter().any(|bound| bound.negative.is_some() || stick(bound)) {
        return Role::Axis(way(action, &keys));
    }
    let mouse = |bound: &&&KeyBinding| {
        bound.positive.starts_with("Mouse") || frost_platform::Relative::named(&bound.positive).is_some()
    };
    if keys.iter().all(|bound| mouse(&bound)) {
        return match keys.iter().any(|bound| bound.positive == "MouseLeft") {
            true => Role::Tap,
            false => Role::Skip,
        };
    }
    let lower = action.to_ascii_lowercase();
    let menu_word = MENU.contains(&lower.as_str()) || lower.split('_').any(|part| MENU.contains(&part));
    let menu_keys = keys.iter().all(|bound| MENU_KEYS.contains(&bound.positive.as_str()));
    if menu_word || menu_keys {
        Role::Menu
    } else {
        Role::Button
    }
}

/// Which way an axis goes: its first key or stick that says, else its name.
fn way(action: &str, keys: &[&KeyBinding]) -> Way {
    for bound in keys {
        let key = bound.positive.as_str();
        if ACROSS_KEYS.contains(&key) || (key.starts_with("Pad") && key.ends_with('X')) {
            return Way::Across;
        }
        if UP_KEYS.contains(&key) || (key.starts_with("Pad") && key.ends_with('Y')) {
            return Way::Up;
        }
    }
    let lower = action.to_ascii_lowercase();
    let across = ["turn", "steer", "strafe", "horizontal", "lean"];
    let up = ["walk", "forward", "throttle", "vertical", "climb"];
    if lower.ends_with("_x") || lower == "x" || across.contains(&lower.as_str()) {
        Way::Across
    } else if lower.ends_with("_y") || lower == "y" || up.contains(&lower.as_str()) {
        Way::Up
    } else {
        Way::Either
    }
}

/// A finger slot the layout makes: shown, and marked as made.
fn slot(region: [f32; 4], player: u8) -> FingerSlot {
    FingerSlot {
        region,
        x: None,
        y: None,
        press: None,
        stick: None,
        look: false,
        shown: true,
        label: None,
        while_node: None,
        player,
        generated: true,
        corner: false,
        while_menu: false,
    }
}

/// What a button says: its action's name, its `_` as spaces.
fn label(action: &str) -> Option<String> {
    action.contains('_').then(|| action.replace('_', " "))
}

/// The regions of one half's stick and buttons, on the right: `[x, y, w, h]`. The first
/// button is in the corner where the thumb rests; with a stick too, the buttons are a row
/// above it.
fn regions(stick: bool, buttons: usize) -> (Option<[f32; 4]>, Vec<[f32; 4]>) {
    // Up to the corners' row: from the bottom edge, 1.7 of the frame's 2.
    let (below, tall) = (0.7, 1.7);
    match (stick, buttons) {
        (true, 0) => (Some([0.0, -1.0, 1.0, tall]), Vec::new()),
        (false, 1) => (None, vec![[0.0, -1.0, 1.0, tall]]),
        (false, 2) => (None, vec![[0.5, -1.0, 0.5, tall], [0.0, -1.0, 0.5, tall]]),
        (false, n) => {
            let all = [
                [0.5, -1.0, 0.5, 0.85],
                [0.0, -1.0, 0.5, 0.85],
                [0.5, -0.15, 0.5, 0.85],
                [0.0, -0.15, 0.5, 0.85],
            ];
            (None, all[..n.min(4)].to_vec())
        }
        (true, n) => {
            let wide = 1.0 / n as f32;
            let row = (0..n).map(|at| [1.0 - (at + 1) as f32 * wide, 0.0, wide, below]).collect();
            (Some([0.0, -1.0, 1.0, 1.0]), row)
        }
    }
}

/// A region on the right, on the left: mirrored across the middle.
fn mirrored([x, y, w, h]: [f32; 4]) -> [f32; 4] {
    [-(x + w), y, w, h]
}

impl Layout {
    /// The touch controls for `project`'s actions, keys, pointer and `[input.touch]`.
    pub(crate) fn of(project: &Project) -> Self {
        let mut layout = Layout::default();
        let place_of =
            |action: &str| project.touch.iter().find(|(name, _)| name == action).map(|(_, place)| *place);
        let (mut left, mut right) = (Side::default(), Side::default());
        let mut corners: Vec<(String, bool)> = Vec::new();
        for player in 0..project.players {
            let mut sticks: Vec<Stick> = Vec::new();
            let roles: Vec<(&String, Role)> = project
                .actions
                .iter()
                .map(|action| (action, role(project, action, player)))
                .filter(|(action, _)| place_of(action) != Some(Place::None))
                .collect();
            // An `_x` and a `_y` of one name are one stick.
            let axis = |name: &str| {
                roles.iter().any(|(action, role)| *action == name && matches!(role, Role::Axis(_)))
            };
            let mut paired: Vec<String> = Vec::new();
            for (action, role) in &roles {
                let Some(stem) = action.strip_suffix("_x").filter(|_| matches!(role, Role::Axis(_))) else {
                    continue;
                };
                let partner = format!("{stem}_y");
                if axis(&partner) {
                    let place = place_of(action).or(place_of(&partner));
                    sticks.push(Stick {
                        x: Some((*action).clone()),
                        y: Some(partner.clone()),
                        place,
                        player,
                    });
                    paired.push((*action).clone());
                    paired.push(partner);
                }
            }
            for (action, role) in &roles {
                let Role::Axis(way) = role else { continue };
                if paired.contains(action) {
                    continue;
                }
                let place = place_of(action);
                let free = |stick: &Stick| match way {
                    Way::Across => stick.x.is_none(),
                    Way::Up => stick.y.is_none(),
                    Way::Either => stick.x.is_none() || stick.y.is_none(),
                };
                let name = Some((*action).clone());
                match sticks.iter_mut().find(|stick| stick.place == place && free(stick)) {
                    Some(stick) if stick.x.is_none() && *way != Way::Up => stick.x = name,
                    Some(stick) => stick.y = name,
                    None if *way == Way::Up => sticks.push(Stick { x: None, y: name, place, player }),
                    None => sticks.push(Stick { x: name, y: None, place, player }),
                }
            }
            // Each stick on the half it asks for, else the first free one, left first.
            for stick in sticks {
                let made = FingerSlot {
                    x: stick.x.clone(),
                    y: stick.y.clone(),
                    stick: Some(REACH),
                    ..slot([0.0; 4], stick.player)
                };
                let named =
                    [&stick.x, &stick.y].into_iter().flatten().cloned().collect::<Vec<_>>().join(" and ");
                let side = match stick.place {
                    Some(Place::Right) => Some(&mut right),
                    Some(Place::Left) => Some(&mut left),
                    // A second player's stick takes a half nothing else is on.
                    _ if player > 0 => [&mut left, &mut right]
                        .into_iter()
                        .find(|side| side.stick.is_none() && side.buttons.is_empty()),
                    _ => [&mut left, &mut right].into_iter().find(|side| side.stick.is_none()),
                };
                match side {
                    Some(side) if side.stick.is_none() => side.stick = Some(made),
                    _ => layout.left_out.push(format!("{named}: no half is free for another stick")),
                }
            }
            for (action, role) in &roles {
                let place = place_of(action);
                let to_side = match (role, place) {
                    (Role::Button, None) | (Role::Menu | Role::Button, Some(Place::Right)) => {
                        Some(&mut right)
                    }
                    (Role::Menu | Role::Button, Some(Place::Left)) => Some(&mut left),
                    (Role::Menu, None) | (Role::Button | Role::Menu, Some(Place::Corner)) => None,
                    _ => continue,
                };
                if player > 0 {
                    layout.left_out.push(format!("{action}: player {player}'s buttons get no control"));
                    continue;
                }
                // A menu's action is a corner button only when it is the pause, or the
                // interface's own accept or back (shown while a menu's button is); any other
                // (start, restart, quit) is noise in play unless the project asks for it.
                let ui = project.ui.as_ref();
                let of_menu = ui.is_some_and(|ui| ui.accept == **action || ui.back == **action);
                let pause = PAUSE.contains(&action.to_ascii_lowercase().as_str());
                if *role == Role::Menu && place.is_none() && !pause && !of_menu {
                    layout.left_out.push(format!("{action}: a menu's action, which play does not need (`[input.touch] {action} = \"corner\"` brings it back)"));
                    continue;
                }
                let while_menu = *role == Role::Menu && place.is_none() && of_menu && !pause;
                match to_side {
                    Some(side) if side.buttons.len() < MOST_ON_A_SIDE => side.buttons.push((*action).clone()),
                    _ if corners.len() < CORNERS.len() => corners.push(((*action).clone(), while_menu)),
                    _ => layout.left_out.push(format!("{action}: every button's place is taken")),
                }
            }
        }
        // The pointer's own actions, pressed by a finger on the right: an aim pad.
        if let Some(pointer) = &project.pointer {
            let tap = project.actions.iter().find(|action| {
                role(project, action, pointer.player) == Role::Tap && place_of(action) != Some(Place::None)
            });
            if let (Some(tap), None) = (tap, &right.stick) {
                let pad = FingerSlot {
                    x: Some(pointer.x.clone()),
                    y: Some(pointer.y.clone()),
                    press: Some(tap.clone()),
                    ..slot([0.0; 4], pointer.player)
                };
                right.stick = Some(pad);
            }
        }
        // The mouse's motion, as a first-person game looks: the right half is a look surface.
        let moved = |name: &str| {
            use frost_platform::Relative;
            Relative::named(name)
                .is_some_and(|motion| motion == Relative::DELTA_X || motion == Relative::DELTA_Y)
        };
        let looks = project
            .keys
            .iter()
            .any(|bound| bound.player == 0 && bound.negative.is_none() && moved(&bound.positive));
        if looks && right.stick.as_ref().is_none_or(|made| made.stick.is_some()) {
            if let Some(stick) = right.stick.take() {
                let named =
                    [&stick.x, &stick.y].into_iter().flatten().cloned().collect::<Vec<_>>().join(" and ");
                layout.left_out.push(format!("{named}: the right half is the look surface"));
            }
            right.stick = Some(FingerSlot { look: true, shown: false, ..slot([0.0; 4], 0) });
        }
        for (at, (action, while_menu)) in corners.iter().enumerate() {
            layout.slots.push(FingerSlot {
                press: Some(action.clone()),
                label: label(action),
                corner: true,
                while_menu: *while_menu,
                ..slot(CORNERS[at], 0)
            });
            let when = if *while_menu { ", while a menu shows" } else { "" };
            layout
                .why
                .push(format!("a corner button: {action}{when}; placed clear of what the screen shows"));
            layout.corners += 1;
        }
        let mut sticks = Vec::new();
        for (side, flip) in [(right, false), (left, true)] {
            let (stick, buttons) = regions(side.stick.is_some(), side.buttons.len());
            let placed = |region: [f32; 4]| if flip { mirrored(region) } else { region };
            let half = if flip { "left" } else { "right" };
            for (action, region) in side.buttons.iter().zip(buttons) {
                layout.slots.push(FingerSlot {
                    press: Some(action.clone()),
                    label: label(action),
                    ..slot(placed(region), 0)
                });
                layout.why.push(format!("a button on the {half}: {action}"));
                layout.buttons += 1;
            }
            if let (Some(mut made), Some(region)) = (side.stick, stick) {
                made.region = placed(region);
                let named =
                    [&made.x, &made.y].into_iter().flatten().cloned().collect::<Vec<_>>().join(" and ");
                match (made.look, made.stick.is_some()) {
                    (true, _) => layout.looks += 1,
                    (_, true) => layout.sticks += 1,
                    _ => layout.pads += 1,
                }
                let what = match (made.look, made.stick.is_some()) {
                    (true, _) => {
                        format!("a look surface on the {half}: a finger's way is the mouse's motion")
                    }
                    (_, true) => format!("a stick on the {half}: {named}"),
                    _ => format!(
                        "an aim pad on the {half}: {named}, pressed as {}",
                        made.press.as_deref().unwrap_or("")
                    ),
                };
                let what = if made.player > 0 { format!("{what}, player {}", made.player) } else { what };
                sticks.push((made, what));
            }
        }
        // A finger looks for a slot in this order: the small corners first.
        for (made, what) in sticks {
            layout.slots.push(made);
            layout.why.push(what);
        }
        layout
    }

    /// What was made, counted: "1 stick + 2 buttons + 1 corner button".
    pub(crate) fn counted(&self) -> String {
        let parts = [
            (self.sticks, "stick"),
            (self.pads, "aim pad"),
            (self.looks, "look surface"),
            (self.buttons, "button"),
            (self.corners, "corner button"),
        ];
        let said: Vec<String> = parts
            .iter()
            .filter(|(count, _)| *count > 0)
            .map(|(count, what)| format!("{count} {what}{}", plural(*count)))
            .collect();
        said.join(" + ")
    }

    /// The slots as a project file writes `fingers`, each with what it is for, and what
    /// was left out: what `frost check --explain-touch` prints.
    pub(crate) fn explained(&self) -> String {
        let mut text = String::from(
            "# The touch controls made from the actions. Move one with [input.touch], as\n# `jump = \"left\"` (or \"right\", \"corner\", \"none\"); or copy these into [input] and change them.\n",
        );
        if self.slots.is_empty() {
            text.push_str("fingers = []  # no action has a key a control could stand for\n");
        } else {
            text.push_str("fingers = [\n");
            for (made, why) in self.slots.iter().zip(&self.why) {
                text.push_str(&format!("    {},  # {why}\n", written(made)));
            }
            text.push_str("]\n");
        }
        for left_out in &self.left_out {
            text.push_str(&format!("# left out: {left_out}\n"));
        }
        text
    }
}

/// One slot as a project file writes it.
fn written(slot: &FingerSlot) -> String {
    let [x, y, w, h] = slot.region;
    let mut text = format!("{{ region = {{ x = {x}, y = {y}, w = {w}, h = {h} }}");
    for (key, value) in [("x", &slot.x), ("y", &slot.y), ("press", &slot.press), ("label", &slot.label)] {
        if let Some(value) = value {
            text.push_str(&format!(", {key} = \"{value}\""));
        }
    }
    if let Some(reach) = slot.stick {
        text.push_str(&format!(", stick = {reach}"));
    }
    if slot.player > 0 {
        text.push_str(&format!(", player = {}", slot.player));
    }
    text.push_str(if slot.look { ", look = true }" } else { ", shown = true }" });
    text
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    /// The layout of a project with these lines after its scene.
    fn made(lines: &str) -> Layout {
        Layout::of(&parse(&format!("scene = \"a.toml\"\n{lines}")).unwrap().unwrap())
    }

    /// Each slot as (what it presses or moves, its region).
    fn plan(layout: &Layout) -> Vec<(String, [f32; 4])> {
        let named = |slot: &FingerSlot| {
            [&slot.x, &slot.y, &slot.press].into_iter().flatten().cloned().collect::<Vec<_>>().join("+")
        };
        layout.slots.iter().map(|slot| (named(slot), slot.region)).collect()
    }

    const TWIN: &str = "[input]\nactions = [\"move_x\", \"move_y\", \"jump\", \"fire\", \"pause\"]\n[input.keys]\nmove_x = [{ negative = \"A\", positive = \"D\" }, \"PadLeftX\"]\nmove_y = { negative = \"S\", positive = \"W\" }\njump = [\"Space\", \"PadA\"]\nfire = \"J\"\npause = [\"Escape\", \"PadStart\"]\n";

    #[test]
    fn axes_are_a_stick_on_the_left_buttons_on_the_right_and_a_menu_in_the_corner() {
        let layout = made(TWIN);
        assert_eq!(
            plan(&layout),
            [
                ("pause".to_owned(), [0.75, 0.7, 0.25, 0.3]),
                ("jump".to_owned(), [0.5, -1.0, 0.5, 1.7]),
                ("fire".to_owned(), [0.0, -1.0, 0.5, 1.7]),
                ("move_x+move_y".to_owned(), [-1.0, -1.0, 1.0, 1.7]),
            ]
        );
        assert_eq!(layout.counted(), "1 stick + 2 buttons + 1 corner button");
        let stick = &layout.slots[3];
        assert_eq!(
            (stick.stick, stick.press.as_deref(), stick.shown, stick.generated),
            (Some(REACH), None, true, true)
        );
        assert!(layout.slots.iter().all(|slot| slot.generated && slot.shown && slot.while_node.is_none()));
    }

    /// A first-person game: it looks with the mouse's motion (and a pad's right stick),
    /// walks with a stick and fires with a key. The right half is a look surface, its button
    /// a row above it, and the pad's look stick is left out, saying why.
    #[test]
    fn the_mouse_s_motion_makes_the_right_half_a_look_surface() {
        let layout = made("[input]\nactions = [\"walk_x\", \"walk_y\", \"look_x\", \"look_y\", \"turn_x\", \"turn_y\", \"fire\"]\n[input.keys]\nwalk_x = { negative = \"A\", positive = \"D\" }\nwalk_y = { negative = \"S\", positive = \"W\" }\nlook_x = \"MouseDeltaX\"\nlook_y = \"MouseDeltaY\"\nturn_x = \"PadRightX\"\nturn_y = \"PadRightY\"\nfire = \"J\"\n");
        assert_eq!(layout.counted(), "1 stick + 1 look surface + 1 button");
        let surface = layout.slots.iter().find(|slot| slot.look).expect("a look surface");
        assert_eq!((surface.region, surface.shown, &surface.x), ([0.0, -1.0, 1.0, 1.0], false, &None));
        let fire = layout.slots.iter().find(|slot| slot.press.as_deref() == Some("fire")).unwrap();
        assert_eq!(fire.region, [0.0, 0.0, 1.0, 0.7], "the button a row above the surface");
        let explained = layout.explained();
        assert!(
            explained.contains(
                "{ region = { x = 0, y = -1, w = 1, h = 1 }, look = true },  # a look surface on the right"
            ),
            "{explained}"
        );
        assert!(
            explained.contains("# left out: turn_x and turn_y: the right half is the look surface"),
            "{explained}"
        );
        // Written in a project file, it reads back the same.
        let written = made("[input]\nactions = [\"hold\"]\nfingers = [{ region = { x = 0, y = -1, w = 1, h = 2 }, look = true, press = \"hold\" }]\n");
        assert!(written.slots.is_empty(), "a written slot is the project's, not made");
    }

    #[test]
    fn the_same_file_makes_the_same_controls_every_time() {
        let first = made(TWIN);
        for _ in 0..8 {
            let again = made(TWIN);
            assert_eq!(again.slots, first.slots);
            assert_eq!(again.explained(), first.explained());
        }
    }

    #[test]
    fn an_axis_across_and_one_up_share_a_stick_whatever_their_names() {
        // Embers' names: turn on A and D, walk on W and S.
        let layout = made("[input]\nactions = [\"walk\", \"turn\", \"jump\"]\n[input.keys]\nturn = { negative = \"A\", positive = \"D\" }\nwalk = { negative = \"S\", positive = \"W\" }\njump = \"Space\"\n");
        let stick = layout.slots.iter().find(|slot| slot.stick.is_some()).unwrap();
        assert_eq!((stick.x.as_deref(), stick.y.as_deref()), (Some("turn"), Some("walk")));
        // One axis alone is a stick of one way: a paddle's, or a platformer's run.
        let paddle = made("[input]\nactions = [\"move\", \"launch\"]\n[input.keys]\nmove = { negative = \"Left\", positive = \"Right\" }\nlaunch = \"Space\"\n");
        let stick = paddle.slots.iter().find(|slot| slot.stick.is_some()).unwrap();
        assert_eq!((stick.x.as_deref(), stick.y.as_deref()), (Some("move"), None));
        assert_eq!(paddle.counted(), "1 stick + 1 button");
        assert_eq!(
            plan(&paddle)[0],
            ("launch".to_owned(), [0.0, -1.0, 1.0, 1.7]),
            "one button: the whole right half"
        );
    }

    #[test]
    fn two_players_on_one_screen_get_a_stick_each() {
        // Pong: one action, one player on W and S and the other on the arrows.
        let layout = made("[input]\nactions = [\"move\"]\nplayers = 2\n[input.keys]\nmove = [{ negative = \"S\", positive = \"W\" }, { player = 1, negative = \"Down\", positive = \"Up\" }]\n");
        let sticks: Vec<_> =
            layout.slots.iter().map(|slot| (slot.player, slot.y.as_deref(), slot.region[0])).collect();
        assert_eq!(sticks, [(1, Some("move"), 0.0), (0, Some("move"), -1.0)]);
    }

    #[test]
    fn a_pointer_with_a_mouse_button_is_an_aim_pad_on_the_right() {
        // The shooter template: aimed with the pointer, fired with MouseLeft.
        let layout = made("[input]\nactions = [\"move_x\", \"move_y\", \"aim_x\", \"aim_y\", \"fire\", \"pause\", \"start\"]\npointer = { x = \"aim_x\", y = \"aim_y\" }\n[input.keys]\nmove_x = { negative = \"A\", positive = \"D\" }\nmove_y = { negative = \"S\", positive = \"W\" }\nfire = \"MouseLeft\"\npause = [\"P\", \"Escape\"]\nstart = [\"Space\", \"Enter\"]\n");
        assert_eq!(layout.counted(), "1 stick + 1 aim pad + 1 corner button", "START is not needed in play");
        assert!(layout.explained().contains("start = \"corner\"` brings it back"));
        let pad = layout.slots.iter().find(|slot| slot.x.as_deref() == Some("aim_x")).unwrap();
        assert_eq!(
            (pad.stick, pad.press.as_deref(), pad.region),
            (None, Some("fire"), [0.0, -1.0, 1.0, 1.7])
        );
    }

    #[test]
    fn one_line_moves_a_control_or_takes_it_away() {
        let moved = made(&format!(
            "{TWIN}[input.touch]\njump = \"left\"\nfire = \"corner\"\npause = \"none\"\nmove_x = \"right\"\n"
        ));
        assert_eq!(
            plan(&moved),
            [
                ("fire".to_owned(), [0.75, 0.7, 0.25, 0.3]),
                ("jump".to_owned(), [-1.0, -1.0, 1.0, 1.7]),
                ("move_x+move_y".to_owned(), [0.0, -1.0, 1.0, 1.7]),
            ]
        );
        let tinted = parse(&format!("scene = \"a.toml\"\n{TWIN}[input.touch]\ntint = \"#88c0d0\"\n"))
            .unwrap()
            .unwrap();
        assert_eq!(tinted.controls.color, 0x88c0d0, "one line colours them");
        assert!(parse(&format!("scene = \"a.toml\"\n{TWIN}[input.touch]\ntint = \"teal\"\n")).is_err());
        let wrong = parse(&format!("scene = \"a.toml\"\n{TWIN}[input.touch]\njump = \"up\"\n")).unwrap_err();
        assert!(wrong.to_string().contains("input.touch.jump"), "{wrong}");
        let unknown =
            parse(&format!("scene = \"a.toml\"\n{TWIN}[input.touch]\nfly = \"left\"\n")).unwrap_err();
        assert!(unknown.to_string().contains("input.touch.fly"), "{unknown}");
    }

    #[test]
    fn a_menu_s_accept_is_a_corner_button_only_while_a_menu_shows() {
        let layout = made("[input]\nactions = [\"jump\", \"pause\", \"accept\", \"restart\"]\n[input.keys]\njump = \"Space\"\npause = \"Escape\"\naccept = \"Enter\"\nrestart = \"R\"\n[ui]\naccept = \"accept\"\nback = \"pause\"\n");
        let corners: Vec<_> = layout
            .slots
            .iter()
            .filter(|slot| slot.corner)
            .map(|slot| (slot.press.clone().unwrap(), slot.while_menu))
            .collect();
        assert_eq!(
            corners,
            [("pause".to_owned(), false), ("accept".to_owned(), true)],
            "restart is left out"
        );
        let asked = made("[input]\nactions = [\"restart\"]\n[input.keys]\nrestart = \"R\"\n[input.touch]\nrestart = \"corner\"\n");
        assert_eq!(asked.counted(), "1 corner button");
    }

    #[test]
    fn many_buttons_fill_a_half_then_the_corners() {
        let names = ["a1", "a2", "a3", "a4", "a5", "a6"];
        let keys: String = names
            .iter()
            .zip(["J", "K", "L", "U", "I", "O"])
            .map(|(name, key)| format!("{name} = \"{key}\"\n"))
            .collect();
        let layout = made(&format!("[input]\nactions = {names:?}\n[input.keys]\n{keys}"));
        assert_eq!(layout.counted(), "4 buttons + 2 corner buttons");
        let regions: Vec<_> = layout.slots.iter().map(|slot| slot.region).collect();
        assert_eq!(
            regions[2..],
            [
                [0.5, -1.0, 0.5, 0.85],
                [0.0, -1.0, 0.5, 0.85],
                [0.5, -0.15, 0.5, 0.85],
                [0.0, -0.15, 0.5, 0.85]
            ]
        );
    }

    #[test]
    fn an_action_with_no_key_or_only_the_mouse_gets_nothing() {
        let layout = made("[input]\nactions = [\"thumb\", \"click\", \"wheel\"]\n[input.keys]\nclick = \"MouseLeft\"\nwheel = \"MouseWheel\"\n");
        assert!(layout.slots.is_empty());
        assert!(layout.explained().contains("fingers = []"));
    }

    #[test]
    fn written_fingers_are_kept_and_an_empty_list_means_none() {
        let slot =
            "fingers = [{ region = { x = -1, y = -1, w = 2, h = 2 }, press = \"jump\" }]\n[input.keys]";
        let own =
            parse(&format!("scene = \"a.toml\"\n{}", TWIN.replace("[input.keys]", slot))).unwrap().unwrap();
        assert_eq!(own.fingers.len(), 1);
        assert!(!own.fingers[0].generated);
        let none = parse(&format!(
            "scene = \"a.toml\"\n{}",
            TWIN.replace("[input.keys]", "fingers = []\n[input.keys]")
        ))
        .unwrap()
        .unwrap();
        assert!(none.fingers.is_empty());
        let made = parse(&format!("scene = \"a.toml\"\n{TWIN}")).unwrap().unwrap();
        assert_eq!(made.fingers.len(), 4, "no `fingers`: made from the actions");
    }
}
