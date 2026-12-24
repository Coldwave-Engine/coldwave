//! `frame.capture`: the game drawn off-screen, as a picture a client shows.

use serde_json::{json, Value};

use super::frame::{self, asked_view};
use super::{base64, milliseconds};
use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::{Overlay, Session};

fn bad(problem: String) -> RemoteError {
    RemoteError::BadParams { command: "frame.capture".into(), problem }
}

/// `name` of the command, true or false; false where it is left out.
fn flag(args: &Args, name: &str) -> Result<bool, RemoteError> {
    match args.get(name) {
        None => Ok(false),
        Some(Value::Bool(flag)) => Ok(*flag),
        Some(other) => Err(bad(format!("\"{name}\" is {other}, and it is true or false."))),
    }
}

/// Whether the capture asks for the picture of the one before (`behind`): only of the
/// game's own frame as it stands, which is what a client playing it shows.
fn behind(args: &Args) -> Result<bool, RemoteError> {
    if !flag(args, "behind")? {
        return Ok(false);
    }
    let other = ["eye", "view", "target", "overlay", "pose", "step", "from", "player"];
    match other.into_iter().find(|name| args.get(name).is_some()) {
        Some(other) => Err(bad(format!("\"behind\" answers the picture of the capture before while the card draws this one, for a client that plays the game as it stands, and \"{other}\" asks for a picture of its own: give one or the other."))),
        None => Ok(true),
    }
}

pub(crate) fn frame_capture(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let picture = |session: &mut Session| {
        frame::as_player(session, args, |session| {
            frame::through_eye(session, "frame.capture", args, |session| {
                frame::with_pose(session, "frame.capture", args, |session| {
                    frame::filled(session, args, capture)
                })
            })
        })
    };
    frame::at_step(session, args, picture)
}

fn capture(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    // With an eye, width and height are its picture's size, and it is drawn at it.
    let eye = args.get("eye").is_some();
    let mut within = [u32::MAX; 2];
    for (bound, name) in within.iter_mut().zip(["width", "height"]) {
        match args.get(name).and_then(Value::as_u64).filter(|_| !eye) {
            Some(0) => {
                return Err(RemoteError::BadParams {
                    command: "frame.capture".into(),
                    problem: format!("\"{name}\" is 0, but must be 1 or more pixels."),
                })
            }
            Some(pixels) => *bound = pixels.min(u64::from(u32::MAX)) as u32,
            None => {}
        }
    }
    let overlay = frame::overlay(session, args)?;
    let physics = overlay != Overlay::None;
    let (fast, times) = (flag(args, "fast")?, flag(args, "times")?);
    let behind = behind(args)?;
    let unless = args.get("unless").and_then(Value::as_str).map(str::to_owned);
    let (view, target) = (asked_view(session, "frame.capture", args)?, args.get("target"));
    let target = target.and_then(Value::as_str);
    let one =
        |problem: &str| RemoteError::BadParams { command: "frame.capture".into(), problem: problem.into() };
    if eye && target.is_some() {
        return Err(one("\"target\" is one of the game's own frame's targets, and an \"eye\" draws a picture of its own that keeps none: give one or the other."));
    }
    if behind {
        return late(session, (within[0], within[1]), fast, times, unless);
    }
    // What a capture is asked beside its pixels is the session's for this picture alone.
    (session.shot.unless, session.shot.named) = (unless, None);
    let frame = match (target, view) {
        (None, Some(view)) if !physics => session.capture_view(view, within[0], within[1], fast),
        (_, Some(_)) => Err(one("\"view\" draws a rectangle of the world, and \"overlay\" and \"target\" are drawn in the frame's own pixels: give one or the other.")),
        (None, None) => session.capture_as(within[0], within[1], overlay, fast),
        (Some(_), None) if physics => Err(one("\"overlay\" is drawn over the frame, and \"target\" asks for another of the graph's targets: give one or the other.")),
        (Some(target), None) => session.capture_target(target, within[0], within[1], fast),
    };
    session.shot.unless = None;
    let frame = frame?;
    // The game's own frame as it stands: a picture waiting from before is older.
    if !eye && view.is_none() && target.is_none() {
        session.shot.caught_up();
    }
    // The part of the world the picture shows, as frame.view says it, or as asked: an
    // editor places what it draws over the picture with it.
    let (shown, drawn) = match view {
        Some([left, bottom, right, top]) => {
            let (width, height) = session.game.painter.picture(session.world(), view).size;
            let drawn = json!({"width": width, "height": height});
            (json!({"left": left, "bottom": bottom, "right": right, "top": top}), drawn)
        }
        // An eye's picture shows no rectangle of a 2D world: its matrix says what it shows.
        None if eye => (Value::Null, Value::Null),
        None => (frame::view(session), Value::Null),
    };
    let text = std::time::Instant::now();
    let png = match &session.shot.named {
        Some((_, true)) => Value::Null,
        _ => Value::String(base64(&frame.png)),
    };
    let mut answer =
        json!({"png": png, "width": frame.width, "height": frame.height, "view": shown, "view_size": drawn});
    // In 3D, the matrix this picture's meshes were drawn with, so a capture and its matrix agree.
    if let Some(matrix) = session.game.painter.drawn_view_projection() {
        answer["view_projection"] = json!(matrix);
    }
    if let Some((id, same)) = session.shot.named.take() {
        answer["id"] = json!(id);
        answer["same"] = json!(same);
    }
    if times {
        let [draw, read, encode] = session.shot.took.map(|took| milliseconds(took.as_nanos() as u64));
        let text = milliseconds(text.elapsed().as_nanos() as u64);
        answer["took"] = json!({"draw": draw, "read": read, "encode": encode, "text": text});
    }
    Ok(answer)
}

/// `frame.capture {behind}`: this frame drawn and left to be made a picture of, and the
/// picture of the capture before answered, with what that capture said of it.
fn late(
    session: &mut Session,
    within: (u32, u32),
    fast: bool,
    times: bool,
    unless: Option<String>,
) -> Result<Value, RemoteError> {
    let made = session.capture_behind(within, fast, |session| {
        json!({"view": frame::view(session), "view_projection": session.game.painter.drawn_view_projection()})
    })?;
    let same = unless.as_ref().is_some_and(|held| *held == made.name);
    let png = if same { Value::Null } else { Value::String(made.png) };
    let mut answer = json!({
        "png": png, "width": made.width, "height": made.height, "view": made.about["view"], "view_size": null,
        "step": made.step, "behind": session.steps() - made.step, "late": made.late,
    });
    if !made.about["view_projection"].is_null() {
        answer["view_projection"] = made.about["view_projection"].clone();
    }
    if unless.is_some() {
        answer["id"] = json!(made.name);
        answer["same"] = json!(same);
    }
    if times {
        let ms = |took: std::time::Duration| milliseconds(took.as_nanos() as u64);
        let ([draw, read, _], [aside_read, encode, text]) = (session.shot.took.map(ms), made.took.map(ms));
        let aside = json!({"read": aside_read, "encode": encode, "text": text});
        answer["took"] = json!({"draw": draw, "read": read, "encode": 0.0, "text": 0.0, "aside": aside});
    }
    Ok(answer)
}

/// `frame.show`: the game drawn as it stands and handed to an editor on this machine on the
/// graphics card, with no read-back, PNG or text: copied into the next of the pictures the
/// session shares (`Session::show_frame`), answering which one to show and what it shows.
#[cfg(feature = "show")]
pub(crate) fn frame_show(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    frame::as_player(session, args, |session| frame::filled(session, args, show))
}

#[cfg(feature = "show")]
fn show(session: &mut Session, _args: &Args) -> Result<Value, RemoteError> {
    let started = std::time::Instant::now();
    session.draw()?;
    let drawn = std::time::Instant::now();
    let about = json!({
        "step": session.steps(), "view": frame::view(session),
        "view_projection": session.game.painter.drawn_view_projection(),
    });
    let mut answer = session.show_frame(about)?;
    let ms = |took: std::time::Duration| milliseconds(took.as_nanos() as u64);
    answer["behind"] = json!(session.steps().saturating_sub(answer["step"].as_u64().unwrap_or(0)));
    answer["took"] = json!({"draw": ms(drawn - started), "copy": ms(drawn.elapsed())});
    if answer["view_projection"].is_null() {
        answer.as_object_mut().expect("an object").remove("view_projection");
    }
    Ok(answer)
}
