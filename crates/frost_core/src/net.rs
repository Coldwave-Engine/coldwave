//! What a game's own menu asks of the network, and what it is told of it. A request is
//! output, as a sound is: never part of the world, a snapshot or the checksum. The
//! program that plays the game reads the requests after the step and does them; a test
//! or a replay keeps them and does nothing, so a menu that hosts still replays.

/// One thing a script asked of the network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetRequest {
    /// Open a session as its host, on `address` (IP:PORT), or on the project's
    /// `[net] address` when none is given, or on a free port of this machine.
    Host {
        /// Where to take players in.
        address: Option<String>,
    },
    /// Join the session the host at `address` opened, or at the project's
    /// `[net] address` when none is given.
    Join {
        /// Where the host is.
        address: Option<String>,
    },
    /// Stop hosting or joining, before the game began; once it has, leave it.
    Cancel,
}

/// Where this machine stands with the network, as a script reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NetPhase {
    /// The game cannot be played over a network here: it has no `[net]` table, or the
    /// program was built without the network.
    #[default]
    Off,
    /// No session: the game plays on this machine alone.
    Alone,
    /// Hosting, waiting for players to join.
    Hosting,
    /// Joining, waiting for the host to have every player.
    Joining,
    /// Every player is in and the game plays with the peers. A script is told nothing
    /// then, since what it would be told differs from peer to peer.
    Playing,
}

impl NetPhase {
    /// The phase as a script reads it: `off`, `alone`, `hosting`, `joining`, `playing`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Alone => "alone",
            Self::Hosting => "hosting",
            Self::Joining => "joining",
            Self::Playing => "playing",
        }
    }
}

/// What a script is told of the network before the game plays with peers: what a menu
/// draws ("waiting for 1 more player to join at ..."). The program sets it before
/// each step; it is never part of the world.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetState {
    /// Where this machine stands.
    pub phase: NetPhase,
    /// The player this machine plays, counted from 0, once it is known: the host's is 0,
    /// a joiner's is the host's to give.
    pub player: Option<u8>,
    /// How many players the game has.
    pub players: u8,
    /// How many are in, this machine's own included, as far as it knows.
    pub joined: u8,
    /// The address to give the others (a host's), or the host's (a joiner's).
    pub address: Option<String>,
    /// The same words the window's title says, when there is something to say.
    pub words: Option<String>,
    /// The last request that could not be done: its code and why, in words.
    pub refused: Option<(String, String)>,
}
