//! `frame.at` and `frame.in`: what is drawn at a pixel of the frame, or inside a box of
//! it. The batch a frame is drawn from is asked, so no picture is taken; `blame.pixel`
//! answers the same hits and adds who wrote them. In a 3D game the things themselves are
//! asked too (`solid.rs`). `frame.view`: the part of the world
//! the frame shows.

use serde_json::{json, Value};

use super::id;
use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::parts::Drawn;
use crate::session::Session;

/// One whole number of `command`, from 0 to `most`.
fn within(command: &str, args: &Args, name: &str, most: u32, what: &str) -> Result<u32, RemoteError> {
    match args.get(name).and_then(Value::as_u64) {
        Some(at) if at <= u64::from(most) => Ok(at as u32),
        _ => Err(RemoteError::BadParams {
            command: command.to_owned(),
            problem: format!("`{name}` is {what}, 0 to {most}."),
        }),
    }
}

/// Runs `asked` with the world shown to the `player` the command names, and as it was again
/// after; a command that names none is of the player the session shows.
pub(crate) fn as_player<T>(
    session: &mut Session,
    args: &Args,
    asked: impl FnOnce(&mut Session) -> Result<T, RemoteError>,
) -> Result<T, RemoteError> {
    match args.get("player").and_then(Value::as_u64) {
        Some(player) => session.seen_by(session.player(player)?, asked),
        None => asked(session),
    }
}

/// The world's rectangle `command` was asked to draw instead of what the game's camera
/// shows, `view`, as `[left, bottom, right, top]`; `None` when it was not asked.
pub(crate) fn asked_view(
    session: &Session,
    command: &str,
    args: &Args,
) -> Result<Option<[f32; 4]>, RemoteError> {
    let Some(view) = args.get("view") else { return Ok(None) };
    let bad = |problem: String| RemoteError::BadParams { command: command.to_owned(), problem };
    let Some(view) = view.as_object() else {
        return Err(bad(
            "\"view\" is a record, {left, bottom, right, top}: the world's rectangle to draw.".into()
        ));
    };
    if view.contains_key("eye") || !session.game.painter.flat() {
        return Err(RemoteError::NoEye);
    }
    let side = |name: &str| {
        let number = view.get(name).and_then(Value::as_f64).filter(|number| number.is_finite());
        number.map(|number| number as f32).ok_or_else(|| {
            bad(format!("\"view.{name}\" is a number: the world's {name} edge, as frame.view gives it."))
        })
    };
    let [left, bottom, right, top] = [side("left")?, side("bottom")?, side("right")?, side("top")?];
    if right <= left || top <= bottom {
        return Err(bad(format!(
            "\"view\" has no room: right ({right}) must be more than left ({left}) and top ({top}) more than bottom ({bottom}), as frame.view gives them."
        )));
    }
    Ok(Some([left, bottom, right, top]))
}

/// Runs `asked` with one thing drawn at a moment of a clip in place of its `Pose`, when
/// the command names `pose: {entity, clip, time?}`, and as its `Pose` says again after,
/// whatever `asked` answered: an editor scrubbing a clip on a thing in the game. Nothing is
/// written: the world, its checksum and what the recording replays are as they were.
/// Refused in words for a thing with no posed model, or a clip its model has not (naming
/// them). Picking (`frame.at`, `frame.in`) meets things by their box at rest, as always.
pub(crate) fn with_pose<T>(
    session: &mut Session,
    command: &str,
    args: &Args,
    asked: impl FnOnce(&mut Session) -> Result<T, RemoteError>,
) -> Result<T, RemoteError> {
    let Some(pose) = args.get("pose") else { return asked(session) };
    let bad = |problem: String| RemoteError::BadParams { command: command.to_owned(), problem };
    let Some(pose) = pose.as_object() else {
        return Err(bad("\"pose\" is a record, {entity, clip, time?}: a thing drawn at a moment of a clip of its model for this answer alone.".into()));
    };
    let (Some(named), Some(clip)) =
        (pose.get("entity").and_then(Value::as_str), pose.get("clip").and_then(Value::as_str))
    else {
        return Err(bad("\"pose\" needs \"entity\" (a thing with a Mesh and a Pose, by name or id) and \"clip\" (one of its model's clips).".into()));
    };
    let time = match pose.get("time") {
        None => 0.0,
        Some(found) => match found.as_f64().filter(|n| n.is_finite() && *n >= 0.0) {
            Some(n) => n as f32,
            None => {
                return Err(bad(format!(
                    "\"pose.time\" is {found}, and it is seconds into the clip, 0 or more."
                )))
            }
        },
    };
    let entity = super::entity(session, named)?;
    let file = session
        .world()
        .component("Mesh")
        .and_then(|mesh| session.world().get(entity, mesh, "file").ok())
        .and_then(|file| match file {
            frost_core::Value::Str(file) => Some(file),
            _ => None,
        })
        .ok_or_else(|| bad(format!("\"pose.entity\" is \"{named}\", which has no Mesh to pose.")))?;
    #[cfg(feature = "render")]
    {
        let painter = &mut session.game.painter;
        painter
            .ask_pose(Some((entity.index(), &file, clip.to_owned(), time)))
            .map_err(|why| bad(format!("\"pose\" asks {named}: {why}.")))?;
        let answer = asked(session);
        let _ = session.game.painter.ask_pose(None);
        answer
    }
    #[cfg(not(feature = "render"))]
    {
        let _ = (file, time, clip, entity);
        asked(session)
    }
}

/// The most pixels an eye's picture is across or down.
const EYE_MOST: u32 = crate::parts::VIEW_MOST;

/// Runs `asked` with the game looked at from the `eye` the command names, when it names
/// one, and from its camera again after, whatever `asked` answered: nothing of an eye is
/// kept. `eye` is `{at: [x, y, z], turn: [x, y, z, w], fov?, near?, far?, ortho?}`, and
/// the command's `width` and `height` are then its picture's size; one in a 2D game is
/// `E0449`, and one that cannot be looked through is refused in words.
pub(crate) fn through_eye<T>(
    session: &mut Session,
    command: &str,
    args: &Args,
    asked: impl FnOnce(&mut Session) -> Result<T, RemoteError>,
) -> Result<T, RemoteError> {
    let bad = |problem: String| RemoteError::BadParams { command: command.to_owned(), problem };
    let Some(eye) = args.get("eye") else {
        // frame.capture's own width and height are bounds its picture is shrunk to fit.
        let shape = ["width", "height"].into_iter().find(|name| args.get(name).is_some());
        return match shape.filter(|_| command != "frame.capture") {
            Some(name) => Err(bad(format!("\"{name}\" is the size of an eye's picture, and there is no \"eye\": the game's own picture is the frame's size, as the answer says."))),
            None => asked(session),
        };
    };
    let Some(eye) = eye.as_object() else {
        return Err(bad("\"eye\" is a record, {at: [x, y, z], turn: [x, y, z, w]}: where a 3D game is looked at from, and how that is turned.".into()));
    };
    if session.game.painter.flat() {
        return Err(RemoteError::NoEye);
    }
    let numbers = |name: &str, count: usize, what: &str| {
        let found: Option<Vec<f64>> = eye
            .get(name)
            .and_then(Value::as_array)
            .and_then(|list| list.iter().map(|n| n.as_f64().filter(|n| n.is_finite())).collect());
        found
            .filter(|found| found.len() == count)
            .ok_or_else(|| bad(format!("\"eye.{name}\" is {count} numbers, {what}.")))
    };
    let at = numbers("at", 3, "[x, y, z]: where the eye is in the world")?;
    let turn = numbers(
        "turn",
        4,
        "[x, y, z, w]: the quaternion the eye is turned by, as a Transform's qx, qy, qz and qw",
    )?;
    let long = turn.iter().map(|n| n * n).sum::<f64>().sqrt();
    if (long - 1.0).abs() > 0.01 {
        return Err(bad(format!("\"eye.turn\" is {long} long, and a turn is a quaternion one long (within a hundredth): [0, 0, 0, 1] looks along -z.")));
    }
    let number = |name: &str, fits: &dyn Fn(f64) -> bool, what: &str| match eye.get(name) {
        None => Ok(None),
        Some(found) => match found.as_f64().filter(|n| n.is_finite() && fits(*n)) {
            Some(number) => Ok(Some(number as f32)),
            None => {
                Err(bad(format!("\"eye.{name}\" is {found}, and it is {what}. Left out: the game camera's.")))
            }
        },
    };
    let fov = number(
        "fov",
        &|n| (1.0..=179.0).contains(&n),
        "degrees from the bottom of the picture to its top, 1 to 179",
    )?;
    let near =
        number("near", &|n| (0.0001..=1e6).contains(&n), "the nearest distance drawn, 0.0001 to 1000000")?;
    let far = number(
        "far",
        &|n| n == 0.0 || (n > 0.0 && n <= 1e9),
        "the farthest distance drawn, more than near, or 0 for no far end",
    )?;
    let ortho = number(
        "ortho",
        &|n| n > 0.0 && n <= 1e9,
        "how much of the world a picture with no perspective shows from its bottom to its top, in world units, more than 0",
    )?;
    if let (Some(ortho), Some(fov)) = (ortho, fov) {
        return Err(bad(format!("\"eye.ortho\" is {ortho} and \"eye.fov\" is {fov}: a picture has perspective (fov) or none (ortho), so give one or the other.")));
    }
    // The picture's size: the frame's own where it is not said.
    let frame = session.game.painter.frame();
    let side = |name: &str, own: u32| {
        match args.get(name) {
        None => Ok(own),
        Some(found) => match found.as_u64().filter(|n| (1..=u64::from(EYE_MOST)).contains(n)) {
            Some(pixels) => Ok(pixels as u32),
            None => Err(bad(format!("\"{name}\" is {found}, and with an eye it is the picture's size that way in pixels, 1 to {EYE_MOST}."))),
        },
    }
    };
    let size = (side("width", frame.0)?, side("height", frame.1)?);
    if let (Some(far), Some(near)) = (far.filter(|far| *far > 0.0), near) {
        if far <= near {
            return Err(bad(format!(
                "\"eye.far\" is {far}, and it is more than near ({near}), or 0 for no far end."
            )));
        }
    }
    #[cfg(feature = "render")]
    {
        // As a `Transform` holds them: 32 bits each, so a camera's own fields are its eye.
        let narrow = |n: f64| f64::from(n as f32);
        let eye = frost_render::Eye {
            at: [at[0], at[1], at[2]].map(narrow),
            turn: frost_core::quat::unit([turn[0], turn[1], turn[2], turn[3]].map(narrow)),
            fov,
            near,
            far,
            ortho,
            shift: [0.0; 2],
        };
        session.game.painter.look_from(Some((eye, size)));
        let answer = asked(session);
        session.game.painter.look_from(None);
        answer
    }
    #[cfg(not(feature = "render"))]
    {
        let _ = (at, turn, fov, near, far, ortho, size);
        asked(session)
    }
}

/// The pixel `command` was asked about and what is drawn there, the one in front first,
/// in the picture of `view` when it names one.
pub(crate) fn drawn_at(
    session: &mut Session,
    command: &str,
    args: &Args,
) -> Result<((u32, u32), Vec<Drawn>), RemoteError> {
    let view = asked_view(session, command, args)?;
    let picture = session.game.painter.picture(&session.game.world, view);
    let (width, height) = picture.size;
    let pixel =
        |name, size: u32| within(command, args, name, size.saturating_sub(1), "a pixel of the picture");
    let pixel = (pixel("x", width)?, pixel("y", height)?);
    let game = &mut session.game;
    Ok((pixel, game.painter.under(&game.world, pixel, picture)))
}

/// Three places: a share of the frame or a turn, not a measurement.
fn places(number: f32) -> f64 {
    (f64::from(number) * 1000.0).round() / 1000.0
}

/// A hit as a client reads it.
pub(crate) fn hit(session: &Session, drawn: &Drawn) -> Value {
    let world = session.world();
    let node = world.component("Node").is_some_and(|node| world.has(drawn.entity, node));
    // The terrain a map draws in that cell, for a brush (`[terrains]`).
    #[cfg(feature = "terrain")]
    let terrain = |cell| session.game.painter.terrain_at(world, drawn.entity, cell).map(String::from);
    #[cfg(not(feature = "terrain"))]
    let terrain = |_: (u32, u32)| None::<String>;
    let turned = drawn
        .turned
        .map(|([x, y, w, h], angle)| json!({"x": x, "y": y, "w": w, "h": h, "angle": places(angle)}));
    json!({
        "entity": id(drawn.entity),
        "name": world.name_of(drawn.entity),
        "kind": drawn.kind,
        "tile": drawn.tile.map(|cell| json!({"column": cell.0, "row": cell.1, "terrain": terrain(cell)})),
        "node": node,
        "layer": drawn.layer,
        "alpha": drawn.alpha,
        "coverage": drawn.coverage,
        "added": drawn.added,
        "box": json!({"x": drawn.around[0], "y": drawn.around[1], "w": drawn.around[2], "h": drawn.around[3]}),
        "turned": turned,
        "fills": places(drawn.fills),
        "pass": session.game.painter.pass_of(drawn.layer),
        "material": "sprite",
    })
}

pub(crate) fn frame_at(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    as_player(session, args, |session| {
        through_eye(session, "frame.at", args, |session| {
            with_pose(session, "frame.at", args, |session| at(session, args))
        })
    })
}

fn at(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let (pixel, drawn) = drawn_at(session, "frame.at", args)?;
    let hits: Vec<Value> = drawn.iter().map(|drawn| hit(session, drawn)).collect();
    let hits = super::solid::met(session, pixel, hits);
    let mut answer = json!({"step": session.steps(), "x": pixel.0, "y": pixel.1, "hits": hits});
    // A 2D game's answer is as it always was.
    if session.game.painter.solids(&session.game.world).is_some() {
        answer["drawn"] = super::solid::drawn(session, pixel)?;
    }
    Ok(answer)
}

pub(crate) fn frame_in(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    as_player(session, args, |session| {
        through_eye(session, "frame.in", args, |session| {
            with_pose(session, "frame.in", args, |session| within_box(session, args))
        })
    })
}

fn within_box(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let view = asked_view(session, "frame.in", args)?;
    let picture = session.game.painter.picture(&session.game.world, view);
    let (width, height) = picture.size;
    let edge =
        |name, size: u32| within("frame.in", args, name, size.saturating_sub(1), "a pixel of the picture");
    let (x, y) = (edge("x", width)?, edge("y", height)?);
    let side = |name, most: u32| match within("frame.in", args, name, most, "the box's size in pixels")? {
        0 => Err(RemoteError::BadParams {
            command: "frame.in".to_owned(),
            problem: format!("`{name}` is 0, but a box is at least one pixel each way."),
        }),
        side => Ok(side),
    };
    // A box that runs past the frame is cut at its edge.
    let (w, h) = (side("w", u32::MAX)?.min(width - x), side("h", u32::MAX)?.min(height - y));
    let of = things_of(session, args)?;
    let game = &mut session.game;
    let drawn = game.painter.inside(&game.world, [x, y, w, h], picture, of.as_deref());
    let mut answer = json!({"step": session.steps(), "x": x, "y": y, "w": w, "h": h});
    #[cfg(feature = "render")]
    if flag(args, "hairs")? {
        let game = &mut session.game;
        let sides = [(x, width), (y, height), (x + w, width), (y + h, height)];
        let area = sides.map(|(at, side)| at as f32 / side as f32);
        let found = game.painter.hairs(&game.world, area, of.as_deref());
        let (hits, more) = cut(args, found, |hair| json!(id(hair.entity)), hair)?;
        put(answer.as_object_mut(), hits, more, args);
        return Ok(answer);
    }
    if session.game.painter.flat() {
        // Only the hits kept are written out: a whole world's are as many as it has things.
        let made = |drawn: &Drawn| hit(session, drawn);
        let (hits, more) = cut(args, drawn, |drawn| json!(id(drawn.entity)), made)?;
        put(answer.as_object_mut(), hits, more, args);
        return Ok(answer);
    }
    let hits: Vec<Value> = drawn.iter().map(|drawn| hit(session, drawn)).collect();
    let hits = super::solid::inside(session, [x, y, w, h], hits, of.as_deref());
    let (hits, more) = cut(args, hits, |hit| hit["entity"].clone(), Value::clone)?;
    put(answer.as_object_mut(), hits, more, args);
    Ok(answer)
}

/// A hair as a client reads it: its ribbon from root to tip, to a hundredth of a millimetre.
#[cfg(feature = "render")]
fn hair(hair: &frost_render::Hair) -> Value {
    let fine = |n: &f32| (f64::from(*n) * 100_000.0).round() / 100_000.0;
    json!({
        "entity": id(hair.entity),
        "component": frost_core::FUR,
        "line": hair.line.iter().map(|at| at.each_ref().map(fine)).collect::<Vec<_>>(),
        "wide": hair.wide.iter().map(fine).collect::<Vec<_>>(),
        "covers": places(hair.covers),
    })
}

/// The things `frame.in` is asked about alone (`entities`, by name or id), when it names
/// them: a name or id no living thing has is none of them, and draws nothing.
fn things_of(session: &Session, args: &Args) -> Result<Option<Vec<frost_core::Entity>>, RemoteError> {
    let Some(asked) = args.get("entities") else { return Ok(None) };
    let named: Option<Vec<&str>> = asked.as_array().and_then(|list| list.iter().map(Value::as_str).collect());
    let Some(named) = named else {
        return Err(RemoteError::BadParams {
            command: "frame.in".into(),
            problem: format!("\"entities\" is {asked}, and it is a list of things, each by name or id as world.get takes one."),
        });
    };
    let world = session.world();
    Ok(Some(
        named
            .into_iter()
            .filter_map(|text| world.named(text).or_else(|| super::by_id(world, text)))
            .collect(),
    ))
}

/// The most hits (or ids) `frame.in` answers when no `limit` is asked: a whole frame of a
/// world of things is as many hits as it has things (100,000 things: 25.7 MB), so past
/// this many it is cut, and `more` says by how many. Under it the answer is as it was.
const MOST: usize = 10_000;

/// What frame.in is asked by `name`, true or false; false when it is left out.
fn flag(args: &Args, name: &str) -> Result<bool, RemoteError> {
    match args.get(name) {
        None => Ok(false),
        Some(Value::Bool(on)) => Ok(*on),
        Some(other) => Err(RemoteError::BadParams {
            command: "frame.in".into(),
            problem: format!("\"{name}\" is {other}, and it is true or false."),
        }),
    }
}

/// frame.in's hits as asked, and how many were left out: with `ids`, each entity's id once,
/// in the order of its first hit; with `limit`, at most that many, else at most [`MOST`].
/// `made` writes a hit out, for the ones kept alone. `more` is None when no limit was asked
/// and nothing was cut.
fn cut<T>(
    args: &Args,
    mut hits: Vec<T>,
    entity: impl Fn(&T) -> Value,
    made: impl Fn(&T) -> Value,
) -> Result<(Vec<Value>, Option<usize>), RemoteError> {
    let bad = |problem: String| RemoteError::BadParams { command: "frame.in".into(), problem };
    let ids = flag(args, "ids")?;
    if ids {
        let mut seen = std::collections::HashSet::new();
        hits.retain(|hit| seen.insert(entity(hit).to_string()));
    }
    let limit = match args.get("limit") {
        None => None,
        Some(limit) => match limit.as_u64() {
            Some(limit) => Some(usize::try_from(limit).unwrap_or(usize::MAX)),
            None => return Err(bad(format!("\"limit\" is {limit}, and it is a count, 0 or more."))),
        },
    };
    let kept = limit.unwrap_or(MOST).min(hits.len());
    let more = (limit.is_some() || kept < hits.len()).then_some(hits.len() - kept);
    hits.truncate(kept);
    let hits = match ids {
        true => hits.iter().map(entity).collect(),
        false => hits.iter().map(made).collect(),
    };
    Ok((hits, more))
}

/// Puts `hits` and `more` in frame.in's answer: the ids in `ids` with `hits` empty, when
/// ids were asked.
fn put(
    answer: Option<&mut serde_json::Map<String, Value>>,
    hits: Vec<Value>,
    more: Option<usize>,
    args: &Args,
) {
    let Some(answer) = answer else { return };
    if let Some(more) = more {
        answer.insert("more".into(), json!(more));
    }
    match args.get("ids") == Some(&Value::Bool(true)) {
        true => {
            answer.insert("ids".into(), Value::Array(hits));
            answer.insert("hits".into(), json!([]));
        }
        false => {
            answer.insert("hits".into(), Value::Array(hits));
        }
    }
}

/// The part of the world the frame shows: the world's left, bottom, right and top at
/// the frame's edges, as the game's camera looks now.
pub(crate) fn view(session: &Session) -> Value {
    let [left, bottom, right, top] = session.game.painter.seen(&session.game.world);
    json!({"left": left, "bottom": bottom, "right": right, "top": top})
}

pub(crate) fn frame_view(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    as_player(session, args, |session| viewed(session, args))
}

fn viewed(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    if let Some(size) = fill_of("frame.view", args)? {
        let mut answer = seen(session);
        answer["width"] = json!(size.0);
        answer["height"] = json!(size.1);
        answer["game_rect"] = game_rect(session.game.painter.frame(), size);
        #[cfg(feature = "render")]
        {
            let game = &mut session.game;
            if let Some(matrix) = game.painter.filled_view_projection(&game.world, size) {
                answer["view_projection"] = json!(matrix);
            }
        }
        return Ok(answer);
    }
    through_eye(session, "frame.view", args, |session| Ok(seen(session)))
}

/// The picture's size when `command` asks the frame to fill one (`fill: true`, with both
/// `width` and `height`, 1 to 4096 each); None when it does not. A fill is the game's own
/// camera's: not with an eye, a view, a target or an overlay.
pub(crate) fn fill_of(command: &str, args: &Args) -> Result<Option<(u32, u32)>, RemoteError> {
    let bad = |problem: String| RemoteError::BadParams { command: command.to_owned(), problem };
    match args.get("fill") {
        None | Some(Value::Bool(false)) => return Ok(None),
        Some(Value::Bool(true)) => {}
        Some(other) => return Err(bad(format!("\"fill\" is {other}, and it is true or false."))),
    }
    if let Some(other) =
        ["eye", "view", "target", "overlay"].into_iter().find(|name| args.get(name).is_some())
    {
        return Err(bad(format!("\"fill\" draws the game's own camera into a picture of another shape, and \"{other}\" draws something else: give one or the other.")));
    }
    let side = |name: &str| {
        match args.get(name).and_then(Value::as_u64).filter(|n| (1..=u64::from(EYE_MOST)).contains(n)) {
        Some(pixels) => Ok(pixels as u32),
        None => Err(bad(format!("\"{name}\" is the picture's size that way with fill, exactly, 1 to {EYE_MOST} pixels, and it is needed."))),
    }
    };
    Ok(Some((side("width")?, side("height")?)))
}

/// Where the frame `frame` pixels in size stands in a picture of `size` it fills: in the
/// middle, as large as fits at its own shape, in whole pixels from the picture's top left.
pub(crate) fn game_rect(frame: (u32, u32), size: (u32, u32)) -> Value {
    let (fw, fh) = (f64::from(frame.0.max(1)), f64::from(frame.1.max(1)));
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    let scale = (w / fw).min(h / fh);
    let (across, down) = ((fw * scale).round(), (fh * scale).round());
    json!({
        "x": ((w - across) / 2.0).round() as u32,
        "y": ((h - down) / 2.0).round() as u32,
        "w": across as u32,
        "h": down as u32,
    })
}

fn seen(session: &mut Session) -> Value {
    let (width, height) = session.game.painter.frame();
    let passes: Vec<&str> =
        session.game.painter.compiled().steps.iter().map(|step| step.name.as_str()).collect();
    let mut answer = json!({"step": session.steps(), "width": width, "height": height, "view": view(session), "passes": passes});
    // In 3D, the matrix a capture of the frame would draw its meshes with now.
    let game = &mut session.game;
    if let Some(matrix) = game.painter.view_projection_now(&game.world) {
        answer["view_projection"] = json!(matrix);
    }
    answer
}

/// `frame.capture {step}`: `picture` drawn at that step of the run a seek winds through
/// (the game loaded from its files, stepped on its recording, at rest past its end),
/// played aside; with no step, of the game as it stands. As far as the session has
/// played, or the recording or the replay reaches, whichever is furthest.
pub(crate) fn at_step(
    session: &mut Session,
    args: &Args,
    picture: impl FnOnce(&mut Session) -> Result<Value, RemoteError>,
) -> Result<Value, RemoteError> {
    let bad = |problem: String| RemoteError::BadParams { command: "frame.capture".into(), problem };
    let from = ["from", "inputs", "steps"].into_iter().find(|name| args.get(name).is_some());
    if let Some(name) = from {
        if args.get("step").is_some() {
            return Err(bad(format!("\"step\" draws a step of the run a seek winds through, and \"{name}\" a stretch of input from a snapshot: give one or the other.")));
        }
        if args.get("from").is_none() {
            return Err(bad(format!(
                "\"{name}\" plays from a snapshot, and there is no \"from\": the id game.snapshot answered."
            )));
        }
        return crate::search::capture_from(session, args, picture);
    }
    let Some(asked) = args.get("step") else { return picture(session) };
    let Some(step) = asked.as_u64() else {
        return Err(bad(format!("\"step\" is {asked}, and it is a step of the game's run, 0 or more.")));
    };
    let replayed = session.game.replay.as_ref().map_or(0, |replay| replay.steps);
    let end = session.steps().max(session.game.recorded_end()).max(replayed);
    if step > end {
        return Err(bad(format!(
            "\"step\" is {step}, past the run a seek winds through, which reaches step {end}: the furthest of the steps the session has played, its recording and its replay."
        )));
    }
    session.at_recorded_step(step, picture)
}

/// The overlay `frame.capture` is asked to draw over its frame: "physics", or "skeleton"
/// in a game with a model with bones.
pub(crate) fn overlay(session: &Session, args: &Args) -> Result<crate::session::Overlay, RemoteError> {
    use crate::session::Overlay;
    let bad = |problem: String| RemoteError::BadParams { command: "frame.capture".into(), problem };
    match args.get("overlay").and_then(Value::as_str) {
        None => Ok(Overlay::None),
        Some("physics") => Ok(Overlay::Physics),
        Some("skeleton") if session.game.painter.has_rigs() => Ok(Overlay::Skeleton),
        Some("skeleton") => Err(bad("\"overlay\" is \"skeleton\", but the game has no rigged model (a model with bones) to draw the bones of.".into())),
        Some(other) => Err(bad(format!("\"overlay\" is \"{other}\", but the overlays are \"physics\" and \"skeleton\"."))),
    }
}

/// `capture`'s answer, filling a picture of another shape when `fill` asks for one.
pub(crate) fn filled(
    session: &mut Session,
    args: &Args,
    capture: fn(&mut Session, &Args) -> Result<Value, RemoteError>,
) -> Result<Value, RemoteError> {
    let Some(size) = fill_of("frame.capture", args)? else { return capture(session, args) };
    #[cfg(feature = "render")]
    session.game.painter.fill_to(Some(size));
    let answer = capture(session, args);
    #[cfg(feature = "render")]
    session.game.painter.fill_to(None);
    let mut answer = answer?;
    answer["game_rect"] = game_rect(session.game.painter.frame(), size);
    Ok(answer)
}
