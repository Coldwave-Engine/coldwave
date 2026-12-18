//! What can be wrong with a sound file.

use std::fmt;

/// Why a file cannot be played: `E0901` and `E0902` for a WAV file, `E0903` to `E0905`
/// for an Ogg file. Codes are stable: `E09xx` is this crate's range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioError {
    /// The bytes are not a whole WAV file.
    NotWav {
        /// What is wrong, in a few words.
        reason: String,
    },
    /// A WAV file of a kind the engine does not play.
    Unsupported {
        /// What it holds, in a few words.
        holds: String,
    },
    /// The bytes start as an Ogg file does and are not Ogg Vorbis that can be read.
    NotOgg {
        /// What is wrong, in a few words.
        reason: String,
    },
    /// An Ogg Vorbis file of a kind the engine does not play.
    UnsupportedOgg {
        /// What it holds, in a few words.
        holds: String,
    },
    /// An Ogg file, in a program built without the decoder (the `ogg` feature).
    NoOgg,
}

impl AudioError {
    /// The stable code.
    pub fn code(&self) -> &'static str {
        match self {
            AudioError::NotWav { .. } => "E0901",
            AudioError::Unsupported { .. } => "E0902",
            AudioError::NotOgg { .. } => "E0903",
            AudioError::UnsupportedOgg { .. } => "E0904",
            AudioError::NoOgg => "E0905",
        }
    }

    /// What is wrong with the file and what to do, as the end of a sentence that starts
    /// with the file's name: "it is not ...".
    pub fn about(&self) -> String {
        match self {
            AudioError::NotWav { reason } => format!(
                "it is not a WAV file that can be read: {reason}. Save the sound again as a WAV file (16-bit PCM is the usual kind)."
            ),
            AudioError::Unsupported { holds } => format!(
                "it holds {holds}, which the engine does not play. Save it as uncompressed PCM, 8, 16 or 24 bits, or 32-bit float, mono or stereo, at 8000 to 96000 samples a second."
            ),
            AudioError::NotOgg { reason } => format!(
                "it is not an Ogg Vorbis file that can be read: {reason}. Save the sound again as Ogg Vorbis (not Opus, which also comes in .ogg files), or as a WAV file."
            ),
            AudioError::UnsupportedOgg { holds } => format!(
                "it holds {holds}, which the engine does not play. Save it as Ogg Vorbis, mono or stereo, at 8000 to 96000 samples a second."
            ),
            AudioError::NoOgg => "it is an Ogg file, and this program was built without the Ogg Vorbis decoder. Build it with the `ogg` feature, or save the sound as a WAV file.".to_owned(),
        }
    }
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code(), self.about())
    }
}

impl std::error::Error for AudioError {}
