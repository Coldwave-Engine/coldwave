//! Settings of the device that the Android tests change, each put back as it was when its
//! guard is dropped, which a test that panics does too.

use super::*;

/// The system's font size changed for as long as this lives, and put back as it was
/// (unset) when dropped.
pub(super) struct FontScale;

impl FontScale {
    pub(super) fn set(scale: &str) -> Self {
        adb_says(&["shell", "settings", "put", "system", "font_scale", scale]);
        Self
    }
}

impl Drop for FontScale {
    fn drop(&mut self) {
        let _ = adb().args(["shell", "settings", "delete", "system", "font_scale"]).output();
    }
}

/// The system's "isn't responding" and "has stopped" dialogs, not shown while this lives.
/// A just-booted emulator's System UI is at times slow enough in its first minute for the
/// system to say it is not responding (`ANR in com.android.systemui` in its log), and the
/// dialog is drawn over whatever is on the screen: a picture of a game then had the
/// dialog's light greys on it. The activity manager reads the setting as it
/// changes; a dialog already up is closed. What a test holds an app to is read from the
/// log ([`no_crash`]), which says the same with the dialogs hidden.
pub(super) struct ErrorDialogs {
    /// What the setting said before: `null` when it was not set.
    was: String,
}

impl ErrorDialogs {
    pub(super) fn hidden() -> Self {
        let was = adb_says(&["shell", "settings", "get", "global", "hide_error_dialogs"]).trim().to_owned();
        adb_says(&["shell", "settings", "put", "global", "hide_error_dialogs", "1"]);
        adb_says(&["shell", "am", "broadcast", "-a", "android.intent.action.CLOSE_SYSTEM_DIALOGS"]);
        Self { was }
    }
}

impl Drop for ErrorDialogs {
    fn drop(&mut self) {
        let put_back: &[&str] = match &self.was[..] {
            "null" => &["shell", "settings", "delete", "global", "hide_error_dialogs"],
            was => &["shell", "settings", "put", "global", "hide_error_dialogs", was],
        };
        let _ = adb().args(put_back).output();
    }
}
