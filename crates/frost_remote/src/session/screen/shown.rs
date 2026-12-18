//! `frame.show`'s side of the session: the frame drawn last copied into pictures shared with
//! an editor on this machine (`frost_gfx::Shared`), and what was said of each picture, so an
//! answer that shows the picture of the call before says that picture's step and view.

use serde_json::Value;

use super::*;

/// The shared pictures and the words of the one copied into last.
pub(crate) struct Showing {
    shared: frost_gfx::Shared,
    /// What the call that copied into the waiting picture said of its frame.
    about: Value,
}

impl Session {
    /// Copies the frame drawn last ([`Session::draw`]) into the next shared picture (made
    /// at the frame's size first, and again when it has another) and answers `about` as it
    /// was said of the frame of the picture to show (this call's for the first after the
    /// pictures were made, else the call before's), with `surfaces`, the pictures' ids,
    /// `shown`, the one to show, and their `width` and `height`.
    pub(crate) fn show_frame(&mut self, about: Value) -> Result<Value, RemoteError> {
        let screen = self.screen.as_mut().expect("drawing opened the device");
        let target = screen.target.as_ref().expect("drawing made the target");
        let size = (target.width(), target.height());
        if screen.shown.as_ref().map(|showing| showing.shared.size()) != Some(size) {
            let shared = screen.gfx.share(size.0, size.1).map_err(RemoteError::Gfx)?;
            screen.shown = Some(Showing { shared, about: Value::Null });
        }
        let showing = screen.shown.as_mut().expect("made just above");
        let shown = screen.gfx.show_shared(target, &mut showing.shared).map_err(RemoteError::Gfx)?;
        let before = std::mem::replace(&mut showing.about, about);
        let mut about = if shown.now { showing.about.clone() } else { before };
        about["surfaces"] = serde_json::json!(showing.shared.ids());
        about["shown"] = serde_json::json!(shown.index);
        (about["width"], about["height"]) = (serde_json::json!(size.0), serde_json::json!(size.1));
        Ok(about)
    }
}
