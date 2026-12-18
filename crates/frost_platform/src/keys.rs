//! Keys, mouse buttons and a gamepad's buttons and sticks, and the bindings that turn what
//! is held into values for input actions.

use frost_core::ActionId;

use crate::error::PlatformError;

/// The keys with a word for a name, after the 26 letters and the 10 digits: four keys,
/// the four arrows, the pointer's buttons, a gamepad's buttons in the order of the web's
/// standard gamepad, then the rest of a keyboard: editing and paging keys, F1 to F12, the
/// modifiers left and right, punctuation and the number pad, each named as a browser's
/// `KeyboardEvent.code` names its position. Last, a phone's key: Android's `Back`, its
/// button or a swipe in from the screen's edge, which no keyboard has.
pub(crate) const NAMED: [&str; 81] = [
    "Space",
    "Enter",
    "Tab",
    "Escape",
    "Left",
    "Right",
    "Up",
    "Down",
    "MouseLeft",
    "MouseRight",
    "MouseMiddle",
    "PadA",
    "PadB",
    "PadX",
    "PadY",
    "PadL1",
    "PadR1",
    "PadL2",
    "PadR2",
    "PadSelect",
    "PadStart",
    "PadL3",
    "PadR3",
    "PadUp",
    "PadDown",
    "PadLeft",
    "PadRight",
    "PageUp",
    "PageDown",
    "Home",
    "End",
    "Insert",
    "Delete",
    "Backspace",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "ShiftLeft",
    "ShiftRight",
    "ControlLeft",
    "ControlRight",
    "AltLeft",
    "AltRight",
    "CapsLock",
    "BracketLeft",
    "BracketRight",
    "Semicolon",
    "Quote",
    "Comma",
    "Period",
    "Slash",
    "Backslash",
    "Minus",
    "Equal",
    "Backquote",
    "Numpad0",
    "Numpad1",
    "Numpad2",
    "Numpad3",
    "Numpad4",
    "Numpad5",
    "Numpad6",
    "Numpad7",
    "Numpad8",
    "Numpad9",
    "NumpadAdd",
    "NumpadSubtract",
    "NumpadMultiply",
    "NumpadDivide",
    "NumpadDecimal",
    "NumpadEnter",
    "Back",
];

/// The key name a mistyped one most likely meant: a common other name for it (`"Shift"`,
/// `"Ctrl"`, `"Esc"`, `"PgUp"`), the same name in other case, or the name one or two
/// letters away. None when nothing is that near.
pub(crate) fn nearest(name: &str) -> Option<String> {
    const ALSO: [(&str, &str); 24] = [
        ("rightarrow", "Right"),
        ("leftarrow", "Left"),
        ("uparrow", "Up"),
        ("downarrow", "Down"),
        ("arrowright", "Right"),
        ("arrowleft", "Left"),
        ("arrowup", "Up"),
        ("arrowdown", "Down"),
        ("shift", "ShiftLeft"),
        ("ctrl", "ControlLeft"),
        ("control", "ControlLeft"),
        ("alt", "AltLeft"),
        ("option", "AltLeft"),
        ("esc", "Escape"),
        ("return", "Enter"),
        ("spacebar", "Space"),
        ("del", "Delete"),
        ("ins", "Insert"),
        ("pgup", "PageUp"),
        ("pgdn", "PageDown"),
        ("pagedn", "PageDown"),
        ("backbutton", "Back"),
        ("capslk", "CapsLock"),
        ("grave", "Backquote"),
    ];
    let folded = name.to_lowercase().replace([' ', '_', '-'], "");
    if let Some((_, meant)) = ALSO.iter().find(|(also, _)| *also == folded) {
        return Some((*meant).to_owned());
    }
    // Two letters or fewer are too short to be a name mistyped.
    if folded.chars().count() < 3 {
        return None;
    }
    let names =
        Key::all().map(Key::name).chain(STICKS.iter().chain(&RELATIVE).map(|name| (*name).to_owned()));
    let mut best: Option<(usize, String)> = None;
    for known in names {
        let distance = frost_core::meant::distance(&folded, &known);
        if distance <= 2 && best.as_ref().is_none_or(|(least, _)| distance < *least) {
            best = Some((distance, known));
        }
    }
    best.filter(|(_, known)| known != name).map(|(_, known)| known)
}

/// A gamepad's sticks, each direction an axis from -1 to 1: right and up are 1.
const STICKS: [&str; 4] = ["PadLeftX", "PadLeftY", "PadRightX", "PadRightY"];

/// The pointer's motion, read as axes that are not held to -1 to 1: the wheel's notches
/// down and across, and how far the pointer moved across and up, in pixels of the frame.
const RELATIVE: [&str; 4] = ["MouseWheel", "MouseWheelX", "MouseDeltaX", "MouseDeltaY"];

/// A stick at rest reads a little off zero. Below this it is 0, and the rest of its
/// travel is stretched to cover 0 to 1.
const DEAD: f32 = 0.2;

/// A physical key on the keyboard, named by what a US keyboard prints on it, or a button
/// of the pointer: `"MouseLeft"` is the mouse's main button and also a finger on a touch
/// screen. A gamepad's buttons are keys as well, named for a pad with A at the bottom:
/// `"PadA"`, `"PadStart"`, `"PadUp"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key(u8);

impl Key {
    /// The pointer's buttons: left, right, middle.
    #[cfg(not(target_os = "emscripten"))]
    pub(crate) const BUTTONS: [Self; 3] = [Key(44), Key(45), Key(46)];

    /// Android's Back: the button, or a swipe in from the screen's edge. The system
    /// answers it itself (it finishes the activity, as leaving the game) unless the game binds it
    /// ([`crate::App::takes`]); no other system has the key.
    pub const BACK: Self = Key(26 + 10 + NAMED.len() as u8 - 1);

    /// How many keys there are: letters, digits and the named ones, buttons among them.
    pub(crate) const COUNT: u8 = 26 + 10 + NAMED.len() as u8;

    /// Looks a key up by name: `"A"` to `"Z"`, `"0"` to `"9"`, or a word such as
    /// `"Space"`. Names are written exactly so; `"a"` and `"space"` are not names.
    pub fn named(name: &str) -> Result<Self, PlatformError> {
        let index = match name.as_bytes() {
            [letter @ b'A'..=b'Z'] => Some(letter - b'A'),
            [digit @ b'0'..=b'9'] => Some(26 + digit - b'0'),
            _ => NAMED.iter().position(|named| *named == name).map(|at| 36 + at as u8),
        };
        index.map(Key).ok_or_else(|| PlatformError::UnknownKey { name: name.to_owned() })
    }

    /// Looks a key up by the code a browser reports for its position (`KeyboardEvent.code`):
    /// `"KeyA"`, `"Digit7"`, `"Space"`, `"ArrowLeft"`. A pointer's button has its name for
    /// a code: `"MouseLeft"`. `None` for a key this crate has no name for.
    pub fn coded(code: &str) -> Option<Self> {
        // Letters, digits, the four named keys, the four arrows, then the buttons: the
        // order of `at`.
        let (name, positions) = if let Some(letter) = code.strip_prefix("Key") {
            (letter, 0..26)
        } else if let Some(digit) = code.strip_prefix("Digit") {
            (digit, 26..36)
        } else if let Some(arrow) = code.strip_prefix("Arrow") {
            (arrow, 40..44)
        } else if code.starts_with("Mouse") || code.starts_with("Pad") {
            (code, 44..63)
        } else {
            // The four named keys, and the rest of the keyboard after the pad's buttons.
            (code, 36..40)
        };
        let rest = 63..Self::COUNT;
        Self::named(name)
            .ok()
            .filter(|key| positions.contains(&key.0) || (name == code && rest.contains(&key.0)))
    }

    /// The key's name, as [`Key::named`] reads it.
    pub fn name(self) -> String {
        match self.0 {
            letter @ 0..26 => char::from(b'A' + letter).to_string(),
            digit @ 26..36 => char::from(b'0' + digit - 26).to_string(),
            named => NAMED[usize::from(named) - 36].to_owned(),
        }
    }

    /// The code a browser reports for the key's position (`KeyboardEvent.code`), as
    /// [`Key::coded`] reads it: `"KeyA"`, `"Digit7"`, `"Space"`, `"ArrowLeft"`.
    pub fn code(self) -> String {
        match self.0 {
            0..26 => format!("Key{}", self.name()),
            26..36 => format!("Digit{}", self.name()),
            40..44 => format!("Arrow{}", self.name()),
            _ => self.name(),
        }
    }

    /// Every key there is: the letters, the digits, the named keys, the pointer's
    /// buttons, then a gamepad's buttons.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..Self::COUNT).map(Key)
    }

    /// The key at a position in the order letters, digits, named keys.
    #[cfg(any(not(target_os = "emscripten"), test))]
    pub(crate) fn at(index: u8) -> Option<Self> {
        (index < Self::COUNT).then_some(Key(index))
    }
}

/// The set of keys and buttons that are down, and those that went down since the set was
/// last handed to the app (`handed`). A key pressed and let go between two frames
/// counts as down in the next one: a tap shorter than a frame (a quick finger, `adb shell
/// input tap`, a key struck on a slow frame) is a press the game sees, not one it misses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    held: u128,
    struck: u128,
}

impl Keys {
    /// No key down.
    pub const fn none() -> Self {
        Self { held: 0, struck: 0 }
    }

    /// Sets a key down or up.
    pub fn set(&mut self, key: Key, down: bool) {
        match down {
            true => self.held |= 1 << key.0,
            false => (self.held, self.struck) = (self.held & !(1 << key.0), self.struck & !(1 << key.0)),
        }
    }

    /// Records a device's key going down or coming up: one that comes up before the keys
    /// are next handed on stays down for that handing (`handed`).
    pub(crate) fn press(&mut self, key: Key, down: bool) {
        match down {
            true => (self.held, self.struck) = (self.held | 1 << key.0, self.struck | 1 << key.0),
            false => self.held &= !(1 << key.0),
        }
    }

    /// Whether a key is down, or went down since the set was last handed on.
    pub fn down(self, key: Key) -> bool {
        (self.held | self.struck) & (1 << key.0) != 0
    }

    /// The keys as they are to be handed to the app for a frame, after which the keys that
    /// went down and came up again before it are forgotten: each is down in one frame.
    pub(crate) fn handed(&mut self) -> Self {
        let now = *self;
        self.struck = 0;
        now
    }

    /// These keys and those of `other`.
    pub fn with(self, other: Self) -> Self {
        Self { held: self.held | other.held, struck: self.struck | other.struck }
    }
}

/// One direction of one of a gamepad's sticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stick(u8);

impl Stick {
    /// Looks a stick's direction up by name: `"PadLeftX"`, `"PadLeftY"`, `"PadRightX"`,
    /// `"PadRightY"`.
    pub fn named(name: &str) -> Option<Self> {
        STICKS.iter().position(|known| *known == name).map(|at| Self(at as u8))
    }

    /// The name, as [`Stick::named`] reads it.
    pub fn name(self) -> &'static str {
        STICKS[usize::from(self.0)]
    }

    /// The four there are.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..STICKS.len() as u8).map(Self)
    }
}

/// One of the pointer's motions this step, an axis with no end: `"MouseWheel"` (the
/// wheel's notches, 1 a notch away from the person), `"MouseWheelX"` (across, 1 a notch to
/// the right), `"MouseDeltaX"` and `"MouseDeltaY"` (how far the pointer moved, in pixels of
/// the frame, right and up).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Relative(u8);

impl Relative {
    /// The wheel's notches, away from the person.
    pub const WHEEL: Self = Self(0);
    /// The wheel's notches across, to the right.
    pub const WHEEL_X: Self = Self(1);
    /// How far the pointer moved right, in pixels of the frame.
    pub const DELTA_X: Self = Self(2);
    /// How far the pointer moved up, in pixels of the frame.
    pub const DELTA_Y: Self = Self(3);

    /// Looks a motion up by name: `"MouseWheel"`, `"MouseWheelX"`, `"MouseDeltaX"`,
    /// `"MouseDeltaY"`.
    pub fn named(name: &str) -> Option<Self> {
        RELATIVE.iter().position(|known| *known == name).map(|at| Self(at as u8))
    }

    /// The name, as [`Relative::named`] reads it.
    pub fn name(self) -> &'static str {
        RELATIVE[usize::from(self.0)]
    }

    /// The four there are.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..RELATIVE.len() as u8).map(Self)
    }
}

/// The pointer's motion this step, by [`Relative`]: the wheel's notches down and across,
/// then how far it moved across and up in the frame's pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion(pub [f32; 4]);

impl Motion {
    /// No motion.
    pub const NONE: Self = Self([0.0; 4]);

    /// One motion's amount.
    pub fn of(self, relative: Relative) -> f32 {
        self.0[usize::from(relative.0)]
    }
}

/// What one gamepad holds now. A pad that is not there is at rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    keys: Keys,
    sticks: [f32; 4],
    /// A pad sits in this seat: plugged in or paired, whatever it holds.
    there: bool,
}

impl Pad {
    /// A pad with nothing held.
    pub const REST: Self = Self { keys: Keys::none(), sticks: [0.0; 4], there: false };

    /// A pad from what the web's standard gamepad reports, which other sources are put
    /// into: `buttons` has bit n set while button n is down (0 the bottom face button, 12
    /// to 15 the direction pad), and `axes` is the left stick's x and y, then the right
    /// stick's, each -1 to 1 with right and down as 1. Buttons past the sixteenth are
    /// not kept.
    pub fn standard(buttons: u32, axes: [f32; 4]) -> Self {
        let [left_x, left_y, right_x, right_y] = axes.map(|axis| if axis.is_finite() { axis } else { 0.0 });
        Self {
            keys: Keys { held: u128::from(buttons & 0xffff) << 47, struck: 0 },
            sticks: [left_x, -left_y, right_x, -right_y],
            there: true,
        }
    }

    /// Whether a pad sits in this seat: [`Pad::standard`] makes one that does, and
    /// [`Pad::REST`] is the seat with none. A game is told when it changes.
    pub fn there(self) -> bool {
        self.there
    }

    /// The pad's buttons that are down, as keys.
    pub fn keys(self) -> Keys {
        self.keys
    }

    /// A stick's direction, -1 to 1: 0 near its rest.
    fn stick(self, stick: Stick) -> f32 {
        let value = self.sticks[usize::from(stick.0)].clamp(-1.0, 1.0);
        let size = (value.abs() - DEAD).max(0.0) / (1.0 - DEAD);
        // Rest is one zero, not two: a negative zero would be another input to a checksum.
        if size > 0.0 {
            size.copysign(value)
        } else {
            0.0
        }
    }
}

/// How one input action is driven from the keyboard, the pointer's buttons or a gamepad.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    /// A button: 1 while the key is down, otherwise 0.
    Button(Key),
    /// An axis: 1 while only `positive` is down, -1 while only `negative` is, otherwise 0.
    Axis {
        /// The key that pushes the axis towards -1.
        negative: Key,
        /// The key that pushes the axis towards 1.
        positive: Key,
    },
    /// An axis that is one direction of a gamepad's stick.
    Stick(Stick),
    /// The pointer's motion this step ([`Relative`]): an action bound to one is not held
    /// to -1 to 1.
    Relative(Relative),
}

/// Which keys drive which input actions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bindings {
    bound: Vec<(ActionId, Binding)>,
}

impl Bindings {
    /// No action bound.
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds an action. Binding the same action again adds to what drives it: either
    /// binding does, so a game can take the arrow keys and A and D alike.
    pub fn bind(&mut self, action: ActionId, binding: Binding) {
        self.bound.push((action, binding));
    }

    /// The value of every bound action for the keys that are down, where a gamepad's
    /// sticks are and how the pointer moved, each action once, in the order first bound.
    /// The pad's buttons count as keys that are down. An action with several bindings has
    /// their sum, held to -1 to 1 (any of its buttons presses it, and opposite directions
    /// cancel) unless one of them is the pointer's motion, which has no end.
    pub fn values(&self, keys: Keys, pad: Pad, motion: Motion) -> impl Iterator<Item = (ActionId, f32)> + '_ {
        let keys = keys.with(pad.keys());
        let level = move |key| if keys.down(key) { 1.0 } else { 0.0 };
        let value = move |binding: &Binding| match *binding {
            Binding::Button(key) => level(key),
            Binding::Axis { negative, positive } => level(positive) - level(negative),
            Binding::Stick(stick) => pad.stick(stick),
            Binding::Relative(relative) => motion.of(relative),
        };
        let first = |at: usize| !self.bound[..at].iter().any(|(earlier, _)| *earlier == self.bound[at].0);
        (0..self.bound.len()).filter(move |at| first(*at)).map(move |at| {
            let action = self.bound[at].0;
            let all = || self.bound[at..].iter().filter(move |(bound, _)| *bound == action);
            let sum = all().map(|(_, binding)| value(binding)).sum::<f32>();
            match all().any(|(_, binding)| matches!(binding, Binding::Relative(_))) {
                true => (action, sum),
                false => (action, sum.clamp(-1.0, 1.0)),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frost_core::InputMap;

    #[test]
    fn browser_key_codes_name_the_same_keys() {
        let cases = [
            ("KeyA", "A"),
            ("KeyZ", "Z"),
            ("Digit0", "0"),
            ("Digit9", "9"),
            ("Space", "Space"),
            ("Enter", "Enter"),
            ("Tab", "Tab"),
            ("Escape", "Escape"),
            ("ArrowLeft", "Left"),
            ("ArrowDown", "Down"),
            ("MouseLeft", "MouseLeft"),
            ("MouseMiddle", "MouseMiddle"),
        ];
        for (code, name) in cases {
            assert_eq!(Key::coded(code).map(Key::name).as_deref(), Some(name), "{code}");
        }
        for not_a_code in [
            "A",
            "7",
            "Left",
            "Key7",
            "DigitA",
            "KeyAB",
            "ArrowSpace",
            "ArrowMouseLeft",
            "MouseUp",
            "Mouse",
            "Shift",
            "F13",
            "",
        ] {
            assert_eq!(Key::coded(not_a_code), None, "{not_a_code}");
        }
        let all = (0..Key::COUNT).filter_map(Key::at).count();
        assert_eq!(all, 26 + 10 + 8 + 3 + 16 + 53 + 1);
        let (names, codes): (Vec<_>, Vec<_>) = Key::all().map(|key| (key.name(), key.code())).unzip();
        assert_eq!(names.len(), 117);
        // Android's Back is the last, so no key before it moved when it was named.
        assert_eq!((Key::BACK.name().as_str(), names[116].as_str()), ("Back", "Back"));
        assert_eq!((names[47].as_str(), codes[62].as_str()), ("PadA", "PadRight"));
        assert_eq!((names[44].as_str(), codes[46].as_str()), ("MouseLeft", "MouseMiddle"));
        assert_eq!(
            (names[0].as_str(), names[35].as_str(), names[36].as_str(), names[43].as_str()),
            ("A", "9", "Space", "Down")
        );
        assert_eq!(
            (codes[0].as_str(), codes[35].as_str(), codes[36].as_str(), codes[43].as_str()),
            ("KeyA", "Digit9", "Space", "ArrowDown")
        );
    }

    #[test]
    fn every_key_reads_back_from_its_own_name() {
        for index in 0..Key::COUNT {
            let key = Key::at(index).unwrap();
            assert_eq!(Key::named(&key.name()), Ok(key), "{}", key.name());
            assert_eq!(Key::coded(&key.code()), Some(key), "{}", key.code());
        }
        assert_eq!(Key::at(Key::COUNT), None);
        assert_eq!(Key::named("A").unwrap().name(), "A");
        assert_eq!(Key::named("7").unwrap().name(), "7");
        assert_eq!(Key::named("Space").unwrap().name(), "Space");
        assert_ne!(Key::named("Left"), Key::named("Right"));
    }

    #[test]
    fn a_name_that_is_not_a_key_is_refused_with_the_names_that_are() {
        for name in ["a", "space", "", "AA", "F13", "Shift", "é"] {
            let error = Key::named(name).unwrap_err();
            assert_eq!(error, PlatformError::UnknownKey { name: name.to_owned() });
            let message = error.to_string();
            assert!(message.starts_with(&format!("E0602: \"{name}\" is not a key name.")), "{message}");
            assert!(
                message.contains("Left, Right, Up, Down, MouseLeft, MouseRight, MouseMiddle, PadA, ")
                    && message.ends_with("NumpadDecimal, NumpadEnter, Back."),
                "{message}"
            );
        }
    }

    #[test]
    fn keys_go_down_and_come_up_one_by_one() {
        let (a, down_arrow) = (Key::named("A").unwrap(), Key::named("Down").unwrap());
        let mut keys = Keys::none();
        assert!(!keys.down(a));
        keys.set(a, true);
        keys.set(down_arrow, true);
        keys.set(a, true);
        assert!(keys.down(a) && keys.down(down_arrow));
        keys.set(a, false);
        assert!(!keys.down(a) && keys.down(down_arrow), "releasing one key leaves the other down");
    }

    #[test]
    fn a_key_struck_between_two_frames_is_down_in_the_next_one_only() {
        let a = Key::named("MouseLeft").unwrap();
        let mut keys = Keys::none();
        keys.press(a, true);
        keys.press(a, false);
        assert!(keys.handed().down(a), "a tap shorter than a frame is seen");
        assert!(!keys.handed().down(a), "and only once");
        keys.press(a, true);
        assert!(keys.handed().down(a) && keys.handed().down(a), "a key held stays down");
        keys.press(a, false);
        assert!(!keys.handed().down(a));
        // Set from outside, a key is down or up as said, with nothing kept.
        keys.press(a, true);
        keys.set(a, false);
        assert!(!keys.down(a), "set up is up, struck or not");
    }

    #[test]
    fn bindings_turn_held_keys_into_button_and_axis_values() {
        let mut map = InputMap::new();
        let (move_x, jump) = (map.declare("move_x"), map.declare("jump"));
        let key = |name: &str| Key::named(name).unwrap();
        let mut bindings = Bindings::new();
        bindings.bind(move_x, Binding::Axis { negative: key("A"), positive: key("D") });
        bindings.bind(jump, Binding::Button(key("Space")));

        let pressed = |bindings: &Bindings, names: &[&str]| {
            let mut keys = Keys::none();
            names.iter().for_each(|name| keys.set(key(name), true));
            bindings.values(keys, Pad::default(), Motion::NONE).collect::<Vec<_>>()
        };
        let held = |names: &[&str]| pressed(&bindings, names);
        assert_eq!(held(&[]), [(move_x, 0.0), (jump, 0.0)]);
        assert_eq!(held(&["D"]), [(move_x, 1.0), (jump, 0.0)]);
        assert_eq!(held(&["A", "Space"]), [(move_x, -1.0), (jump, 1.0)]);
        assert_eq!(held(&["A", "D"]), [(move_x, 0.0), (jump, 0.0)], "both directions cancel");
        assert_eq!(held(&["W", "Left"]), [(move_x, 0.0), (jump, 0.0)], "unbound keys do nothing");

        // A second binding of an action adds to the first: either drives it, the action is
        // still listed once, and its value stays between -1 and 1.
        let mut both = bindings.clone();
        both.bind(jump, Binding::Button(key("Up")));
        both.bind(move_x, Binding::Axis { negative: key("Left"), positive: key("Right") });
        assert_eq!(pressed(&both, &["Up"]), [(move_x, 0.0), (jump, 1.0)]);
        assert_eq!(pressed(&both, &["Space"]), [(move_x, 0.0), (jump, 1.0)], "the first binding still works");
        assert_eq!(pressed(&both, &["Up", "Space", "D", "Right"]), [(move_x, 1.0), (jump, 1.0)], "not 2");
        assert_eq!(
            pressed(&both, &["A", "Right"]),
            [(move_x, 0.0), (jump, 0.0)],
            "opposite directions cancel"
        );
        assert_eq!(pressed(&both, &["Left"]), [(move_x, -1.0), (jump, 0.0)]);
    }

    #[test]
    fn a_gamepad_s_buttons_are_keys_and_its_sticks_are_axes_with_a_dead_centre() {
        let mut map = InputMap::new();
        let (move_x, move_y, jump) = (map.declare("move_x"), map.declare("move_y"), map.declare("jump"));
        let key = |name: &str| Key::named(name).unwrap();
        let mut bindings = Bindings::new();
        bindings.bind(move_x, Binding::Axis { negative: key("A"), positive: key("D") });
        bindings.bind(move_x, Binding::Stick(Stick::named("PadLeftX").unwrap()));
        bindings.bind(move_x, Binding::Axis { negative: key("PadLeft"), positive: key("PadRight") });
        bindings.bind(move_y, Binding::Stick(Stick::named("PadLeftY").unwrap()));
        bindings.bind(jump, Binding::Button(key("Space")));
        bindings.bind(jump, Binding::Button(key("PadA")));
        let held = |keys: Keys, pad: Pad| {
            bindings.values(keys, pad, Motion::NONE).map(|(_, value)| value).collect::<Vec<_>>()
        };

        assert_eq!(held(Keys::none(), Pad::default()), [0.0, 0.0, 0.0], "no pad is a pad at rest");
        // Button 0 is A; a stick pushed down reads 1 on the web and is -1 here: up is 1.
        assert_eq!(held(Keys::none(), Pad::standard(1, [1.0, 1.0, 0.0, 0.0])), [1.0, -1.0, 1.0]);
        // Inside the dead centre is rest; past it the rest of the travel covers 0 to 1.
        let rest = held(Keys::none(), Pad::standard(0, [0.19, -0.1, 0.0, 0.0]));
        assert!(
            rest.iter().all(|value| value.to_bits() == 0),
            "rest is positive zero, whichever way: {rest:?}"
        );
        let half = held(Keys::none(), Pad::standard(0, [0.6, -0.6, 0.0, 0.0]));
        assert!((half[0] - 0.5).abs() < 1e-6 && (half[1] - 0.5).abs() < 1e-6, "{half:?}");
        // The direction pad (buttons 14 and 15 are left and right), and the keyboard with it.
        assert_eq!(held(Keys::none(), Pad::standard(1 << 14, [0.0; 4])), [-1.0, 0.0, 0.0]);
        let mut keys = Keys::none();
        keys.set(key("D"), true);
        assert_eq!(held(keys, Pad::standard(1 << 15, [1.0, 0.0, 0.0, 0.0])), [1.0, 0.0, 0.0], "not 3");
        assert_eq!(
            held(keys, Pad::standard(1 << 14, [0.0; 4])),
            [0.0, 0.0, 0.0],
            "opposite directions cancel"
        );
        // What is not a number, or a seventeenth button, is nothing.
        assert_eq!(held(Keys::none(), Pad::standard(1 << 16, [f32::NAN, f32::INFINITY, 0.0, 0.0])), [0.0; 3]);
        assert_eq!(Stick::all().map(Stick::name).collect::<Vec<_>>(), STICKS);
        assert_eq!(Stick::named("PadA"), None);
    }

    #[test]
    fn the_pointer_s_motion_is_four_axes_with_no_end() {
        let names: Vec<_> = Relative::all().map(Relative::name).collect();
        assert_eq!(names, ["MouseWheel", "MouseWheelX", "MouseDeltaX", "MouseDeltaY"]);
        assert!(names.iter().all(|name| Relative::named(name).is_some() && Key::named(name).is_err()));
        let mut map = InputMap::new();
        let (zoom, turn) = (map.declare("zoom"), map.declare("turn"));
        let mut bindings = Bindings::new();
        bindings.bind(zoom, Binding::Relative(Relative::WHEEL));
        bindings.bind(
            zoom,
            Binding::Axis { negative: Key::named("Q").unwrap(), positive: Key::named("E").unwrap() },
        );
        bindings.bind(turn, Binding::Relative(Relative::DELTA_X));
        let motion = Motion([3.0, 0.0, -42.5, 7.0]);
        let mut keys = Keys::none();
        keys.set(Key::named("E").unwrap(), true);
        let values: Vec<_> = bindings.values(keys, Pad::REST, motion).collect();
        // Three notches and a key: 4, not held to 1; 42.5 pixels left is -42.5.
        assert_eq!(values, [(zoom, 4.0), (turn, -42.5)]);
        let still: Vec<_> = bindings.values(Keys::none(), Pad::REST, Motion::NONE).collect();
        assert_eq!(still, [(zoom, 0.0), (turn, 0.0)]);
    }

    #[test]
    fn the_whole_keyboard_has_names_and_a_mistyped_one_says_what_it_meant() {
        for name in [
            "PageUp",
            "F1",
            "F12",
            "ShiftLeft",
            "ControlRight",
            "CapsLock",
            "Backquote",
            "Numpad7",
            "NumpadEnter",
        ] {
            let key = Key::named(name).unwrap();
            assert_eq!(Key::coded(name), Some(key), "a browser's code is the name");
        }
        let meant = |name: &str| Key::named(name).unwrap_err().to_string();
        assert!(meant("Shift").contains("Did you mean \"ShiftLeft\"?"), "{}", meant("Shift"));
        assert!(meant("RightArrow").contains("Did you mean \"Right\"?"), "{}", meant("RightArrow"));
        assert!(meant("Spacebar").contains("Did you mean \"Space\"?"));
        assert!(meant("pageup").contains("Did you mean \"PageUp\"?"));
        assert!(meant("F13").contains("Did you mean \"F1"), "{}", meant("F13"));
        assert!(meant("back").contains("Did you mean \"Back\"?"), "{}", meant("back"));
        assert!(meant("BackButton").contains("Did you mean \"Back\"?"));
        assert!(!meant("é").contains("Did you mean"));
        assert!(Key::coded("Pause").is_none(), "a key with no name here is no key");
    }
}
