//! Platform errors. Each has a stable code and suggests what to try.

use std::fmt;

/// Why the platform refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlatformError {
    /// No window could be opened: there is no display, or the window system refused.
    NoWindow {
        /// What the window system reported.
        reason: String,
    },
    /// A key name is not one this crate knows.
    UnknownKey {
        /// The name as given.
        name: String,
    },
    /// The event loop stopped with an error.
    Loop {
        /// What the window system reported.
        reason: String,
    },
    /// A save could not be written or removed. The game runs on, and the slot holds on
    /// the disk what it held before.
    Save {
        /// The file, or the browser's storage and the slot.
        place: String,
        /// What the system reported.
        reason: String,
    },
}

impl PlatformError {
    /// A stable code for tools and agents. Codes are never reused.
    pub fn code(&self) -> &'static str {
        match self {
            PlatformError::NoWindow { .. } => "E0601",
            PlatformError::UnknownKey { .. } => "E0602",
            PlatformError::Loop { .. } => "E0603",
            PlatformError::Save { .. } => "E0604",
        }
    }
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: ", self.code())?;
        match self {
            PlatformError::NoWindow { reason } => write!(
                f,
                "no window could be opened ({reason}). Run where there is a display, or use a command that needs none, such as `frost run --headless` or `frost serve`."
            ),
            PlatformError::UnknownKey { name } => {
                write!(f, "\"{name}\" is not a key name.")?;
                if let Some(meant) = crate::keys::nearest(name) {
                    write!(f, " Did you mean \"{meant}\"?")?;
                }
                write!(
                    f,
                    " Use a letter \"A\" to \"Z\", a digit \"0\" to \"9\", or one of {}.",
                    crate::keys::NAMED.join(", ")
                )
            }
            PlatformError::Loop { reason } => write!(
                f,
                "the window's event loop stopped ({reason}). Start the command again; if it repeats, report it with this message."
            ),
            PlatformError::Save { place, reason } => write!(
                f,
                "the save in {place} could not be written ({reason}). The game plays on and what was saved there before is still there; make room, or check that it can be written to."
            ),
        }
    }
}

impl std::error::Error for PlatformError {}

/// What a library reported, as text a person or a tool is shown: each word that is a
/// path from a disk's root is cut to its last part, so no error names a machine's
/// folders. winit's errors carry the path of its own source file
/// (`os error at /home/NAME/.cargo/git/checkouts/winit-.../linux/mod.rs:765: ...`), which
/// is the machine that built `frost`, and says nothing to the person reading it.
// The desktop's window is the one place a library's text is passed on today.
#[cfg_attr(any(target_os = "emscripten", target_os = "android"), allow(dead_code))]
pub(crate) fn foreign(text: impl fmt::Display) -> String {
    let text = text.to_string();
    let rooted = |word: &str| {
        let word = word.trim_start_matches(['(', '"', '\'']);
        word.starts_with('/') || word.starts_with("\\\\") || word.get(1..3) == Some(":\\")
    };
    let words = text.split(' ').map(|word| match rooted(word) {
        true => {
            let lead = &word[..word.len() - word.trim_start_matches(['(', '"', '\'']).len()];
            let last = word.rsplit(['/', '\\']).next().unwrap_or_default();
            format!("{lead}{last}")
        }
        false => word.to_owned(),
    });
    words.collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_s_error_names_no_folder_of_the_machine() {
        let winit = "os error at /home/someone/.cargo/git/checkouts/winit-3cbfdd1978528060/6cba6f7/src/platform_impl/linux/mod.rs:765: neither WAYLAND_DISPLAY nor WAYLAND_SOCKET nor DISPLAY is set.";
        assert_eq!(
            foreign(winit),
            "os error at mod.rs:765: neither WAYLAND_DISPLAY nor WAYLAND_SOCKET nor DISPLAY is set."
        );
        assert_eq!(foreign("in (C:\\Users\\someone\\src\\lib.rs:9) here"), "in (lib.rs:9) here");
        // Text with no path, and a relative one, is left as it is.
        assert_eq!(foreign("no display, see src/x.rs and 1/2"), "no display, see src/x.rs and 1/2");
        let error = PlatformError::NoWindow { reason: foreign(winit) };
        assert!(!error.to_string().contains("/home/") && error.to_string().starts_with("E0601: "));
    }
}
