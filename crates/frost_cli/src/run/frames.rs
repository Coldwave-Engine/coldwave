//! The pictures `frost run` writes: a frame as a PNG, the reference beside it, and a run
//! that goes on without them on a machine with no graphics adapter.
use std::fs;
use std::path::Path;

use frost_remote::{RemoteError, Session};

use super::RunError;

/// A picture's result, but for the want of a graphics adapter (E0201): that is kept in
/// `blind`, the first one only, and the run goes on without pictures.
pub(super) fn pictured(result: Result<(), RunError>, blind: &mut Option<RunError>) -> Result<(), RunError> {
    match result {
        Err(RunError::Game(error)) if error.code() == "E0201" => {
            blind.get_or_insert(RunError::Game(error));
            Ok(())
        }
        other => other,
    }
}

/// Writes the picture at `file` again with the `reference` picture beside it, made its
/// height: the game's frame, drawn by its camera in its light, and what it is drawn to
/// match, in one picture that says what made it as the frame did.
pub(super) fn beside(game: &Session, file: &Path, reference: &Path) -> Result<(), RunError> {
    let read = |path: &Path| {
        fs::read(path).map_err(|error| RemoteError::Read { path: path.to_owned(), reason: error.to_string() })
    };
    let pair = frost_remote::side_by_side(reference, &[&read(file)?, &read(reference)?])?;
    fs::write(file, frost_remote::with_text(pair, frost_remote::SET, &game.off_default()))
        .map_err(|error| RunError::Write { path: file.to_owned(), reason: error.to_string() })
}

/// The height of a phone held on its side, in points: what `--touch` draws the controls
/// for, so a picture of any size shows them at a phone's proportions.
const PHONE_POINTS: f32 = 390.0;

/// Draws the game as it is now, with the physics over it when asked, and writes the
/// picture as a PNG file. With `touch`, the touch controls are drawn over it as a phone
/// of the picture's height (`size`'s, else the frame's) shows them.
pub(super) fn write_frame(
    game: &mut Session,
    path: &Path,
    overlay: bool,
    touch: bool,
    size: Option<(u32, u32)>,
) -> Result<(), RunError> {
    if touch {
        // The controls as they are at this step (a slot kept to a node's moments follows
        // it), at rest, as a phone shows them once a finger has touched.
        let mut play = frost_remote::Play::new(game)?;
        play.touch();
        play.arrange(game);
        let controls = play.controls(game);
        let tall = size.map_or(game.frame_size().1, |(_, tall)| tall);
        let scale = tall as f32 / PHONE_POINTS;
        game.show_controls_in_pictures(&controls, scale);
    }
    let frame = game.capture_with(u32::MAX, u32::MAX, overlay)?;
    fs::write(path, frame.png)
        .map_err(|error| RunError::Write { path: path.to_owned(), reason: error.to_string() })
}
