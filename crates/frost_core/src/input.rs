//! Input as data. Gameplay reads these records and never reads a device, so a person, a
//! bot, a replay and a remote player all drive the game the same way.

/// A player in a session. A single-player game is a session with player 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlayerId(pub u8);

/// A handle to a declared input action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ActionId(u32);

/// The named actions a game reads, such as `"move_y"` or `"jump"`. Devices are mapped to
/// actions elsewhere; gameplay only ever sees the names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputMap {
    names: Vec<String>,
}

impl InputMap {
    /// An empty map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Declares an action. Declaring the same name again returns the same id.
    pub fn declare(&mut self, name: &str) -> ActionId {
        if let Some(found) = self.names.iter().position(|n| n == name) {
            return ActionId(found as u32);
        }
        self.names.push(name.to_owned());
        ActionId(self.names.len() as u32 - 1)
    }

    /// Looks an action up by name.
    pub fn action(&self, name: &str) -> Option<ActionId> {
        self.names.iter().position(|n| n == name).map(|i| ActionId(i as u32))
    }

    /// The name an action was declared with.
    pub fn name(&self, action: ActionId) -> &str {
        &self.names[action.0 as usize]
    }

    /// Every action name, in the order they were declared.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// How many actions are declared.
    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// Whether no action is declared.
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

/// Every player's input for one fixed step: one value per player per action. An axis is
/// a value from -1 to 1; a button is 0 or 1. This record is what a replay stores and what
/// a network session sends.
#[derive(Clone, Debug, PartialEq)]
pub struct InputFrame {
    players: u8,
    actions: usize,
    values: Vec<f32>,
    marks: Marks,
}

/// What a step's input says of each player beside the values, one bit a player (of 16).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    /// The last-used device was a gamepad.
    pub pads: u16,
    /// The device holds the pointer captured: what it granted, recorded as input is, since
    /// a person or a browser may refuse it.
    pub captured: u16,
    /// A person plays the player: see [`InputFrame::person`].
    pub persons: u16,
}

impl InputFrame {
    /// A frame with every value at rest, for `players` players and the actions in `map`.
    pub fn new(players: u8, map: &InputMap) -> Self {
        Self {
            players,
            actions: map.len(),
            values: vec![0.0; usize::from(players) * map.len()],
            marks: Marks { persons: 1, ..Marks::default() },
        }
    }

    /// Whether this player's most recently used device was a gamepad.
    pub fn uses_pad(&self, player: PlayerId) -> bool {
        player.0 < 16 && self.marks.pads & (1 << player.0) != 0
    }

    /// Records the last-used device for an input hint. Projects support up to 16 players.
    pub fn set_pad(&mut self, player: PlayerId, pad: bool) {
        if player.0 < self.players.min(16) {
            let bit = 1 << player.0;
            self.marks.pads = (self.marks.pads & !bit) | if pad { bit } else { 0 };
        }
    }

    /// What the frame says of its players beside their values.
    pub fn marks(&self) -> Marks {
        self.marks
    }

    /// Sets all of it.
    pub fn set_marks(&mut self, marks: Marks) {
        self.marks = marks;
    }

    /// Whether a person plays this player. In a game over a network it is false for a seat
    /// nobody has, which the game's own bot may play; alone it is what the program says of
    /// its bindings. A new frame has one person, player 0.
    pub fn person(&self, player: PlayerId) -> bool {
        player.0 < 16 && self.marks.persons & (1 << player.0) != 0
    }

    /// Says whether a person plays this player.
    pub fn set_person(&mut self, player: PlayerId, person: bool) {
        if player.0 < self.players.min(16) {
            let bit = 1 << player.0;
            self.marks.persons = (self.marks.persons & !bit) | if person { bit } else { 0 };
        }
    }

    /// Whether the device holds this player's pointer captured, as the game asked
    /// ([`crate::World::capture`]) and the device granted.
    pub fn captured(&self, player: PlayerId) -> bool {
        player.0 < 16 && self.marks.captured & (1 << player.0) != 0
    }

    /// Records whether the device holds a player's pointer captured.
    pub fn set_captured(&mut self, player: PlayerId, captured: bool) {
        if player.0 < self.players.min(16) {
            let bit = 1 << player.0;
            self.marks.captured = (self.marks.captured & !bit) | if captured { bit } else { 0 };
        }
    }

    /// How many players the frame holds.
    pub fn players(&self) -> u8 {
        self.players
    }

    /// Every value, player by player, each player's actions in the order of the map.
    pub fn values(&self) -> &[f32] {
        &self.values
    }

    /// One player's values, in the order of the map: what a network session sends for
    /// that player each step. Empty for a player outside the frame.
    pub fn player(&self, player: PlayerId) -> &[f32] {
        let at = usize::from(player.0) * self.actions;
        if player.0 < self.players {
            &self.values[at..at + self.actions]
        } else {
            &[]
        }
    }

    /// Sets one player's values, in the order of the map. A player outside the frame, or
    /// values of another length, is ignored, as [`InputFrame::set`] ignores one.
    pub fn set_player(&mut self, player: PlayerId, values: &[f32]) {
        let at = usize::from(player.0) * self.actions;
        if player.0 < self.players && values.len() == self.actions {
            self.values[at..at + self.actions].copy_from_slice(values);
        }
    }

    /// Puts every value at rest.
    pub fn rest(&mut self) {
        self.values.fill(0.0);
    }

    /// Sets one player's value for an action. A player or action outside the frame is
    /// ignored, so a late or malformed remote input cannot panic the simulation.
    pub fn set(&mut self, player: PlayerId, action: ActionId, value: f32) {
        if let Some(slot) = self.slot(player, action) {
            self.values[slot] = value;
        }
    }

    /// One player's value for an action, or 0 when either is outside the frame.
    pub fn get(&self, player: PlayerId, action: ActionId) -> f32 {
        self.slot(player, action).map_or(0.0, |slot| self.values[slot])
    }

    /// Whether a button action is held: its value is above one half.
    pub fn held(&self, player: PlayerId, action: ActionId) -> bool {
        self.get(player, action) > 0.5
    }

    fn slot(&self, player: PlayerId, action: ActionId) -> Option<usize> {
        let (player, action) = (usize::from(player.0), action.0 as usize);
        let slot = player * self.actions + action;
        (player < usize::from(self.players) && action < self.actions).then_some(slot)
    }
}

/// One physical key's label for an action, supplied by the project loader.
#[derive(Clone, Debug)]
pub struct InputKey {
    /// Player whose binding this is.
    pub player: PlayerId,
    /// The action's name.
    pub action: String,
    /// The key or pad control's stable name.
    pub key: String,
    /// Whether it is a pad control.
    pub pad: bool,
}

/// Unique labels of an action on the player's last-used device, in binding order.
pub fn input_keys(bindings: &[InputKey], frame: &InputFrame, player: PlayerId, action: &str) -> Vec<String> {
    let mut keys = Vec::new();
    for binding in bindings
        .iter()
        .filter(|b| b.player == player && b.action == action && b.pad == frame.uses_pad(player))
    {
        if !keys.contains(&binding.key) {
            keys.push(binding.key.clone());
        }
    }
    keys
}
