//! `assets.picture`: one model file drawn alone, off-screen, apart from the served game,
//! for an editor's asset viewer. The studio is a world of its own (the model, a light
//! that is everywhere and a sun that follows the eye) on a graphics device of its own,
//! so nothing of the game is read or written: not its world, not its step, not its
//! device, its frame graph or what `render.passes` last counted. A model is kept while
//! its file is the same, so a second ask of it draws and reads back only; a clip's
//! moment moves the cooked meshes from their rest (`frost_assets::rig`: a node's mesh by
//! the node, a skinned one by its joints, on the CPU). A picture (PNG) or an atlas is
//! answered as itself, fitted in the size asked.

use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

const COMMAND: &str = "assets.picture";

/// The most pixels a picture is across or down.
const MOST: u32 = 4096;

/// Degrees from the bottom of a model's picture to its top.
const FOV: f32 = 40.0;

/// The colour behind a model.
#[cfg(feature = "render")]
const BACKGROUND: u32 = 0x1d2027;

/// The skeleton's colours: its bones, and each joint.
#[cfg(feature = "render")]
const BONE: [u8; 3] = [0xff, 0xff, 0xff];
#[cfg(feature = "render")]
const JOINT: [u8; 3] = [0xff, 0xec, 0x27];

fn bad(problem: String) -> RemoteError {
    RemoteError::BadParams { command: COMMAND.to_owned(), problem }
}

/// What was asked, checked.
struct Asked {
    path: String,
    size: (u32, u32),
    yaw: f64,
    pitch: f64,
    distance: Option<f64>,
    clip: Option<String>,
    time: f32,
    skeleton: bool,
}

fn asked(args: &Args) -> Result<Asked, RemoteError> {
    let path = args.text("path").trim_start_matches("./").to_owned();
    let plain = !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path.split('/').all(|part| !part.is_empty() && part != "..");
    if !plain {
        return Err(bad(format!("\"path\" is \"{path}\", and it is a file of the game by its path from the project file's folder, with `/`: art/hero.glb.")));
    }
    let side = |name: &str| match args.get(name).and_then(Value::as_u64) {
        Some(pixels) if (1..=u64::from(MOST)).contains(&pixels) => Ok(pixels as u32),
        _ => Err(bad(format!(
            "\"{name}\" is the picture's {name} in pixels, a whole number from 1 to {MOST}."
        ))),
    };
    let size = (side("width")?, side("height")?);
    let number = |name: &str, what: &str, fits: &dyn Fn(f64) -> bool| -> Result<Option<f64>, RemoteError> {
        match args.get(name) {
            None => Ok(None),
            Some(found) => match found.as_f64().filter(|n| n.is_finite() && fits(*n)) {
                Some(n) => Ok(Some(n)),
                None => Err(bad(format!("\"{name}\" is {found}, and it is {what}."))),
            },
        }
    };
    let yaw = number(
        "yaw",
        "degrees the eye goes round the model's middle, about +y (0 looks at its front, along -z)",
        &|_| true,
    )?;
    let pitch = number(
        "pitch",
        "degrees the eye is above the model's middle, looking down at it, -89 to 89",
        &|n| (-89.0..=89.0).contains(&n),
    )?;
    let (Some(yaw), Some(pitch)) = (yaw, pitch) else {
        return Err(bad("\"yaw\" and \"pitch\" are both needed: degrees round the model about +y, and above it looking down (0 and 0 look at its front).".into()));
    };
    let distance = number(
        "distance",
        "how far the eye is from the model's middle, in the model's units, more than 0",
        &|n| n > 0.0 && n <= 1e7,
    )?;
    let clip = match args.get("clip") {
        None | Some(Value::Null) => None,
        Some(Value::String(name)) => Some(name.clone()),
        Some(other) => {
            return Err(bad(format!(
                "\"clip\" is {other}, and it is a clip's name, as the answer's clips give them."
            )))
        }
    };
    let time = number("time", "seconds into the clip, 0 or more", &|n| n >= 0.0)?;
    if time.is_some() && clip.is_none() {
        return Err(bad("\"time\" is a moment of a clip, and no \"clip\" is named: name one of the model's clips (the answer's clips list them).".into()));
    }
    let skeleton = match args.get("skeleton") {
        None => false,
        Some(Value::Bool(on)) => *on,
        Some(other) => return Err(bad(format!("\"skeleton\" is {other}, and it is true or false."))),
    };
    Ok(Asked { path, size, yaw, pitch, distance, clip, time: time.unwrap_or(0.0) as f32, skeleton })
}

/// Whether a file's name, in lower case, is a picture's: a PNG, a JPEG or a KTX2 file.
fn is_picture(lower: &str) -> bool {
    [".png", ".jpg", ".jpeg", ".ktx2"].iter().any(|end| lower.ends_with(end))
}

/// The command: see the catalogue's `assets.picture`.
pub(crate) fn assets_picture(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let asked = asked(args)?;
    let file = session.folder().join(&asked.path);
    session.take_in_named(&file);
    let bytes = session
        .source()
        .raw(&file)
        .map(|bytes| bytes.into_owned())
        .map_err(|_| bad(format!("the game has no file \"{}\" beside its project file.", asked.path)))?;
    let lower = asked.path.to_ascii_lowercase();
    if is_picture(&lower) || crate::parts::is_atlas(&lower) {
        return flat_picture(session, &asked, &file, &bytes);
    }
    if !(lower.ends_with(".glb") || lower.ends_with(".gltf")) {
        return Err(bad(format!("\"{}\" is not a model (.glb, .gltf), a picture (.png, .jpg, .jpeg) or an atlas (.atlas.toml): those are what assets.picture draws.", asked.path)));
    }
    #[cfg(feature = "render")]
    return draw::model(session, &asked, &file, bytes);
    #[cfg(not(feature = "render"))]
    {
        let _ = (file, bytes);
        Err(bad("this program was built without the renderer, and draws no model.".into()))
    }
}

/// A picture, or an atlas's page, as itself: shrunk to fit inside the size asked (never
/// made larger), hard pixels. The model's fields are null and empty.
fn flat_picture(
    session: &Session,
    asked: &Asked,
    file: &std::path::Path,
    bytes: &[u8],
) -> Result<Value, RemoteError> {
    #[cfg(feature = "render")]
    {
        let unreadable = |reason: String| bad(format!("{} cannot be read: {reason}.", asked.path));
        let texture = if is_picture(&asked.path.to_ascii_lowercase()) {
            match crate::cooking::picture_pixels(file, bytes) {
                Some(texture) => texture.map_err(unreadable)?,
                None => {
                    let (width, height, rgba) = frost_assets::picture::decode(bytes).map_err(unreadable)?;
                    frost_assets::Texture { width, height, rgba, colour: true, mips: Vec::new() }
                }
            }
        } else {
            let source = session.source();
            let near = file.parent().unwrap_or(session.folder()).to_owned();
            let beside = |name: &str| {
                source
                    .raw(&near.join(name))
                    .map(|bytes| bytes.into_owned())
                    .map_err(|error| error.to_string())
            };
            // An atlas of more than one page is shown by its first.
            let atlas = crate::cooking::cooked_atlas(file, bytes, &beside, &source.list(&near))
                .map_err(unreadable)?;
            atlas
                .pages
                .into_iter()
                .next()
                .map(|page| page.texture)
                .ok_or_else(|| unreadable("it has no page".to_owned()))?
        };
        let full = (texture.width, texture.height);
        let (width, height) = crate::scale::fit(full, asked.size);
        let rgba = match (width, height) == full {
            true => texture.rgba,
            false => crate::scale::shrink(&texture.rgba, full, (width, height), false),
        };
        let png = crate::commands::base64(&crate::picture::encode(width, height, &rgba));
        Ok(
            json!({"png": png, "width": width, "height": height, "view": null, "bounds": null, "clips": [], "bones": []}),
        )
    }
    #[cfg(not(feature = "render"))]
    {
        let _ = (session, asked, file, bytes);
        Err(bad("this program was built without the renderer, and draws no picture.".into()))
    }
}

#[cfg(feature = "render")]
mod draw {
    use super::*;
    use frost_assets::rig::{self, Rig};
    use frost_core::{Entity, Space, World};
    use frost_gfx::{Gfx, Target};
    use std::path::Path;

    use crate::parts::meshes::moves;
    use crate::parts::Painter;

    /// The model's name in the studio's world.
    const NAME: &str = "model";

    /// The studio: its world, painter and device, and the model it holds.
    pub(crate) struct Studio {
        world: World,
        painter: Painter,
        gfx: Gfx,
        target: Option<Target>,
        model: Entity,
        sun: Entity,
        /// The model held: its path, the bytes it was read from (its file's and each
        /// buffer's beside it), what the cook made of it, its rig, its rest pose and the
        /// box around it at rest.
        held: Option<Held>,
    }

    struct Held {
        path: String,
        bytes: Vec<Vec<u8>>,
        model: frost_assets::Model,
        rig: Rig,
        rest: Vec<[f32; 16]>,
        bounds: ([f32; 3], [f32; 3]),
    }

    impl Studio {
        fn new() -> Result<Self, RemoteError> {
            let mut world = World::new();
            let declared =
                |error: frost_core::WorldError| bad(format!("the studio could not be made: {error}"));
            let transform = world.declare(Space::Three.transform()).map_err(declared)?;
            let project =
                crate::project::Project { space: Space::Three, background: BACKGROUND, ..Default::default() };
            let painter = Painter::new(&mut world, &project, false, false).map_err(declared)?;
            let mesh = world.component("Mesh").expect("a 3D painter declares Mesh");
            let light = world.component("Light").expect("a 3D painter declares Light");
            let model = world.spawn();
            for component in [transform, mesh] {
                world.insert(model, component).map_err(declared)?;
            }
            world.set(model, mesh, "file", frost_core::Value::Str(NAME.into())).map_err(declared)?;
            let sun = world.spawn();
            for component in [transform, light] {
                world.insert(sun, component).map_err(declared)?;
            }
            world.set(sun, light, "kind", frost_core::Value::Str("sun".into())).map_err(declared)?;
            let air = world.spawn();
            world.insert(air, light).map_err(declared)?;
            world.set(air, light, "kind", frost_core::Value::Str("ambient".into())).map_err(declared)?;
            world.set(air, light, "energy", frost_core::Value::F32(0.35)).map_err(declared)?;
            let gfx = Gfx::headless().map_err(RemoteError::Gfx)?;
            Ok(Self { world, painter, gfx, target: None, model, sun, held: None })
        }

        /// Holds the model at `path`, read from `bytes` (and the buffers beside it
        /// through `source`): kept as it is when its files are the same as last time.
        fn hold(
            &mut self,
            path: &str,
            file: &Path,
            bytes: Vec<u8>,
            source: &crate::source::Source,
        ) -> Result<(), RemoteError> {
            let near = file.parent().unwrap_or(Path::new("")).to_owned();
            let unreadable = |reason: String| bad(format!("{path} cannot be drawn: {reason}."));
            let mut read = vec![bytes];
            for buffer in rig::buffer_files(&read[0]) {
                read.push(
                    source
                        .raw(&near.join(&buffer))
                        .map_err(|error| unreadable(error.to_string()))?
                        .into_owned(),
                );
            }
            if self.held.as_ref().is_some_and(|held| held.path == path && held.bytes == read) {
                return Ok(());
            }
            self.held = None;
            let beside = |name: &str| {
                source
                    .raw(&near.join(name))
                    .map(|bytes| bytes.into_owned())
                    .map_err(|error| error.to_string())
            };
            let head = |name: &str| crate::parts::picture_head(source, &near.join(name));
            let model = crate::cooking::cooked_model(file, &read[0], &beside).map_err(unreadable)?;
            let rig = rig::read(&read[0], &beside).map_err(unreadable)?;
            self.painter.keep_model(NAME, file, &model, &head)?;
            let rest = rig.pose(None, 0.0);
            let mut held =
                Held { path: path.to_owned(), bytes: read, model, rig, rest, bounds: ([0.0; 3], [0.0; 3]) };
            pose(&mut self.painter, &held, None, 0.0);
            held.bounds = bounds(self.painter.model_corners(NAME));
            self.held = Some(held);
            Ok(())
        }
    }

    /// Moves the held model to `time` seconds into `clip` (its rest with none).
    fn pose(painter: &mut Painter, held: &Held, clip: Option<&rig::Clip>, time: f32) -> Vec<[f32; 16]> {
        let posed = held.rig.pose(clip, time);
        painter.pose_model(NAME, &held.model, &moves(&held.rig, &held.rest, &posed));
        posed
    }

    /// The box around `corners`: zero for none.
    fn bounds(corners: impl Iterator<Item = [f32; 3]>) -> ([f32; 3], [f32; 3]) {
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for corner in corners {
            for axis in 0..3 {
                min[axis] = min[axis].min(corner[axis]);
                max[axis] = max[axis].max(corner[axis]);
            }
        }
        if min[0] > max[0] {
            return ([0.0; 3], [0.0; 3]);
        }
        (min, max)
    }

    pub(super) fn model(
        session: &mut Session,
        asked: &Asked,
        file: &Path,
        bytes: Vec<u8>,
    ) -> Result<Value, RemoteError> {
        // The studio's own source: reading through it notes nothing of the game's files.
        let source = match session.source() {
            crate::source::Source::Disk(..) => crate::source::Source::disk(),
            other => other.clone(),
        };
        let studio = match &mut session.studio {
            Some(studio) => studio,
            empty => empty.insert(Box::new(Studio::new()?)),
        };
        studio.hold(&asked.path, file, bytes, &source)?;
        let Studio { world, painter, gfx, target, model, sun, held } = &mut **studio;
        let held = held.as_ref().expect("held just above");
        let clip = match &asked.clip {
            None => None,
            Some(name) => match held.rig.clips.iter().find(|clip| clip.name == *name) {
                Some(clip) => Some(clip),
                None => {
                    let names: Vec<&str> = held.rig.clips.iter().map(|clip| clip.name.as_str()).collect();
                    let has = match names.is_empty() {
                        true => "it has none".to_owned(),
                        false => format!("it has {}", names.join(", ")),
                    };
                    return Err(bad(format!("{} has no clip \"{name}\": {has}.", asked.path)));
                }
            },
        };
        let posed = pose(painter, held, clip, asked.time);

        // The eye: round the middle of the box at rest, far enough that the ball around
        // the box fits the picture both ways, unless a distance is asked.
        let (min, max) = held.bounds;
        let middle: [f64; 3] = std::array::from_fn(|axis| f64::from(min[axis] + max[axis]) / 2.0);
        let radius = (0..3).map(|axis| f64::from(max[axis] - min[axis]).powi(2)).sum::<f64>().sqrt() / 2.0;
        let (width, height) = asked.size;
        let aspect = f64::from(width) / f64::from(height);
        let half_tall = (f64::from(FOV) / 2.0).to_radians();
        let half_wide = (half_tall.tan() * aspect).atan();
        let fitted = radius.max(1e-3) / half_tall.min(half_wide).sin() * 1.05;
        let distance = asked.distance.unwrap_or(fitted);
        let turn = frost_core::quat::turn(asked.yaw, -asked.pitch, 0.0);
        let back = frost_core::quat::rotate(turn, [0.0, 0.0, distance]);
        let at: [f64; 3] = std::array::from_fn(|axis| middle[axis] + back[axis]);
        let near = (distance - radius * 1.5).max(distance * 0.01).max(1e-4) as f32;
        let eye = frost_render::Eye {
            at,
            turn,
            fov: Some(FOV),
            near: Some(near),
            far: Some(0.0),
            ortho: None,
            shift: [0.0; 2],
        };
        painter.look_from(Some((eye, asked.size)));
        // The sun shines from the eye's upper left, whichever way it looks.
        let light = frost_core::quat::mul(turn, frost_core::quat::turn(-30.0, -40.0, 0.0));
        let transform = world.component("Transform").expect("declared");
        for (field, value) in ["qx", "qy", "qz", "qw"].iter().zip(light) {
            world
                .set(*sun, transform, field, frost_core::Value::F32(value as f32))
                .map_err(|e| bad(e.to_string()))?;
        }
        let _ = model;
        painter.pictures_due(&source, gfx)?;
        if target.as_ref().is_some_and(|target| (target.width(), target.height()) != asked.size) {
            *target = None;
        }
        let target = match target {
            Some(target) => target,
            empty => empty.insert(gfx.target(width, height).map_err(RemoteError::Gfx)?),
        };
        painter.settle_sky(world);
        painter.render(world, gfx, target).map_err(RemoteError::Gfx)?;
        // A pipeline's first draws are not the settled picture: drawn again.
        if gfx.drew_anew() {
            gfx.settle();
            painter.render(world, gfx, target).map_err(RemoteError::Gfx)?;
        }
        let mut rgba = gfx.read(target).map_err(RemoteError::Gfx)?;
        let clip_matrix = painter.drawn_view_projection().unwrap_or_default();

        let pixel = |p: [f32; 3]| -> Option<[f32; 2]> {
            let m = &clip_matrix;
            let row = |r: usize| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r];
            let w = row(3);
            (w > 0.0)
                .then(|| [(row(0) / w + 1.0) / 2.0 * width as f32, (1.0 - row(1) / w) / 2.0 * height as f32])
        };
        let bones = held.rig.bones();
        let mut answered = Vec::new();
        let mut lines = Vec::new();
        for bone in &bones {
            let at = [posed[*bone][12], posed[*bone][13], posed[*bone][14]];
            let above = held.rig.bone_above(*bone, &bones);
            if let (Some(from), Some(to)) =
                (pixel(at), above.and_then(|up| pixel([posed[up][12], posed[up][13], posed[up][14]])))
            {
                let up = above.map_or(at, |up| [posed[up][12], posed[up][13], posed[up][14]]);
                lines.push((from, to, at, up));
            }
            answered.push(json!({
                "name": held.rig.nodes[*bone].name,
                "parent": above.map(|up| held.rig.nodes[up].name.clone()),
                "at": at,
                "pixel": pixel(at),
            }));
        }
        if asked.skeleton {
            // Where the model is between the eye and a point of a bone, the bone is drawn a
            // third as strong over it: behind the model, seen through it.
            let triangles = painter.model_triangles(NAME);
            let behind = |p: [f32; 3]| {
                let to = p.map(f64::from);
                let along: [f64; 3] = std::array::from_fn(|axis| to[axis] - at[axis]);
                triangles.iter().any(|three| {
                    crate::parts::meshes::triangle(at, along, *three).is_some_and(|met| met < 0.999)
                })
            };
            let mut dot = |x: i32, y: i32, colour: [u8; 3], hidden: bool| {
                if (0..width as i32).contains(&x) && (0..height as i32).contains(&y) {
                    let at = (y as usize * width as usize + x as usize) * 4;
                    for (c, value) in colour.iter().enumerate() {
                        let under = u32::from(rgba[at + c]);
                        rgba[at + c] = match hidden {
                            true => ((under * 2 + u32::from(*value)) / 3) as u8,
                            false => *value,
                        };
                    }
                    rgba[at + 3] = 0xff;
                }
            };
            // One pixel wide, by whole steps along the longer side, with no smoothing.
            for (from, to, start, end) in &lines {
                let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
                let steps = dx.abs().max(dy.abs()).round().min(8192.0) as i32;
                for step in 0..=steps {
                    let along = if steps > 0 { step as f32 / steps as f32 } else { 0.0 };
                    let point: [f32; 3] =
                        std::array::from_fn(|axis| start[axis] + (end[axis] - start[axis]) * along);
                    let (x, y) =
                        ((from[0] + dx * along).round() as i32, (from[1] + dy * along).round() as i32);
                    dot(x, y, BONE, behind(point));
                }
            }
            for bone in &bones {
                let point = [posed[*bone][12], posed[*bone][13], posed[*bone][14]];
                if let Some([x, y]) = pixel(point) {
                    let hidden = behind(point);
                    for (ox, oy) in (-2..=2).flat_map(|ox| (-2..=2).map(move |oy| (ox, oy))) {
                        dot(x.round() as i32 + ox, y.round() as i32 + oy, JOINT, hidden);
                    }
                }
            }
        }
        let png = crate::commands::base64(&crate::picture::encode(width, height, &rgba));
        let clips: Vec<Value> = held
            .rig
            .clips
            .iter()
            .map(|clip| json!({"name": clip.name, "seconds": clip.seconds, "loops": clip.loops}))
            .collect();
        Ok(json!({
            "png": png, "width": width, "height": height,
            "view": {"at": at, "turn": turn, "fov": FOV, "near": near, "distance": distance, "view_projection": clip_matrix},
            "bounds": {"min": min, "max": max},
            "clips": clips,
            "bones": answered,
        }))
    }
}

#[cfg(feature = "render")]
pub(crate) use draw::Studio;
