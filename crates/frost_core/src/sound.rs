//! What a game asks to be heard, and to be felt in the hand. A request is output: it is
//! never part of the world or its checksum, so a game plays the same with sound off. Tools
//! may keep output separately beside a snapshot to restore its playback.

use crate::PlayerId;

/// How far a sound played at a thing in a 3D game is heard when neither the project
/// (`[sound]`) nor the play says: whole within 2 metres of the camera that sees, nothing
/// past 30, evenly between.
pub const HEARING: (f32, f32) = (2.0, 30.0);

/// One short buzz of the thing in the player's hand, by what it is for: how strong and how
/// long it is, a phone says to its apps. A desktop has nothing that buzzes. In their order:
/// of several asked for in one step, a hand feels the last of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Haptic {
    /// A touch: a pickup, a button.
    Light,
    /// A knock: a hit.
    Medium,
    /// A blow: a hard landing, an explosion.
    Heavy,
    /// Something was done: a level won.
    Success,
    /// Something needs care: little health left.
    Warning,
    /// Something was refused or lost.
    Error,
}

impl Haptic {
    /// Every kind, in the order they are listed everywhere.
    pub const ALL: [Self; 6] =
        [Self::Light, Self::Medium, Self::Heavy, Self::Success, Self::Warning, Self::Error];

    /// The word a script writes for it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Medium => "medium",
            Self::Heavy => "heavy",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }

    /// The kind `call` was given as `name`, or a sentence that lists the six.
    pub fn named(call: &str, name: &str) -> Result<Self, String> {
        Self::ALL.into_iter().find(|kind| kind.name() == name).ok_or_else(|| {
            let known = Self::ALL.map(Self::name);
            let meant = crate::meant::did_you_mean(name, known);
            format!("`{call}` does not know the kind \"{name}\".{meant} The kinds are: {}.", known.join(", "))
        })
    }
}

/// One thing gameplay asked the sound system for, or the hand's haptics. Names are sound
/// files as the project lists them. A volume is a gain from 0 (silent) to 1 (as recorded).
#[derive(Clone, Debug, PartialEq)]
pub enum SoundRequest {
    /// Play a sound once, from its start, over whatever else is playing.
    Play {
        /// The sound.
        name: String,
        /// Its gain, 0 to 1.
        volume: f32,
        /// How fast it plays: 1 as recorded, 2 an octave up and half as long.
        pitch: f32,
        /// Where it is heard from, -1 at the left to 1 at the right, 0 in the middle
        /// as recorded. A side keeps its gain until the sound is past the middle and
        /// then falls evenly to nothing: left is min(1, 1 - pan), right min(1, 1 + pan).
        pan: f32,
        /// The one player who hears it. None: everyone.
        player: Option<PlayerId>,
    },
    /// Play a sound over and over as the one music track, in place of the track that
    /// plays now, from its start.
    Music {
        /// The sound.
        name: String,
        /// Its gain, 0 to 1.
        volume: f32,
    },
    /// Start or restore a scene-owned effect loop. Position is in source moments. With
    /// `state.times` it ends by itself after that many times through.
    Loop {
        /// The loop's identity, independent of the sound file.
        id: u64,
        /// The sound file.
        name: String,
        /// Playback settings and position.
        state: LoopState,
    },
    /// Change only the supplied settings of a loop; a stopped handle does nothing.
    SetLoop {
        /// The loop's identity.
        id: u64,
        /// New gain, if supplied.
        volume: Option<f32>,
        /// New speed, if supplied.
        pitch: Option<f32>,
        /// New pan, if supplied.
        pan: Option<f32>,
        /// New cut-off of its low-pass in Hz, if supplied; 0 takes the filter away.
        cutoff: Option<f32>,
    },
    /// Stop one effect loop immediately.
    StopLoop(u64),
    /// Stop every scene-owned effect loop.
    StopLoops,
    /// Replace the music with a linear crossfade, in seconds.
    Crossfade {
        /// The next sound file.
        name: String,
        /// Its gain.
        volume: f32,
        /// Duration in seconds.
        seconds: f32,
    },
    /// Stop the music track.
    StopMusic {
        /// How long it fades out before it stops, in seconds. 0 is at once.
        seconds: f32,
    },
    /// Set the gain of everything that is heard, 0 to 1.
    Volume(f32),
    /// Set the gain of effects, 0 to 1: one-shots and loops,
    /// and not the music.
    EffectsVolume(f32),
    /// Sum everything that is heard to one channel (true), the same on the left and the
    /// right, or leave the two as they are mixed (false).
    Mono(bool),
    /// Hold the music track where it is. Sounds play on.
    PauseMusic,
    /// Let a held music track go on from where it was held.
    ResumeMusic,
    /// Move the gain of the music, whatever track plays, to a level: a fade. It is
    /// apart from each track's own gain and from the gain of everything.
    MusicVolume {
        /// The level to reach, 0 to 1.
        volume: f32,
        /// How long the move takes, in seconds. 0 is at once.
        seconds: f32,
    },
    /// A buzz in the hand of the one player named, or of everyone: no mixer hears of it.
    Haptic(Haptic, Option<PlayerId>),
}

impl SoundRequest {
    /// The one player it is for. None: everyone.
    pub fn player(&self) -> Option<PlayerId> {
        match self {
            Self::Play { player, .. } | Self::Haptic(_, player) => *player,
            Self::Loop { state, .. } => state.player,
            _ => None,
        }
    }

    /// Whether the program that shows the world to `player` plays it, or buzzes: every
    /// program is asked for every player's. A loop another player hears is not in the mixer,
    /// which passes over what is asked of it later.
    pub fn heard_by(&self, player: PlayerId) -> bool {
        self.player().is_none_or(|whose| whose == player)
    }
}

/// Output-only loop state. Keeping it outside the world leaves gameplay checksums alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoopState {
    /// Requested gain, 0 to 1.
    pub volume: f32,
    /// Playback speed, 0.25 to 4.
    pub pitch: f32,
    /// Left to right, -1 to 1.
    pub pan: f32,
    /// Current source moment, including its fractional part.
    pub position: f64,
    /// Gain reached by the mixer's click-suppressing easing.
    pub gain: f32,
    /// How many more times it is heard from start to end, the one playing counted: 1 ends
    /// at the sound's end, a sound heard once that can be changed and stopped. 0: it goes
    /// round until it is stopped.
    pub times: u32,
    /// Where its low-pass cuts off, in Hz: what is higher is heard less, 12 dB less an
    /// octave. 0: it is heard as recorded, through no filter.
    pub cutoff: f32,
    /// The one player who hears it. None: everyone.
    pub player: Option<PlayerId>,
}

impl LoopState {
    /// A loop at its first sample.
    pub fn new(volume: f32, pitch: f32, pan: f32) -> Self {
        Self { volume, pitch, pan, position: 0.0, gain: volume, times: 0, cutoff: 0.0, player: None }
    }

    /// Advance exactly as the mixer does, including fractional wrap, gain easing and the
    /// times it has left. False once it has been heard its last time: it has ended, and
    /// whoever keeps it lets it go, as the mixer lets its voice go.
    pub fn advance(&mut self, rate: u32, length: usize, output_rate: u32, moments: usize) -> bool {
        let pace = f64::from(self.pitch) * f64::from(rate) / f64::from(output_rate);
        let ease = (0.02 * 48000.0 / output_rate as f32).min(1.0);
        for _ in 0..moments {
            if length > 0 && self.position >= length as f64 {
                if self.times == 1 {
                    return false;
                }
                self.times = self.times.saturating_sub(1);
                self.position %= length as f64;
            }
            self.gain += (self.volume - self.gain) * ease;
            self.position += pace;
        }
        true
    }
}

/// A low-pass's cut-off as the number its arithmetic runs on: the tangent of half the
/// cut-off's angle at `rate` moments a second, with the cut-off held under 0.45 of the
/// rate, where the tangent is still small. It is worked out here, by `libm`, because a
/// machine's own tangent differs in its last digit from another's, and a filter must make
/// the same samples on each. 0 for no filter.
pub fn low_pass(cutoff: f32, rate: u32) -> f32 {
    if cutoff <= 0.0 {
        return 0.0;
    }
    let part = (f64::from(cutoff) / f64::from(rate)).min(0.45);
    libm::tan(core::f64::consts::PI * part) as f32
}
