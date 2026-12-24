//! The `[input]` table of a project file: the actions, the players, the keys, the
//! pointer and the finger slots that drive them, a recording and the saves it starts from.

use toml::de::DeValue;

use super::{find, Item, Project, ProjectError, Reader};

/// The most players a game may have input for.
pub(super) const MOST_PLAYERS: u64 = 16;

/// The most finger slots a game may have.
const MOST_SLOTS: usize = 8;

/// One finger slot: a part of the frame a finger takes the slot in, and the three actions
/// it drives while it holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct FingerSlot {
    /// Where a finger takes the slot: `[x, y, w, h]`, the corner nearest -1, -1 and the
    /// size, in the units of the slot's place (-1 to 1 across the frame, y up).
    pub region: [f32; 4],
    /// The action that holds the finger's place across the frame, -1 at the left edge;
    /// for a stick, its way across. `None` for a button, which has a press only.
    pub x: Option<String>,
    /// The action that holds its place up the frame, -1 at the bottom edge; for a stick,
    /// its way up.
    pub y: Option<String>,
    /// The button action that is 1 while the slot's finger is down. A stick or a place
    /// may have none.
    pub press: Option<String>,
    /// A stick: `x` and `y` are the finger's way from where it came down, over this many
    /// of the frame's heights, held inside a circle of 1.
    pub stick: Option<f32>,
    /// A look surface: its finger's way is the mouse's motion (`MouseDeltaX`,
    /// `MouseDeltaY`, in the frame's pixels), as a first-person game looks by dragging on a
    /// touch screen. It has no `x` or `y`; a `press` is held while the finger is down.
    pub look: bool,
    /// The player draws the slot over the game (not as entities: nothing of the world).
    pub shown: bool,
    /// What a drawn button says: its press's action's name when left out.
    pub label: Option<String>,
    /// The slot is there (drawn and taking a finger) only while the entity of this name
    /// is a shown interface node (`while_shown`), or only while it is not
    /// (`while_hidden`, `false`): a title's panel, say. Always there with neither.
    pub while_node: Option<(String, bool)>,
    /// The player whose actions they are.
    pub player: u8,
    /// Made from the actions (`touch.rs`), not written in the project: drawn once a finger
    /// touches the screen, or from the start on a phone, and never taking a finger that
    /// comes down on a shown interface node.
    pub generated: bool,
    /// A made corner button: the player moves it clear of what the screen shows.
    pub corner: bool,
    /// A made button of the interface's (its accept or back): there only while a menu's
    /// button is shown.
    pub while_menu: bool,
}

/// How the player draws the shown finger slots: `[input] controls`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlsLook {
    /// Their colour, 0xRRGGBB.
    pub color: u32,
    /// How much they cover at rest, 0 to 1; pressed, nearly twice as much.
    pub alpha: f32,
    /// A button's width in points, the system's units of a thumb's size (a pixel on an
    /// older screen, two or three on a phone's); a stick's ring is 1.75 times it.
    pub size: f32,
}

impl Default for ControlsLook {
    fn default() -> Self {
        Self { color: 0xffffff, alpha: 0.35, size: 64.0 }
    }
}

/// The two actions that hold where the pointer is, and whose they are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PointerBinding {
    /// The action that is -1 with the pointer at the frame's left edge and 1 at its right.
    pub x: String,
    /// The action that is -1 with the pointer at the frame's bottom edge and 1 at its top.
    pub y: String,
    /// The player they are set for.
    pub player: u8,
}

/// One action's keys, as the project file wrote them. The names are not checked here:
/// the crate that owns the keyboard knows which names are keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyBinding {
    /// The input action the keys drive.
    pub action: String,
    /// The player whose action it is.
    pub player: u8,
    /// For an axis, the name of the key that pushes it towards -1. `None` for a button.
    pub negative: Option<String>,
    /// The name of the button's key, or of the key that pushes an axis towards 1.
    pub positive: String,
    /// The 1-based line of the project file the binding is on.
    pub line: Option<usize>,
}

impl KeyBinding {
    /// Whether it gives its action a way between -1 and 1 and not a press: two keys, a
    /// stick, or the mouse's motion.
    #[cfg(feature = "protocol")]
    pub(crate) fn is_axis(&self) -> bool {
        self.negative.is_some()
            || frost_platform::Stick::named(&self.positive).is_some()
            || frost_platform::Relative::named(&self.positive).is_some()
    }

    /// Whether the binding is of the key named `key`: as a button, or as either end of an
    /// axis. A game with a binding of `"Back"` is handed Android's Back as a key, and
    /// its apk says so (`frost export android`).
    pub fn is_of(&self, key: &str) -> bool {
        self.positive == key || self.negative.as_deref() == Some(key)
    }
}

/// Which of `actions` are bound to the pointer's motion (`MouseWheel`, `MouseDeltaX` and
/// the like) by `keys`: their values have no end, in a recording as in play.
pub(crate) fn unbounded(actions: &[String], keys: &[KeyBinding]) -> Vec<bool> {
    let free = |action: &String| {
        keys.iter().any(|bound| {
            bound.action == *action
                && bound.negative.is_none()
                && frost_platform::Relative::named(&bound.positive).is_some()
        })
    };
    actions.iter().map(free).collect()
}

/// Which of `actions` are bound to the pointer's motion and to nothing else. What they are at
/// a step is how far it went in that step, not where something is held: one that came too late
/// is no motion, never the one before again (`net/rollback.rs`, `net/relay/clock.rs`).
#[cfg(feature = "net")]
pub(crate) fn motions(actions: &[String], keys: &[KeyBinding]) -> Vec<bool> {
    let mut motions = unbounded(actions, keys);
    for (action, motion) in actions.iter().zip(&mut motions) {
        let mut bound = keys.iter().filter(|bound| bound.action == *action);
        *motion &= bound.all(|bound| frost_platform::Relative::named(&bound.positive).is_some());
    }
    motions
}

impl Reader<'_> {
    /// Reads the `[input]` table into `project`.
    pub(super) fn input(&self, item: Item<'_, '_>, project: &mut Project) -> Result<(), ProjectError> {
        let input = self.table("input", item)?;
        self.only(input, "input.", &super::keys::names(super::keys::INPUT))?;
        if let Some(item) = find(input, "actions") {
            project.actions = self.strings("input.actions", item)?;
            // A recorded stretch is a table of actions beside these two keys.
            if let Some(at) = project.actions.iter().position(|name| name == "steps" || name == "player") {
                let list = item.get_ref().as_array().expect("read as a list above");
                return Err(ProjectError::BadValue {
                    path: format!("input.actions[{at}]"),
                    problem: format!(
                        "is \"{}\", which a recording uses for its own key. Give the action another name.",
                        project.actions[at]
                    ),
                    line: self.line(list[at].span().start),
                });
            }
        }
        if let Some(item) = find(input, "players") {
            project.players =
                self.whole("input.players", item, 1, MOST_PLAYERS, "the number of players")? as u8;
        }
        // The keys first: an action bound to the pointer's motion is recorded with no end.
        if let Some(item) = find(input, "keys") {
            project.keys = self.keys(item, &project.actions, project.players)?;
        }
        match find(input, "recording") {
            Some(item) if item.get_ref().is_str() => {
                project.recording_file = Some(self.string("input.recording", item)?);
            }
            Some(item) => {
                let free = unbounded(&project.actions, &project.keys);
                project.recording = self.recording(item, &project.actions, project.players, &free)?;
            }
            None => {}
        }
        if let Some(item) = find(input, "saves") {
            project.saves = self.saves("input.saves", item)?;
        }
        if let Some(item) = find(input, "activity") {
            project.activity = self.activity("input.activity", item)?;
        }
        if let Some(item) = find(input, "reloads") {
            project.reloads = self.reloads("input.reloads", item)?;
        }
        if let Some(item) = find(input, "frame") {
            project.recorded_frame = Some(self.frame("input.frame", item)?);
        }
        if let Some(item) = find(input, "safe") {
            project.recorded_safe = Some(self.insets("input.safe", item)?);
        }
        if let Some(item) = find(input, "pointer") {
            project.pointer = Some(self.pointer(item, &project.actions, project.players)?);
        }
        if let Some(item) = find(input, "controls") {
            project.controls = self.controls(item)?;
        }
        if let Some(item) = find(input, "fingers") {
            project.fingers = self.fingers(item, &project.actions, project.players)?;
            project.fingers_written = true;
        }
        if let Some(item) = find(input, "touch") {
            let tint;
            (project.touch, tint) = self.touch(item, &project.actions)?;
            if let Some(tint) = tint {
                project.controls.color = tint;
            }
        }
        Ok(())
    }

    /// `input.fingers`: a list of slots, each a region and three declared actions.
    fn fingers(
        &self,
        item: Item<'_, '_>,
        actions: &[String],
        players: u8,
    ) -> Result<Vec<FingerSlot>, ProjectError> {
        let expected = "a list of finger slots: [{ region = { x = -1, y = -1, w = 1, h = 2 }, x = \"move_x\", y = \"move_y\", press = \"touch\" }], a stick with `stick = 0.2` too (and no `press` if nothing needs one), a button with a region and a press only";
        let list = item.get_ref().as_array().ok_or_else(|| self.wrong("input.fingers", expected, item))?;
        if list.len() > MOST_SLOTS {
            return Err(ProjectError::BadValue {
                path: "input.fingers".to_owned(),
                problem: format!("has {} slots; a game may have at most {MOST_SLOTS}.", list.len()),
                line: self.line(item.span().start),
            });
        }
        let mut slots = Vec::new();
        for (at, slot) in list.iter().enumerate() {
            let path = format!("input.fingers[{at}]");
            let table = slot.get_ref().as_table().ok_or_else(|| self.wrong(&path, expected, slot))?;
            self.only(table, &format!("{path}."), &super::keys::names(super::keys::FINGER))?;
            let action = |name: &str| {
                let at = format!("{path}.{name}");
                let found = find(table, name).ok_or_else(|| self.wrong(&path, expected, slot))?;
                let action = self.string(&at, found)?;
                let problem =
                    format!("is \"{action}\", which is not an action. List it in `actions` under `[input]`.");
                let unknown =
                    ProjectError::BadValue { path: at, problem, line: self.line(found.span().start) };
                actions.contains(&action).then_some(action).ok_or(unknown)
            };
            let region_expected =
                "the part of the frame a finger takes the slot in: { x = -1, y = -1, w = 1, h = 2 }";
            let region_item = find(table, "region").ok_or_else(|| self.wrong(&path, expected, slot))?;
            let region_path = format!("{path}.region");
            let region = region_item
                .get_ref()
                .as_table()
                .ok_or_else(|| self.wrong(&region_path, region_expected, region_item))?;
            self.only(region, &format!("{region_path}."), &super::keys::names(super::keys::REGION))?;
            let mut part = [0.0; 4];
            for (place, name) in part.iter_mut().zip(["x", "y", "w", "h"]) {
                let found = find(region, name)
                    .ok_or_else(|| self.wrong(&region_path, region_expected, region_item))?;
                *place = self.number(&format!("{region_path}.{name}"), found)?;
            }
            if part[2] <= 0.0 || part[3] <= 0.0 {
                return Err(ProjectError::BadValue {
                    path: region_path,
                    problem: "has no room: give it a `w` and an `h` above 0 (the whole frame is 2 across and 2 up).".to_owned(),
                    line: self.line(region_item.span().start),
                });
            }
            let player = self.player(&path, table, players)?;
            // A button has a press and no place; a slot with a place has both of its parts.
            let (x, y) = match (find(table, "x").is_some(), find(table, "y").is_some()) {
                (true, true) => (Some(action("x")?), Some(action("y")?)),
                (false, false) => (None, None),
                _ => return Err(self.wrong(&path, expected, slot)),
            };
            let stick = match find(table, "stick") {
                None => None,
                Some(found) => {
                    let radius = self.number(&format!("{path}.stick"), found)?;
                    if radius <= 0.0 || x.is_none() {
                        return Err(ProjectError::BadValue {
                            path: format!("{path}.stick"),
                            problem: "is how far a thumb goes for a full push, in the frame's heights: a number above 0, on a slot with `x` and `y`, like `stick = 0.2`.".to_owned(),
                            line: self.line(found.span().start),
                        });
                    }
                    Some(radius)
                }
            };
            let look = match find(table, "look") {
                None => false,
                Some(found) => {
                    let look = found
                        .get_ref()
                        .as_bool()
                        .ok_or_else(|| self.wrong(&format!("{path}.look"), "true or false", found))?;
                    if look && x.is_some() {
                        return Err(ProjectError::BadValue {
                            path: format!("{path}.look"),
                            problem: "is a look surface, whose finger's way is the mouse's motion: it has no `x` and `y`.".to_owned(),
                            line: self.line(found.span().start),
                        });
                    }
                    look
                }
            };
            let shown = match find(table, "shown") {
                None => false,
                Some(found) => found
                    .get_ref()
                    .as_bool()
                    .ok_or_else(|| self.wrong(&format!("{path}.shown"), "true or false", found))?,
            };
            let label =
                find(table, "label").map(|found| self.string(&format!("{path}.label"), found)).transpose()?;
            let while_node = match (find(table, "while_shown"), find(table, "while_hidden")) {
                (Some(_), Some(found)) => {
                    return Err(ProjectError::BadValue {
                        path: format!("{path}.while_hidden"),
                        problem: "is beside `while_shown`: a slot is there while one node is shown, or while it is not, not both.".to_owned(),
                        line: self.line(found.span().start),
                    })
                }
                (Some(found), None) => Some((self.string(&format!("{path}.while_shown"), found)?, true)),
                (None, Some(found)) => Some((self.string(&format!("{path}.while_hidden"), found)?, false)),
                (None, None) => None,
            };
            // A place or a stick may go without a press; a button is its press.
            let press = match (find(table, "press"), &x) {
                (None, Some(_)) => None,
                (None, None) if look => None,
                _ => Some(action("press")?),
            };
            let generated = false;
            slots.push(FingerSlot {
                region: part,
                x,
                y,
                press,
                stick,
                look,
                shown,
                label,
                while_node,
                player,
                generated,
                corner: false,
                while_menu: false,
            });
        }
        Ok(slots)
    }

    /// `[input.touch]`: where a made control goes, by action: "left", "right", "corner"
    /// or "none" (`touch.rs`); and `tint = "#88c0d0"`, the controls' colour.
    fn touch(&self, item: Item<'_, '_>, actions: &[String]) -> Result<(Places, Option<u32>), ProjectError> {
        let mut places = Vec::new();
        let mut tint = None;
        for (action, place) in self.table("input.touch", item)? {
            let path = format!("input.touch.{}", action.get_ref());
            if action.get_ref() == "tint" && !actions.iter().any(|name| name == "tint") {
                let written = self.string(&path, place)?;
                let hex = written.strip_prefix('#').filter(|hex| hex.len() == 6);
                let colour = hex.and_then(|hex| u32::from_str_radix(hex, 16).ok());
                tint = Some(colour.ok_or_else(|| ProjectError::BadValue {
                    path,
                    problem: format!(
                        "is \"{written}\", but is the controls' colour as \"#rrggbb\", like \"#88c0d0\"."
                    ),
                    line: self.line(place.span().start),
                })?);
                continue;
            }
            if !actions.iter().any(|name| name == &**action.get_ref()) {
                let line = self.line(action.span().start);
                return Err(ProjectError::UnknownKey { path, allowed: actions.to_vec(), line });
            }
            let word = self.string(&path, place)?;
            let place = super::touch::Place::named(&word).ok_or_else(|| ProjectError::BadValue {
                path: path.clone(),
                problem: format!("is \"{word}\", but must be \"left\" or \"right\" (the half its button or stick is on), \"corner\" (a small button at the top) or \"none\" (no control)."),
                line: self.line(place.span().start),
            })?;
            places.push((action.get_ref().to_string(), place));
        }
        Ok((places, tint))
    }

    /// `input.controls`: how the shown finger slots look, `{ color, alpha, size }`, each
    /// left out as [`ControlsLook::default`].
    fn controls(&self, item: Item<'_, '_>) -> Result<ControlsLook, ProjectError> {
        let table = self.table("input.controls", item)?;
        self.only(table, "input.controls.", &super::keys::names(super::keys::CONTROLS))?;
        let mut look = ControlsLook::default();
        if let Some(found) = find(table, "color") {
            look.color =
                self.whole("input.controls.color", found, 0, 0xff_ffff, "a colour (0xRRGGBB)")? as u32;
        }
        if let Some(found) = find(table, "alpha") {
            look.alpha = self.number("input.controls.alpha", found)?;
            if !(0.0..=1.0).contains(&look.alpha) {
                return Err(ProjectError::BadValue {
                    path: "input.controls.alpha".to_owned(),
                    problem: "is how much the controls cover at rest: 0 (not drawn) to 1.".to_owned(),
                    line: self.line(found.span().start),
                });
            }
        }
        if let Some(found) = find(table, "size") {
            look.size =
                self.whole("input.controls.size", found, 24, 200, "a button's width in points")? as f32;
        }
        Ok(look)
    }

    fn keys(
        &self,
        item: Item<'_, '_>,
        actions: &[String],
        players: u8,
    ) -> Result<Vec<KeyBinding>, ProjectError> {
        let mut bindings = Vec::new();
        for (action, bound) in self.table("input.keys", item)? {
            let path = format!("input.keys.{}", action.get_ref());
            let line = self.line(action.span().start);
            if !actions.iter().any(|name| name == &**action.get_ref()) {
                return Err(ProjectError::UnknownKey { path, allowed: actions.to_vec(), line });
            }
            let action = action.get_ref().to_string();
            match bound.get_ref() {
                DeValue::Array(list) => {
                    for (at, bound) in list.iter().enumerate() {
                        let line = self.line(bound.span().start);
                        bindings.push(self.binding(
                            &format!("{path}[{at}]"),
                            &action,
                            bound,
                            players,
                            line,
                        )?);
                    }
                }
                _ => bindings.push(self.binding(&path, &action, bound, players, line)?),
            }
        }
        Ok(bindings)
    }

    /// `input.pointer`: two declared actions, and whose they are.
    fn pointer(
        &self,
        item: Item<'_, '_>,
        actions: &[String],
        players: u8,
    ) -> Result<PointerBinding, ProjectError> {
        let expected = "the two actions that hold the pointer's place: { x = \"aim_x\", y = \"aim_y\" }";
        let wrong = || self.wrong("input.pointer", expected, item);
        let table = item.get_ref().as_table().ok_or_else(wrong)?;
        self.only(table, "input.pointer.", &super::keys::names(super::keys::POINTER))?;
        let action = |name: &str| {
            let path = format!("input.pointer.{name}");
            let found = find(table, name).ok_or_else(wrong)?;
            let action = self.string(&path, found)?;
            let problem =
                format!("is \"{action}\", which is not an action. List it in `actions` under `[input]`.");
            let unknown = ProjectError::BadValue { path, problem, line: self.line(found.span().start) };
            actions.contains(&action).then_some(action).ok_or(unknown)
        };
        let player = self.player("input.pointer", table, players)?;
        Ok(PointerBinding { x: action("x")?, y: action("y")?, player })
    }

    /// One binding: a key name, or a table with `key` or with `negative` and `positive`.
    fn binding(
        &self,
        path: &str,
        action: &str,
        bound: Item<'_, '_>,
        players: u8,
        line: Option<usize>,
    ) -> Result<KeyBinding, ProjectError> {
        let action = action.to_owned();
        let table = match bound.get_ref() {
            DeValue::String(key) => {
                return Ok(KeyBinding { action, player: 0, negative: None, positive: key.to_string(), line })
            }
            DeValue::Table(table) => table,
            _ => {
                let expected = "a key name in quotes, or { negative = \"A\", positive = \"D\" }";
                return Err(self.wrong(path, expected, bound));
            }
        };
        self.only(table, &format!("{path}."), &super::keys::names(super::keys::BOUND))?;
        let player = self.player(path, table, players)?;
        let named = |name: &str| find(table, name).map(|key| self.string(&format!("{path}.{name}"), key));
        let (negative, positive) = match (named("key"), named("negative"), named("positive")) {
            (Some(key), None, None) => (None, key?),
            (None, Some(negative), Some(positive)) => (Some(negative?), positive?),
            (None, _, _) => {
                return Err(self.wrong(path, "an axis with both `negative` and `positive` key names", bound))
            }
            (Some(_), _, _) => {
                let expected = "either `key` for a button, or `negative` and `positive` for an axis";
                return Err(self.wrong(path, expected, bound));
            }
        };
        Ok(KeyBinding { action, player, negative, positive, line })
    }
}

/// `[input.touch]`'s places, by action.
type Places = Vec<(String, super::touch::Place)>;

/// A key an action gets by its name: `(negative, positive)` for an axis.
type Bound = (Option<&'static str>, &'static str);

/// The keys an action gets by its name when `[input.keys]` binds it to nothing: the
/// conventions every game of a kind has, so a game may declare `actions` and no keys.
/// Each is `(negative, positive)` for an axis, `(None, key)` for a button.
const NAMED_KEYS: &[(&[&str], &[Bound])] = &[
    (
        &["move_x", "x", "horizontal", "steer", "turn", "strafe"],
        &[(Some("A"), "D"), (Some("Left"), "Right"), (None, "PadLeftX")],
    ),
    (
        &["move_y", "y", "vertical", "walk", "forward", "throttle"],
        &[(Some("S"), "W"), (Some("Down"), "Up"), (None, "PadLeftY")],
    ),
    (&["jump"], &[(None, "Space"), (None, "PadA")]),
    (&["fire", "shoot", "attack"], &[(None, "J"), (None, "PadX")]),
    (&["use", "interact", "action"], &[(None, "E"), (None, "PadY")]),
    (&["dash", "run", "sprint"], &[(None, "ShiftLeft"), (None, "PadB")]),
    (&["pause", "menu"], &[(None, "Escape"), (None, "PadStart"), (None, "Back")]),
    (&["start"], &[(None, "Enter"), (None, "PadStart")]),
    (&["accept", "confirm"], &[(None, "Enter"), (None, "PadA")]),
    (&["back", "cancel"], &[(None, "Backspace"), (None, "PadB"), (None, "Back")]),
];

/// Gives each of `project`'s actions that `[input.keys]` leaves unbound, and that is not
/// the pointer's, the keys its name has by convention ([`NAMED_KEYS`]), for player 0.
/// Returns the actions given keys.
pub(super) fn named_keys(project: &mut super::Project) -> Vec<String> {
    let mut given = Vec::new();
    for action in &project.actions {
        let pointed =
            project.pointer.as_ref().is_some_and(|pointer| pointer.x == *action || pointer.y == *action);
        if pointed || project.keys.iter().any(|bound| bound.action == *action) {
            continue;
        }
        let Some((_, keys)) = NAMED_KEYS.iter().find(|(names, _)| names.contains(&action.as_str())) else {
            continue;
        };
        for (negative, positive) in *keys {
            project.keys.push(KeyBinding {
                action: action.clone(),
                player: 0,
                negative: negative.map(str::to_owned),
                positive: (*positive).to_owned(),
                line: None,
            });
        }
        given.push(action.clone());
    }
    if let Some(action) = back_to(project) {
        project.keys.push(KeyBinding {
            action: action.clone(),
            player: 0,
            negative: None,
            positive: "Back".to_owned(),
            line: None,
        });
        given.push(format!("Back to {action}"));
    }
    given
}

/// The action a phone's Back is added to, when the project binds `Back` to nothing:
/// the first of its actions named `pause` or `menu` that has keys, else the action its
/// `[ui] back` names, else one named `back` or `cancel`. A game that rebinds its pause keys
/// (a 2D port: Escape, P, PadStart) then pauses on Back, where the system would end its run.
fn back_to(project: &super::Project) -> Option<String> {
    let bound = |key: &str| {
        project.keys.iter().any(|binding| binding.positive == key || binding.negative.as_deref() == Some(key))
    };
    if bound("Back") {
        return None;
    }
    let keyed = |action: &String| project.keys.iter().any(|binding| binding.action == *action);
    let named = |names: &[&str]| {
        project.actions.iter().find(|action| names.contains(&action.as_str()) && keyed(action))
    };
    let ui =
        project.ui.as_ref().map(|ui| &ui.back).filter(|back| project.actions.contains(back) && keyed(back));
    named(&["pause", "menu"]).or(ui).or_else(|| named(&["back", "cancel"])).cloned()
}

impl Reader<'_> {
    /// Four insets of the frame, left, right, top and bottom, in its units, each 0 or more:
    /// `[input] safe = [62, 62, 0, 21]`.
    pub(super) fn insets(&self, path: &str, item: Item<'_, '_>) -> Result<[f32; 4], ProjectError> {
        let expected = "four numbers, the safe part's distance in from the frame's left, right, top and bottom: [62, 62, 0, 21]";
        let list = item.get_ref().as_array().filter(|list| list.len() == 4);
        let list = list.ok_or_else(|| self.wrong(path, expected, item))?;
        let mut insets = [0.0; 4];
        for (at, inset) in insets.iter_mut().enumerate() {
            *inset = self.number(&format!("{path}[{at}]"), &list[at])?;
            if *inset < 0.0 {
                return Err(ProjectError::BadValue {
                    path: format!("{path}[{at}]"),
                    problem: "is below 0: an inset is how far in the safe part begins.".to_owned(),
                    line: self.line(list[at].span().start),
                });
            }
        }
        Ok(insets)
    }
}
