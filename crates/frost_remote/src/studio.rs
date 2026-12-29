//! `assets.picture`: one model file drawn alone, off-screen, apart from the served game,
//! for an editor's asset viewer. The studio is a world of its own (the model, a light
//! that is everywhere and a sun that follows the eye) on a graphics device of its own,
//! so nothing of the game is read or written: not its world, not its step, not its
//! device, its frame graph or what `render.passes` last counted. A model is kept while
//! its file is the same, so a second ask of it draws and reads back only; a clip's
//! moment moves the cooked meshes from their rest (`frost_assets::rig`: a node's mesh by
//! the node, a skinned one by its joints, on the CPU). A picture (PNG) or an atlas is
//! answered as itself, fitted in the size asked. With `views`, the model from each of the
//! named sides ([`VIEWS`]), side by side in one picture: what an agent looks at after it
//! changes a shape file, and what `frost cook FILE --stills` writes with no game ([`stills`]).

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
/// The ground a model stands on in its named views.
const GROUND: u32 = 0x8a8f98;

/// The skeleton's colours: its bones, and each joint.
#[cfg(feature = "render")]
const BONE: [u8; 3] = [0xff, 0xff, 0xff];
#[cfg(feature = "render")]
const JOINT: [u8; 3] = [0xff, 0xec, 0x27];

fn bad(problem: String) -> RemoteError {
    RemoteError::BadParams { command: COMMAND.to_owned(), problem }
}

/// The sides a model is seen from by name, each with its yaw and pitch in degrees.
pub const VIEWS: [(&str, f64, f64); 5] = [
    ("front", 0.0, 0.0),
    ("side", 90.0, 0.0),
    ("top", 0.0, 89.0),
    ("three-quarter", 35.0, 25.0),
    ("back", 180.0, 0.0),
];

/// What was asked, checked.
struct Asked {
    path: String,
    size: (u32, u32),
    /// Each picture's name (none for the one of `yaw` and `pitch`), yaw and pitch.
    views: Vec<(Option<&'static str>, f64, f64)>,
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
    let names = || VIEWS.map(|(name, ..)| name).join(", ");
    let views = match (args.get("views"), yaw, pitch) {
        (None | Some(Value::Null), Some(yaw), Some(pitch)) => vec![(None, yaw, pitch)],
        (Some(Value::Array(list)), None, None) if (1..=VIEWS.len()).contains(&list.len()) => list
            .iter()
            .map(|view| {
                VIEWS.iter().find(|(name, ..)| view.as_str() == Some(name)).map(|(name, yaw, pitch)| (Some(*name), *yaw, *pitch)).ok_or_else(|| {
                    bad(format!("\"views\" has {view}, and a view is one of {}.", names()))
                })
            })
            .collect::<Result<_, _>>()?,
        (Some(_), ..) => {
            return Err(bad(format!("\"views\" is a list of one to {} of {}, in place of \"yaw\" and \"pitch\".", VIEWS.len(), names())))
        }
        _ => {
            return Err(bad(format!("\"yaw\" and \"pitch\" are both needed (degrees round the model about +y, and above it looking down; 0 and 0 look at its front), or \"views\": a list of {}.", names())))
        }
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
    Ok(Asked { path, size, views, distance, clip, time: time.unwrap_or(0.0) as f32, skeleton })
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
    if !frost_assets::is_model(&lower) {
        return Err(bad(format!("\"{}\" is not a model (.glb, .gltf, .shape.toml), a picture (.png, .jpg, .jpeg) or an atlas (.atlas.toml): those are what assets.picture draws.", asked.path)));
    }
    #[cfg(feature = "render")]
    {
        // The studio's own source: reading through it notes nothing of the game's files.
        let source = match session.source() {
            crate::source::Source::Disk(..) => crate::source::Source::disk(),
            other => other.clone(),
        };
        draw::model(&mut session.studio, &source, &asked, (&file, bytes), None)
    }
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
            json!({"png": png, "width": width, "height": height, "view": null, "views": null, "bounds": null, "triangles": null, "clips": [], "bones": []}),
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
    use frost_core::math::{atan2, cos, sin};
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
        /// The ground under the model while its named views are drawn.
        floor: Option<Entity>,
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
            let mut painter = Painter::new(&mut world, &project, false, false).map_err(declared)?;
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
            // The ground the named views stand a model on: the engine's box, kept now.
            let none = |other: &str| Err(format!("a shape names no picture ({other})"));
            let ground = crate::parts::shapes::shape("box").expect("the engine's box");
            painter.keep_model("box", Path::new("box"), &ground, &none)?;
            let gfx = Gfx::headless().map_err(RemoteError::Gfx)?;
            Ok(Self { world, painter, gfx, target: None, model, sun, floor: None, held: None })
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
            // And what its rig file has the cook read: a changed one is another model.
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            let reads = |other: &str| {
                source
                    .raw(&near.join(other))
                    .map(|bytes| bytes.into_owned())
                    .map_err(|error| error.to_string())
            };
            for other in rig::rig_files(&name, &reads).unwrap_or_default() {
                read.extend(reads(&other).ok());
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
            // The rig is the one the cook made, with the clips and the faces its rig file gives
            // it; a glTF file with neither skin nor clip still shows its nodes.
            let rig = match &model.rig {
                Some(rig) => rig.clone(),
                None if frost_assets::is_shape(path) => rig::Rig::default(),
                None => rig::read(&read[0], &beside).map_err(unreadable)?,
            };
            self.painter.keep_model(NAME, file, &model, &head)?;
            // A picture of the model is of the whole of it, however small it is drawn.
            self.painter.renderer.set_levels(NAME, [None, None]);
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
        let posed = held.rig.posed_mixed(clip.map(|clip| (clip, time)), None, 1.0);
        painter.pose_model(NAME, &held.model, &moves(&held.rig, &held.rest, &posed.nodes), &posed.shapes);
        posed.nodes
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
        studio: &mut Option<Box<Studio>>,
        source: &crate::source::Source,
        asked: &Asked,
        (file, bytes): (&Path, Vec<u8>),
        raw: Option<&mut Vec<u8>>,
    ) -> Result<Value, RemoteError> {
        let studio = match studio {
            Some(studio) => studio,
            empty => empty.insert(Box::new(Studio::new()?)),
        };
        studio.hold(&asked.path, file, bytes, source)?;
        let Studio { world, painter, gfx, target, model, sun, floor, held } = &mut **studio;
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
        let (width, height) = asked.size;
        let across = asked.views.len() as u32;
        let mut sheet = vec![0u8; (width * across * height * 4) as usize];
        // The view and the bones of the one picture asked for, when no view is named.
        let mut alone = (Value::Null, Value::Null);
        let mut views = Vec::new();
        // Named views show a model's form: it stands on a pale ground, wide enough to end
        // past every eye, and the sun throws its shadow there. One angle is the model alone.
        let named = asked.views.iter().any(|(name, ..)| name.is_some());
        if let Some(floor) = floor.take() {
            let _ = world.despawn(floor);
        }
        let set = |world: &mut World, entity: Entity, part: &str, field: &str, value: frost_core::Value| {
            let part = world.component(part).expect("declared");
            world.set(entity, part, field, value).map_err(|e| bad(e.to_string()))
        };
        {
            let (min, max) = held.bounds;
            let reach = (0..3).map(|axis| max[axis] - min[axis]).fold(1e-3, f32::max);
            set(world, *sun, "Light", "shadows", frost_core::Value::Bool(named))?;
            set(world, *sun, "Light", "range", frost_core::Value::F32(reach * 6.0))?;
            if named {
                let ground = world.spawn();
                for part in ["Transform", "Mesh"] {
                    let part = world.component(part).expect("declared");
                    world.insert(ground, part).map_err(|e| bad(e.to_string()))?;
                }
                let thick = reach * 0.02;
                let places = [
                    ("x", (min[0] + max[0]) / 2.0),
                    ("y", min[1] - thick / 2.0),
                    ("z", (min[2] + max[2]) / 2.0),
                    ("sx", reach * 60.0),
                    ("sy", thick),
                    ("sz", reach * 60.0),
                ];
                for (field, value) in places {
                    set(world, ground, "Transform", field, frost_core::Value::F32(value))?;
                }
                set(world, ground, "Mesh", "file", frost_core::Value::Str("box".into()))?;
                set(world, ground, "Mesh", "tint", frost_core::Value::I32(GROUND as i32))?;
                *floor = Some(ground);
            }
        }
        for (nth, (name, yaw, pitch)) in asked.views.iter().enumerate() {
            let asked_yaw = *yaw;
            let asked_pitch = *pitch;

            // The eye: round the middle of the box at rest, far enough that the ball around
            // the box fits the picture both ways, unless a distance is asked.
            let (min, max) = held.bounds;
            let middle: [f64; 3] = std::array::from_fn(|axis| f64::from(min[axis] + max[axis]) / 2.0);
            let radius =
                (0..3).map(|axis| f64::from(max[axis] - min[axis]).powi(2)).sum::<f64>().sqrt() / 2.0;
            let aspect = f64::from(width) / f64::from(height);
            let half_tall = (f64::from(FOV) / 2.0).to_radians();
            let half_wide = atan2(sin(half_tall) * aspect, cos(half_tall));
            let fitted = radius.max(1e-3) / sin(half_tall.min(half_wide)) * 1.05;
            let distance = asked.distance.unwrap_or(fitted);
            let turn = frost_core::quat::turn(asked_yaw, -asked_pitch, 0.0);
            let back = frost_core::quat::rotate(turn, [0.0, 0.0, distance]);
            let at: [f64; 3] = std::array::from_fn(|axis| middle[axis] + back[axis]);
            // The ground of the named views comes up to the eye: nothing near is cut away.
            let clear = if named { 0.0 } else { distance - radius * 1.5 };
            let near = clear.max(distance * 0.01).max(1e-4) as f32;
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
            painter.pictures_turn(source, gfx, (&*world, asked.size), true)?;
            if target.as_ref().is_some_and(|target| (target.width(), target.height()) != asked.size) {
                *target = None;
            }
            if target.is_none() {
                *target = Some(gfx.target(width, height).map_err(RemoteError::Gfx)?);
            }
            let Some(target) = target.as_mut() else { unreachable!("made above") };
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
                (w > 0.0).then(|| {
                    [(row(0) / w + 1.0) / 2.0 * width as f32, (1.0 - row(1) / w) / 2.0 * height as f32]
                })
            };
            let bones = held.rig.bones();
            let mut answered = Vec::new();
            let mut lines = Vec::new();
            // Where this view's picture begins in the PNG.
            let begins = nth as u32 * width;
            for bone in &bones {
                let at = [posed[*bone][12], posed[*bone][13], posed[*bone][14]];
                let above = held.rig.bone_above(*bone, &bones);
                let seen = pixel(at);
                if let (Some(from), Some(to)) =
                    (seen, above.and_then(|up| pixel([posed[up][12], posed[up][13], posed[up][14]])))
                {
                    let up = above.map_or(at, |up| [posed[up][12], posed[up][13], posed[up][14]]);
                    lines.push((from, to, at, up));
                }
                answered.push(json!({
                    "name": held.rig.nodes[*bone].name,
                    "parent": above.map(|up| held.rig.nodes[up].name.clone()),
                    "at": at,
                    "pixel": seen.map(|[x, y]| [x + begins as f32, y]),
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
            for (row, line) in rgba.chunks_exact(width as usize * 4).enumerate() {
                let from = (row * (width * across) as usize + nth * width as usize) * 4;
                sheet[from..from + line.len()].copy_from_slice(line);
            }
            let view = json!({"at": at, "turn": turn, "fov": FOV, "near": near, "distance": distance, "view_projection": clip_matrix});
            if let Some(name) = name {
                views.push(json!({
                    "name": name, "yaw": yaw, "pitch": pitch, "x": begins, "view": view, "bones": answered,
                }));
            } else {
                alone = (view, json!(answered));
            }
        }
        let (view, bones) = alone;
        let (min, max) = held.bounds;
        // The picture as text in the answer, or as it is to who asked for the bytes.
        let png = crate::picture::encode(width * across, height, &sheet);
        let png = match raw {
            Some(raw) => {
                *raw = png;
                Value::Null
            }
            None => json!(crate::commands::base64(&png)),
        };
        let triangles: u64 = held
            .model
            .meshes
            .iter()
            .flat_map(|mesh| &mesh.primitives)
            .map(|primitive| u64::from(primitive.levels.first().map_or(0, |level| level.count / 3)))
            .sum();
        let clips: Vec<Value> = held
            .rig
            .clips
            .iter()
            .map(|clip| json!({"name": clip.name, "seconds": clip.seconds, "loops": clip.loops}))
            .collect();
        Ok(json!({
            "png": png, "width": width * across, "height": height,
            "view": view,
            "views": if views.is_empty() { Value::Null } else { json!(views) },
            "bounds": {"min": min, "max": max},
            "triangles": triangles,
            "clips": clips,
            "bones": bones,
        }))
    }
}

#[cfg(feature = "render")]
pub(crate) use draw::Studio;

/// The model file `file` from each of `views` ([`VIEWS`] by name), each `size` pixels, side
/// by side, with no game served: the PNG file's bytes, and `assets.picture`'s answer for it
/// with no `png`. For `frost cook FILE --stills`.
#[cfg(feature = "render")]
pub fn stills(
    file: &std::path::Path,
    views: &[&str],
    size: (u32, u32),
) -> Result<(Vec<u8>, Value), RemoteError> {
    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut args = serde_json::Map::new();
    args.insert("path".to_owned(), json!(name));
    args.insert("width".to_owned(), json!(size.0));
    args.insert("height".to_owned(), json!(size.1));
    args.insert("views".to_owned(), json!(views));
    let asked = asked(&Args::of(&args))?;
    let source = crate::source::Source::disk();
    let bytes = source
        .raw(file)
        .map(|bytes| bytes.into_owned())
        .map_err(|error| bad(format!("{} cannot be read: {error}.", frost_platform::slashed(file))))?;
    let mut png = Vec::new();
    let answer = draw::model(&mut None, &source, &asked, (file, bytes), Some(&mut png))?;
    Ok((png, answer))
}
