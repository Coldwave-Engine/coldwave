//! Things posed by their `Pose`: each picture, every thing whose `Mesh` names a model with
//! a rig is drawn with that model's own meshes, bent on the device by the joints of its
//! pose (`skins.rs`; `frost_gfx`'s `skin.wgsl`). The CPU works out only the joints, with
//! `+ - * /` and square roots, the same bits in a browser; the corners are the device's.
//!
//! What keeps hundreds of them cheap:
//! - a pose is worked out once for every thing that shows it: the same model, the same
//!   clip at the same moment (to a step, or to a [`PARTS`]th of one in a picture between two
//!   steps), the same fade. A thing that holds another at a joint (`Parent.joint`) is posed at
//!   its own moment exactly, as the world places what it holds, and shares that pose with
//!   every thing at the same moment; only a thing with a `Bone` of its own has a pose of its own;
//! - a pose is a slot of a pool kept from picture to picture, its joints a run of the
//!   frame's, worked out again only when the pose it shows changed. Every thing on one
//!   model is one instanced draw a part, whatever pose it shows;
//! - a thing outside the picture and outside what either shadow map sees (its box at
//!   rest, half as large again, all beyond one side of each) is not posed: it can show in
//!   neither the picture nor a shadow in it. It keeps the slot it had until it is seen.
//!
//! None of this is in the world: a pose's rounding and sharing are the picture's alone,
//! and the world, its checksum, a snapshot and a recording are as they were. A tool that
//! asks what a pixel shows has a pose's shapes worked out on the CPU then, and only then
//! ([`super::Painter::shape_poses`]).

use std::collections::HashMap;

use frost_assets::rig::Rig;
use frost_core::{Mat4, World};

#[cfg(feature = "protocol")]
use super::meshes::{moves, parts_moved};
use super::skins::Plan;

#[path = "swing.rs"]
mod swing;
pub(crate) use swing::Swinging;

/// The fixed steps of a second, which a pose's moments are counted by. Things on one clip in
/// one step share a pose; nothing is lost to it. Only the picture is rounded: `Pose.time` in
/// the world is as it was.
const STEPS: f32 = 60.0;

/// The parts of a step a pose's moments are counted in by a picture between two steps (a
/// display faster than the game, a moment of a film's shutter), so a body moves as evenly as
/// the place it stands at. A picture of a step counts whole ones.
const PARTS: i32 = 16;

/// A thing drawn shorter than this many pixels in the picture is far off: its pose is
/// counted in [`FAR_STEPS`] steps (fifteen moments a second), so far crowds share more
/// poses and work fewer out again. Every nearer thing keeps every moment.
const FAR_PIXELS: f32 = 64.0;

/// See [`FAR_PIXELS`].
const FAR_STEPS: i32 = 4;

/// A model with a rig, kept whole beside the renderer's copy: what is posed from.
#[derive(Clone)]
pub(crate) struct Rigged {
    pub(crate) name: String,
    /// The model without its rig, which is [`Rigged::rig`]: read only by the protocol's
    /// tools, which work out a pose's shapes on the CPU, so a shipped player keeps none.
    #[cfg(feature = "protocol")]
    pub(crate) model: frost_assets::Model,
    /// Its nodes, skins and clips: one copy, which the world's skeleton of this model
    /// shares (`bones::Skeleton`), so a model's clips are in memory once.
    pub(crate) rig: Option<std::sync::Arc<frost_assets::rig::Rig>>,
    #[cfg(feature = "protocol")]
    rest: Vec<[f32; 16]>,
    /// Its list of joints, which the device bends its meshes by.
    pub(super) plan: Plan,
    /// The box round the model at rest, half as large again: what is tested against the view.
    reach: ([f32; 3], [f32; 3]),
    /// Why it is drawn with none of its shapes, where it is ([`super::Painter::leave_shapes`]).
    shapeless: Option<String>,
}

/// The rig of the model a thing's `Mesh` names, where it has one.
pub(super) fn rig_of<'a>(rigged: &'a [Rigged], world: &World, entity: frost_core::Entity) -> Option<&'a Rig> {
    let mesh = world.component("Mesh")?;
    let file = &world.column_str(mesh, "file")?[world.row(entity, mesh)?];
    rigged.iter().find(|model| model.name == *file)?.rig.as_deref()
}

/// One pose: the clip (its place among the model's; -1 for none or one it has not, the
/// rest) and its moment, the clip faded from and its, and the fade's own bits. A moment is
/// counted in [`PARTS`] of a step, or is the time's own bits for a thing posed `exact`ly; `own`
/// is the thing and the world's stamp for one posed by a `Bone` of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Key {
    clip: i32,
    at: u32,
    from: i32,
    from_at: u32,
    blend: u32,
    exact: bool,
    own: Option<(u32, u64)>,
    /// How what hangs from the thing swings, of its own too.
    swung: Option<swing::Shown>,
}

impl Key {
    /// The nodes of `rig` as this pose places them, what swings swung; `entity` is a thing
    /// that shows it.
    fn nodes(
        &self,
        rig: &Rig,
        (blends, swinging): (&[frost_core::Blend], &Swinging),
        world: &World,
        entity: frost_core::Entity,
    ) -> frost_assets::rig::Posed {
        let mut posed = match self.exact {
            true => crate::bones::nodes(rig, blends, world, entity, &[]),
            false => rig.posed_mixed(
                clip_at(rig, self.clip, self.at),
                clip_at(rig, self.from, self.from_at),
                f32::from_bits(self.blend),
            ),
        };
        swinging.lay(self.swung, &mut posed.nodes);
        posed
    }
}

/// A pose of the pool: the model it is a pose of, the pose it shows, the first of its
/// joints among the frame's, its shapes' name, and the pose its shapes are of when a tool
/// asked for them.
pub(crate) struct Slot {
    /// The rigged model, by its place in the painter's.
    model: usize,
    key: Option<Key>,
    first: u32,
    name: String,
    #[cfg(feature = "protocol")]
    shaped: Option<Key>,
}

impl super::Painter {
    /// Empties the pool of poses, giving its memory back: the next picture works out the
    /// poses it shows again. The answer is the bytes the pool held.
    pub(crate) fn forget_poses(&mut self) -> usize {
        let joints = std::mem::take(self.renderer.joints_mut());
        let held = joints.capacity() * size_of::<[f32; 4]>()
            + self.slots.capacity() * size_of::<Slot>()
            + self.drawn_as.capacity() * size_of::<(u32, usize)>();
        (self.slots, self.drawn_as) = (Vec::new(), Vec::new());
        self.renderer.forget_shapes();
        held
    }

    /// Keeps `model` (kept as `name`) to pose from when it has a rig, with the `plan` its
    /// parts on the device were skinned by.
    pub(crate) fn keep_rig(&mut self, name: &str, model: &frost_assets::Model, plan: Option<Plan>) {
        self.rigged.retain(|rigged| rigged.name != name);
        // The pool is the rigged models' by their places, which this changes: made again.
        self.forget_poses();
        let (Some(_), Some(plan)) = (&model.rig, plan) else { return };
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (data, _) in self.renderer.model(name).into_iter().flatten() {
            for p in &data.positions {
                for axis in 0..3 {
                    min[axis] = min[axis].min(p[axis]);
                    max[axis] = max[axis].max(p[axis]);
                }
            }
        }
        let reach = match min[0] <= max[0] {
            true => {
                let middle: [f32; 3] = std::array::from_fn(|axis| (min[axis] + max[axis]) / 2.0);
                let half: [f32; 3] = std::array::from_fn(|axis| (max[axis] - min[axis]) * 0.75);
                (std::array::from_fn(|a| middle[a] - half[a]), std::array::from_fn(|a| middle[a] + half[a]))
            }
            false => ([0.0; 3], [0.0; 3]),
        };
        // Its pictures are the renderer's now: the copy kept to be posed holds none of their
        // bytes, which are in place in the model's blob and would keep all of it alive.
        #[cfg(feature = "protocol")]
        let (model, rig) = {
            let mut model = model.clone();
            for image in &mut model.images {
                image.cooked = frost_assets::mesh::Shared::default();
            }
            let rig = model.rig.take().map(std::sync::Arc::new);
            (model, rig)
        };
        #[cfg(not(feature = "protocol"))]
        let rig = model.rig.clone().map(std::sync::Arc::new);
        self.rigged.push(Rigged {
            name: name.to_owned(),
            #[cfg(feature = "protocol")]
            rest: rig.as_ref().map_or_else(Vec::new, |rig| rig.pose(None, 0.0)),
            #[cfg(feature = "protocol")]
            model,
            rig,
            plan,
            reach,
            shapeless: None,
        });
    }

    /// Has the model kept as `name` drawn with none of its shapes, for the reason `why`: a face
    /// half of which moves is torn.
    pub(super) fn leave_shapes(&mut self, name: &str, why: String) {
        let rigged = self.rigged.iter_mut().find(|rigged| rigged.name == name && rigged.shapeless.is_none());
        let (Some(rigged), Some(parts)) = (rigged, self.renderer.model(name)) else { return };
        rigged.shapeless = Some(why);
        #[cfg(feature = "protocol")]
        for primitive in rigged.model.meshes.iter_mut().flat_map(|mesh| &mut mesh.primitives) {
            primitive.shapes.clear();
        }
        let mut parts = parts.clone();
        parts.iter_mut().for_each(|(data, _)| data.shapes.clear());
        self.renderer.set_model(name, parts);
    }

    /// The models drawn with none of the shapes their files have, and why.
    #[cfg(feature = "protocol")]
    pub(crate) fn shapes_left(&self) -> impl Iterator<Item = (&str, &str)> {
        self.rigged.iter().filter_map(|rigged| Some((rigged.name.as_str(), rigged.shapeless.as_deref()?)))
    }

    /// Keeps the rig of the model `name`, when it has one, as the game `before` kept it.
    pub(super) fn keep_rig_of(&mut self, name: &str, before: &Self) {
        self.rigged.retain(|rigged| rigged.name != name);
        self.forget_poses();
        self.rigged.extend(before.rigged.iter().find(|rigged| rigged.name == name).cloned());
    }

    /// Draws the thing in slot `slot` at `time` seconds into `clip` in the pictures drawn
    /// until it is given None (`frame.capture {pose}`), in place of its `Pose`, whose world
    /// is not touched. Refused in words, naming the model's clips, for a thing whose
    /// `Mesh` names no model with clips or a clip its model has not.
    /// The pose asked for the pictures of this answer, if any: the thing's slot, the clip,
    /// and the time's bits.
    #[cfg(feature = "protocol")]
    pub(crate) fn asked_pose(&self) -> Option<(u32, String, u32)> {
        self.pose_asked.as_ref().map(|(slot, clip, time)| (*slot, clip.clone(), time.to_bits()))
    }

    #[cfg(feature = "protocol")]
    pub(crate) fn ask_pose(&mut self, asked: Option<(u32, &str, String, f32)>) -> Result<(), String> {
        let Some((slot, file, clip, time)) = asked else {
            self.pose_asked = None;
            return Ok(());
        };
        let clips: Vec<&str> = self
            .rigged
            .iter()
            .find(|rigged| rigged.name == file)
            .and_then(|rigged| rigged.rig.as_ref())
            .map(|rig| rig.clips.iter().map(|clip| clip.name.as_str()).collect())
            .unwrap_or_default();
        if clips.is_empty() {
            return Err(format!("its Mesh names \"{file}\", a model with no clips to play"));
        }
        if !clips.contains(&clip.as_str()) {
            return Err(format!("\"{clip}\" is no clip of {file}, which has {}", clips.join(", ")));
        }
        self.pose_asked = Some((slot, clip, time));
        Ok(())
    }

    /// Has each clip of the project's `[poses]` go round or hold its end as it says (`loop`,
    /// true when left out), in every model the game loads with a clip of that name, over
    /// what the cook found ([`frost_assets::rig::LOOP_SLACK`]): the author's word wins. Refuses
    /// (`E0486`) one whose `seconds` are not those of such a clip: every event of it would
    /// come at the wrong moment. A clip no loaded model has is passed over (a script may name
    /// a model later). `project` is the project file, for the error.
    pub(crate) fn check_poses(
        &mut self,
        poses: &[frost_core::PoseEvents],
        project: &std::path::Path,
    ) -> Result<(), crate::error::RemoteError> {
        // Poses are a 3D game's: a program without 3D has none ([`frost_gfx::Three`]).
        if frost_gfx::Three::new().is_none() {
            return Ok(());
        }
        for said in poses {
            for rigged in &mut self.rigged {
                // The one owner while a game loads; a rig that is shared already is copied.
                let Some(rig) = rigged.rig.as_mut().map(std::sync::Arc::make_mut) else { continue };
                let Some(at) = rig.clips.iter().position(|clip| clip.name == said.clip) else { continue };
                // Root motion is taken out first, so a clip that walks off goes round in place.
                if !said.root.is_empty() {
                    let mut named = rig.nodes.iter().enumerate().filter(|(_, node)| node.name == said.root);
                    let Some((node, _)) = named.next().filter(|_| named.next().is_none()) else {
                        return Err(crate::error::RemoteError::Material {
                            code: "E0574",
                            path: project.to_owned(),
                            reason: format!(
                                "`[poses] {}` takes its root motion from `{}`, which {} has not once: name one of its joints, as `root = \"Hips\"`",
                                said.clip, said.root, rigged.name
                            ),
                        });
                    };
                    rig.take_travel(at, node);
                }
                let clip = &mut rig.clips[at];
                match (said.looped, clip.loops) {
                    // Made to go round with no tick where it starts again (`Clip::go_round`).
                    (true, false) => clip.go_round(),
                    _ => clip.loops = said.looped,
                }
                if (clip.seconds - said.seconds).abs() <= 0.0005 {
                    continue;
                }
                let long = |seconds: f32| match seconds == 1.0 {
                    true => "1 second".to_owned(),
                    false => format!("{seconds} seconds"),
                };
                return Err(crate::error::RemoteError::Material {
                    code: "E0486",
                    path: project.to_owned(),
                    reason: format!(
                        "`[poses] {}` says the clip lasts {}, and {}'s clip {} lasts {}: write `seconds = {}`, or every event of it comes at the wrong moment",
                        said.clip,
                        long(said.seconds),
                        rigged.name,
                        clip.name,
                        long(clip.seconds),
                        clip.seconds,
                    ),
                });
            }
        }
        Ok(())
    }

    /// Gives every rigged model that has no clip of a name `[poses]` borrows from another
    /// model file that file's clip, bound to its joints by name or by `[rigs]`
    /// ([`frost_assets::rig::Rig::borrow`]): once, as the game loads, after the clip is made
    /// to go round as `[poses]` says. A model with a clip of that name keeps its own; one
    /// none of whose joints the clip moves gets none. Refuses (`E0604`) a file the game did
    /// not load as a model with joints, or one with no clip of that name.
    pub(crate) fn borrow_clips(
        &mut self,
        acting: &crate::project::Acting,
        project: &std::path::Path,
    ) -> Result<(), crate::error::RemoteError> {
        // Poses are a 3D game's: a program without 3D has none ([`frost_gfx::Three`]).
        if frost_gfx::Three::new().is_none() {
            return Ok(());
        }
        let refused = |reason: String| crate::error::RemoteError::Material {
            code: "E0604",
            path: project.to_owned(),
            reason,
        };
        for (clip, file) in &acting.borrowed {
            let source =
                self.rigged.iter().find(|rigged| rigged.name == *file).and_then(|rigged| rigged.rig.clone());
            let Some(source) = source else {
                return Err(refused(format!("`[poses] {clip}` is borrowed from {file}, which the game did not load as a model with joints: name a glTF file with a skin")));
            };
            let Some(made) = source.clips.iter().find(|made| made.name == *clip) else {
                let has: Vec<&str> = source.clips.iter().map(|c| c.name.as_str()).collect();
                return Err(refused(format!(
                    "`[poses] {clip}` is borrowed from {file}, which has no clip {clip}: it has {}",
                    has.join(", ")
                )));
            };
            let names =
                acting.rigs.iter().find(|(rig, _)| rig == file).map_or(&[][..], |(_, names)| &names[..]);
            for rigged in self.rigged.iter_mut().filter(|rigged| rigged.name != *file) {
                let Some(rig) = rigged.rig.as_mut().map(std::sync::Arc::make_mut) else { continue };
                if rig.clips.iter().any(|own| own.name == *clip) {
                    continue;
                }
                if let Some(borrowed) = rig.borrow(&source, made, names) {
                    rig.clips.push(borrowed);
                }
            }
        }
        Ok(())
    }

    /// `W0461` for each clip a `Pose` of the world plays that the cook found holds its end
    /// though it nearly ends where it began (no channel misses by more than ten times its
    /// slack): a cycle a little off, which the project's `[poses]` can say goes round. A clip
    /// `[poses]` names is the author's to say and is passed over, as is one that misses by
    /// more (a death, a strike), which is meant to hold.
    #[cfg(feature = "protocol")]
    pub(crate) fn nearly_round(&self, world: &World, poses: &[frost_core::PoseEvents]) -> Vec<String> {
        let (Some(pose), Some(mesh)) = (world.component(frost_core::POSE), world.component("Mesh")) else {
            return Vec::new();
        };
        let (clips, files) = (world.column_str(pose, "clip"), world.column_str(mesh, "file"));
        let (Some(clips), Some(files)) = (clips, files) else { return Vec::new() };
        let mut out: Vec<String> = Vec::new();
        for entity in world.entities(pose) {
            let (Some(at), Some(row)) = (world.row(entity, mesh), world.row(entity, pose)) else { continue };
            let Some(rigged) = self.rigged.iter().find(|rigged| rigged.name == files[at]) else { continue };
            let Some(rig) = rigged.rig.as_deref() else { continue };
            let Some(clip) = rig.clips.iter().find(|clip| clip.name == clips[row]) else { continue };
            // A face goes from the rest to all of it, and holds that.
            let face = clip.name.starts_with("face.");
            if clip.loops || face || poses.iter().any(|said| said.clip == clip.name) {
                continue;
            }
            let Some(miss) = clip.miss() else { continue };
            let slack = frost_assets::rig::LOOP_SLACK[usize::from(miss.path.min(2))];
            if miss.off > slack * 10.0 {
                continue;
            }
            let joint = || rig.nodes.get(miss.node).map_or("?", |node| node.name.as_str());
            let shape = || rig.shapes.get(miss.node).map_or("?", |shape| shape.name.as_str());
            let (kind, of, what, unit) = match miss.path {
                0 => ("joint", joint(), "place", " m"),
                1 => ("joint", joint(), "turn", " degrees"),
                2 => ("joint", joint(), "size", ""),
                _ => ("shape", shape(), "weight", ""),
            };
            let message = format!(
                "W0461 {}: clip {} holds its end: {kind} {of}'s {what} ends {:.4}{unit} from where it began, past the {slack}{unit} a clip may miss by and still go round. To have it go round, write `[poses] {} = {{ seconds = {}, loop = true }}` in the project file.",
                rigged.name, clip.name, miss.off, clip.name, clip.seconds
            );
            if !out.contains(&message) {
                out.push(message);
            }
        }
        out
    }

    /// Poses every thing whose `Mesh` names a model with a rig and that has a `Pose` (or
    /// holds a thing at a joint, or has a `Bone`), as the top of this file says, and has the
    /// renderer draw each bent by its pose's joints. A clip the model has not is its rest.
    /// Called before each picture. A game with a rigged model has the device's skinned
    /// pipelines made at its first picture, as it loads, not when a posed thing first shows.
    /// `live` is the window's own picture, which says how near what swings is.
    pub(crate) fn pose_things(&mut self, world: &World, gfx: &mut frost_gfx::Gfx, live: bool) {
        // Outlines, variants and poses are a 3D game's ([`frost_gfx::Three`]).
        if frost_gfx::Three::new().is_none() {
            return;
        }
        // A thing outlined in a game whose scenes and scripts named no `Outline` (a script
        // that made the name from parts): its graph made again now, once, before this
        // picture, under the span that says it was late.
        let outlining = world.component("Outline").is_some_and(|outline| world.len(outline) > 0);
        if outlining && !self.drawing.outlined {
            let _late = frost_profile::span("pipeline.late");
            self.can_draw.outline = true;
            self.drawing.outline();
            // Refused, it is said again by the picture's own `ready`.
            let _ = self.drawing.ready(gfx);
        }
        // Likewise a speck that fades before a surface (`Emitter.depth_fade`) in a game whose
        // scenes and scripts did not name it, or one that lies on the ground (`face`, which
        // only this finds): the graph that draws how far ahead each is.
        #[cfg(feature = "3d")]
        if !self.drawing.outlined && fades(world) {
            let _late = frost_profile::span("pipeline.late");
            self.can_draw.fades = true;
            self.drawing.outline();
            let _ = self.drawing.ready(gfx);
        }
        // And a lamp that lights the fog where no scene or script gave a `Light` its `fog`.
        #[cfg(feature = "3d")]
        if !self.drawing.fog_lit && super::fogged::asked(world) {
            let _late = frost_profile::span("pipeline.late");
            self.can_draw.fog_lights = true;
            self.drawing.light_fog();
            let _ = self.drawing.ready(gfx);
        }
        // And a camera whose lens no scene or script gave its `blur`.
        #[cfg(feature = "3d")]
        if !self.drawing.lens && super::focused::asked(world) {
            let _late = frost_profile::span("pipeline.late");
            self.can_draw.lens = true;
            self.drawing.focus();
            let _ = self.drawing.ready(gfx);
        }
        // And a world with more lamps than the strongest that no one scene or script said.
        #[cfg(feature = "3d")]
        if self.count_lamps(world) {
            let _late = frost_profile::span("pipeline.late");
            let _ = self.drawing.ready(gfx);
        }
        self.can_draw.grass |= !self.can_draw.grass && self.renderer.has_grass(world);
        self.can_draw.fur |= world.component(frost_core::FUR).is_some();
        self.warm_variants(gfx);
        self.pose_joints(world, live);
    }

    /// Has the lit pipelines light by more lamps than the strongest once `world` holds more
    /// ([`super::graph::Drawing::light_many`]); whether that is new.
    #[cfg(feature = "3d")]
    pub(crate) fn count_lamps(&mut self, world: &World) -> bool {
        let new = !self.drawing.many_lit && self.renderer.can_light_more(world);
        if new {
            self.can_draw.many = true;
            self.drawing.light_many();
        }
        new
    }

    /// Has the device make the variants of the lit pipelines the game can draw with (its
    /// warm list, `frost_gfx`'s `run/warm.rs`): posed for a rigged model, through a door for
    /// levels of detail or a far cut, for models drawn from pictures far off, a painted ground's, and what its scenes and scripts name ([`super::graph::drawn_with`]).
    /// Before the first picture, so none is made while it plays; again before each, which
    /// makes only those of pipelines made since.
    pub(crate) fn warm_variants(&mut self, gfx: &mut frost_gfx::Gfx) {
        let models = frost_gfx::Warm {
            posed: !self.rigged.is_empty() || self.renderer.grows(),
            doors: self.renderer.has_doors(),
            impostors: self.renderer.far_models().next().is_some(),
            painted: self.renderer.has_painted_ground(),
            ..Default::default()
        };
        gfx.warm(self.can_draw.or(models));
    }

    /// CPU preparation is independent of a device: only joint palettes are per pose.
    pub(crate) fn pose_joints(&mut self, world: &World, live: bool) {
        let (Some(pose), Some(mesh)) = (world.component(frost_core::POSE), world.component("Mesh")) else {
            return;
        };
        if self.rigged.is_empty() {
            return;
        }
        let _span = frost_profile::span("render.pose");
        self.swing_drawn(world);
        // A column at a time: each field of every Pose by its row, each Mesh's file by its.
        const DECLARED: &str = "the 3D painter and Pose declared these fields";
        let words = |component, field| world.column_str(component, field).expect(DECLARED);
        let numbers = |field| world.column_f32(pose, field).expect(DECLARED);
        let (clips, froms, files) = (words(pose, "clip"), words(pose, "from"), words(mesh, "file"));
        let (times, from_times, blends) = (numbers("time"), numbers("from_time"), numbers("blend"));
        let last: HashMap<u32, usize> = self.drawn_as.iter().copied().collect();
        // Which things are posed at their own moment exactly, read once a picture: those
        // that hold a thing at a joint, and those with a `Bone` of their own (`owned`).
        let (exact, owned) = exactly(world, &self.blends);
        // Which rigged model a file is, worked out once a file a picture.
        let mut models: Vec<(&str, Option<usize>)> = Vec::new();
        // The things to pose: those with a `Pose`, posed exactly or swinging, whose `Mesh` is
        // rigged.
        let mut unposed: Vec<frost_core::Entity> = exact
            .iter()
            .filter_map(|index| world.entity_at(*index))
            .chain(self.swinging.entities())
            .collect();
        unposed.retain(|e| world.row(*e, pose).is_none());
        unposed.sort_unstable_by_key(|e| e.index());
        unposed.dedup();
        let mut posed = Vec::new();
        for entity in world.entities(pose).chain(unposed) {
            let Some(at) = world.row(entity, mesh) else { continue };
            let file = files[at].as_str();
            let model = match models.iter().find(|(known, _)| *known == file) {
                Some((_, model)) => *model,
                None => {
                    let model = self.rigged.iter().position(|rigged| rigged.name == file);
                    models.push((file, model));
                    model
                }
            };
            posed.extend(model.map(|model| (entity, model)));
        }
        // With none, nothing of the frame's view is worked out for them.
        let views = match posed.is_empty() {
            true => None,
            false => self.renderer.frame_lighting(world, self.camera),
        };
        // What each thing in the picture shows, and what each outside it showed last.
        let mut wanted: Vec<(u32, usize, Key)> = Vec::new();
        let mut drawn: Vec<(u32, usize)> = Vec::new();
        let mut looked: Vec<(frost_core::Entity, f32)> = Vec::new();
        let near = if self.swinging.between() { PARTS } else { 1 };
        for (entity, at) in posed {
            let row = world.row(entity, pose);
            let rigged = &self.rigged[at];
            let mut exact = exact.binary_search(&entity.index()).is_ok();
            let (mut parts, mut every) = (near, 1);
            let swung = self.swinging.shown(entity.index());
            let looks = live && swung.is_some();
            let place = world.place(entity).filter(|_| !exact || looks);
            if let (Some(view), Some(place)) = (views.as_ref(), place) {
                let placed = Mat4::of(&place).0;
                let pixels = drawn_height(&view.clip, &placed, rigged.reach) * self.camera.top.abs();
                if pixels < FAR_PIXELS {
                    (parts, every) = (1, FAR_STEPS);
                }
                // The sun's map (or each of its cascades), the spot's and every face of the
                // shadow atlas.
                let atlas = view.faces.iter().flatten().map(|face| face.shadow);
                let shadowed = view
                    .sun_maps()
                    .chain(view.spot_shadow.map(|spot| spot.shadow))
                    .chain(atlas)
                    .any(|shadow| seen(&shadow.clip, &placed, rigged.reach));
                // Past its far cut nothing of it is drawn, nor its shadow.
                let (low, high) = rigged.reach;
                let middle: [f32; 3] = std::array::from_fn(|a| (low[a] + high[a]) / 2.0);
                let at: [f32; 3] = std::array::from_fn(|r| {
                    placed[r] * middle[0]
                        + placed[4 + r] * middle[1]
                        + placed[8 + r] * middle[2]
                        + placed[12 + r]
                });
                let away = (0..3).map(|a| (at[a] - view.eye[a]).powi(2)).sum::<f32>().sqrt();
                let cut = self.renderer.is_cut(world, entity, away);
                let unseen = (!seen(&view.clip, &placed, rigged.reach) && !shadowed) || cut;
                if looks {
                    looked.push((entity, if unseen { 0.0 } else { pixels }));
                }
                if unseen && !exact {
                    if let Some(slot) = last.get(&entity.index()) {
                        drawn.push((entity.index(), *slot));
                    }
                    continue;
                }
            }
            let Some(rig) = rigged.rig.as_deref() else { continue };
            let clip_of =
                |name: &str| rig.clips.iter().position(|clip| clip.name == name).map_or(-1, |at| at as i32);
            let moment = |clip: i32, time: f32| -> u32 {
                let count = usize::try_from(clip)
                    .ok()
                    .and_then(|clip| rig.clips.get(clip))
                    .map_or(0, |clip| (clip.moment(time) * STEPS * parts as f32).round() as i32);
                ((count + every / 2) / every * every * (PARTS / parts)) as u32
            };
            let (mut clip, mut time) =
                (row.map_or(-1, |r| clip_of(&clips[r])), row.map_or(0.0, |r| times.at(r)));
            let blend = row.map_or(1.0, |r| blends.at(r));
            let mut from = row.map_or(-1, |r| clip_of(&froms[r]));
            let from_time = row.map_or(0.0, |r| from_times.at(r));
            // A pose asked for this picture alone (`frame.capture {pose}`): its clip at its
            // time, with no fade; nothing of the world is read for it, nor written.
            let asked = self.pose_asked.as_ref().filter(|(slot, _, _)| *slot == entity.index());
            if let Some((_, asked, at)) = asked {
                (clip, time, from, exact) = (clip_of(asked), *at, -1, false);
            }
            let swung = swung.filter(|_| asked.is_none());
            let key = match exact {
                // As the world places what it holds: its own time, fade and blend, to the bit
                // (`bones::nodes`, which fades from the rest when the clip faded from is none).
                true => {
                    let whole = blend >= 1.0;
                    Key {
                        clip,
                        at: time.to_bits(),
                        from: if whole { -1 } else { from },
                        from_at: if whole { 0 } else { from_time.to_bits() },
                        blend: if whole { 1.0f32.to_bits() } else { blend.to_bits() },
                        exact,
                        own: owned
                            .binary_search(&entity.index())
                            .is_ok()
                            .then(|| (entity.index(), crate::bones::stamp(world))),
                        swung,
                    }
                }
                // A fade is kept to its own bits: things that began one together share it.
                false => {
                    let fading = asked.is_none() && row.is_some_and(|r| !froms[r].is_empty()) && blend < 1.0;
                    Key {
                        clip,
                        at: moment(clip, time),
                        from: if fading { from } else { -1 },
                        from_at: if fading { moment(from, from_time) } else { 0 },
                        blend: if fading { blend.to_bits() } else { 1.0f32.to_bits() },
                        exact,
                        own: None,
                        swung,
                    }
                }
            };
            wanted.push((entity.index(), at, key));
        }
        looked.into_iter().for_each(|(entity, pixels)| self.swing_seen(entity, pixels));
        // Each pose wanted, once: a slot already showing it keeps it; the rest take a slot
        // no pose of this picture holds and no thing outside it still shows, or a new one.
        let mut taken = vec![false; self.slots.len()];
        for (_, slot) in &drawn {
            taken[*slot] = true;
        }
        let mut holds: HashMap<(usize, Key), (usize, frost_core::Entity)> = HashMap::new();
        let showing: HashMap<(usize, Key), usize> = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(at, slot)| Some(((slot.model, slot.key?), at)))
            .collect();
        let mut fresh: Vec<(usize, usize, Key, frost_core::Entity)> = Vec::new();
        for (index, at, key) in &wanted {
            if holds.contains_key(&(*at, *key)) {
                continue;
            }
            let Some(entity) = world.entity_at(*index) else { continue };
            match showing.get(&(*at, *key)).copied() {
                Some(slot) => {
                    taken[slot] = true;
                    holds.insert((*at, *key), (slot, entity));
                }
                None => {
                    holds.insert((*at, *key), (usize::MAX, entity));
                    fresh.push((usize::MAX, *at, *key, entity));
                }
            }
        }
        for (slot, at, key, entity) in &mut fresh {
            let free = (0..self.slots.len()).find(|s| !taken[*s] && self.slots[*s].model == *at);
            *slot = match free {
                Some(free) => free,
                None => {
                    let name = format!("{}#pose {}", self.rigged[*at].name, self.slots.len());
                    let joints = self.renderer.joints_mut();
                    let plan = &self.rigged[*at].plan;
                    let first = (joints.len() / 3) as u32 + plan.before;
                    joints.resize((first + plan.joints) as usize * 3, [0.0; 4]);
                    self.slots.push(Slot {
                        model: *at,
                        key: None,
                        first,
                        name,
                        #[cfg(feature = "protocol")]
                        shaped: None,
                    });
                    taken.push(false);
                    self.slots.len() - 1
                }
            };
            taken[*slot] = true;
            holds.insert((*at, *key), (*slot, *entity));
        }
        for (slot, at, key, entity) in fresh {
            let rigged = &self.rigged[at];
            let Some(rig) = rigged.rig.as_deref() else { continue };
            let posed = key.nodes(rig, (&self.blends, &self.swinging), world, entity);
            let first = self.slots[slot].first as usize;
            rigged.plan.pose(rig, &posed, self.renderer.joints_mut(), first);
            frost_profile::count("posed_bytes", u64::from(rigged.plan.before + rigged.plan.joints) * 48);
            frost_profile::count("posed", 1);
            self.slots[slot].key = Some(key);
        }
        for (entity, at, key) in wanted {
            if let Some((slot, _)) = holds.get(&(at, key)) {
                drawn.push((entity, *slot));
            }
        }
        frost_profile::count("poses", holds.len() as u64);
        let skinned = drawn.iter().map(|(entity, at)| {
            let slot = &self.slots[*at];
            (*entity, slot.first + 1, slot.name.clone())
        });
        let skinned = skinned.collect();
        self.drawn_as = drawn;
        self.renderer.set_posed(skinned);
    }

    #[cfg(feature = "protocol")]
    /// Works out on the CPU the shapes of every pose the last picture drew that a tool may
    /// ask about (what a pixel shows, where a thing stands), for the renderer to answer
    /// with: a pose's model, its corners moved as the device bent them. Only poses whose
    /// shapes are not kept yet are worked out.
    pub(crate) fn shape_poses(&mut self, world: &World) {
        for (index, at) in self.drawn_as.clone() {
            let slot = &self.slots[at];
            let (Some(key), Some(entity)) = (slot.key, world.entity_at(index)) else { continue };
            if slot.shaped == Some(key) {
                continue;
            }
            let rigged = &self.rigged[slot.model];
            let Some(rig) = rigged.rig.as_deref() else { continue };
            let posed = key.nodes(rig, (&self.blends, &self.swinging), world, entity);
            let moved = moves(rig, &rigged.rest, &posed.nodes);
            let shapes = parts_moved(&rigged.model, &moved, &posed.shapes).into_iter();
            let Some(kept) = self.renderer.model(&rigged.name) else { continue };
            let parts = shapes.zip(kept).map(|((data, _, _), (_, look))| (data, look.clone())).collect();
            let name = slot.name.clone();
            self.renderer.set_shapes(&name, parts);
            self.slots[at].shaped = Some(key);
        }
    }
}

#[cfg(test)]
#[path = "posing_kept.rs"]
mod kept_tests;
#[cfg(all(test, feature = "protocol"))]
#[path = "posing_memory.rs"]
mod memory_tests;

/// The things posed at their own moment exactly, by slot, in order: every thing that holds
/// another at a joint, every thing a `Bone`, a `Layer`, a `Foot`, a `Hand` or a `Gaze` names,
/// and every thing whose pose plays or fades from a blend, or from a fade it cut short; and all
/// but the first of those alone.
fn exactly(world: &World, blends: &[frost_core::Blend]) -> (Vec<u32>, Vec<u32>) {
    let mut owned = Vec::new();
    for part in ["Bone", frost_core::LAYER, frost_core::FOOT, frost_core::HAND, frost_core::GAZE] {
        if let Some(part) = world.component(part) {
            let names = world.column_str(part, "of").unwrap_or(&[]);
            owned.extend(names.iter().filter_map(|name| world.named(name)).map(|entity| entity.index()));
        }
    }
    if let Some(gaze) = frost_core::gaze(world) {
        owned.extend(world.entities(gaze).map(|entity| entity.index()));
    }
    if let Some(pose) = world.component(frost_core::POSE) {
        let blended = |name: &String| blends.iter().any(|blend| blend.name == *name);
        let [clips, froms, unders] =
            ["clip", "from", "under"].map(|field| world.column_str(pose, field).unwrap_or(&[]));
        // Most games have none of either.
        let some = !blends.is_empty() || unders.iter().any(|under| !under.is_empty());
        for entity in world.entities(pose).filter(|_| some) {
            let row = world.row(entity, pose).expect("a thing with a Pose has its row");
            if blended(&clips[row]) || blended(&froms[row]) || !unders[row].is_empty() {
                owned.push(entity.index());
            }
        }
    }
    let mut exact = owned.clone();
    if let Some(parent) = world.component("Parent") {
        let holders = world.entities(parent).filter(|held| !world.parent_joint(*held).is_empty());
        exact.extend(holders.filter_map(|held| world.parent(held)).map(|holder| holder.index()));
    }
    for list in [&mut owned, &mut exact] {
        list.sort_unstable();
        list.dedup();
    }
    (exact, owned)
}

/// The colours of `frame.capture {overlay: "skeleton"}`: a bone, and a joint.
#[cfg(feature = "protocol")]
const BONE: [u8; 3] = [0xff, 0xec, 0x27];
#[cfg(feature = "protocol")]
const JOINT: [u8; 3] = [0xff, 0xff, 0xff];

#[cfg(feature = "protocol")]
impl super::Painter {
    /// Whether the game has a model with bones to draw.
    pub(crate) fn has_rigs(&self) -> bool {
        !self.rigged.is_empty()
    }

    /// Draws the bones of every thing the last picture posed over `rgba`, that picture's
    /// pixels (`size`, top row first): a line from each bone to the bone above it, then a
    /// square of 3 pixels at each joint, as the pose drawn places them (a pose asked for
    /// the picture's too), over everything and one pixel wide, with no smoothing.
    pub(crate) fn draw_skeletons(&self, world: &World, rgba: &mut [u8], (width, height): (u32, u32)) {
        let Some(clip) = self.renderer.view_projection() else { return };
        let (w, h) = (width as f32, height as f32);
        // A point of the world on the picture, in pixels from its top left; None behind the eye.
        let on_picture = |p: [f32; 3]| {
            let row = |r: usize| clip[r] * p[0] + clip[4 + r] * p[1] + clip[8 + r] * p[2] + clip[12 + r];
            let depth = row(3);
            (depth > 1e-6).then(|| (((row(0) / depth) + 1.0) * 0.5 * w, (1.0 - row(1) / depth) * 0.5 * h))
        };
        let mut dot = |x: i32, y: i32, colour: [u8; 3]| {
            if (0..width as i32).contains(&x) && (0..height as i32).contains(&y) {
                let at = (y as usize * width as usize + x as usize) * 4;
                rgba[at..at + 3].copy_from_slice(&colour);
                rgba[at + 3] = 0xff;
            }
        };
        let mut joints = Vec::new();
        for (index, slot) in &self.drawn_as {
            let slot = &self.slots[*slot];
            let (Some(key), Some(rigged)) = (slot.key, self.rigged.get(slot.model)) else { continue };
            let Some(rig) = rigged.rig.as_deref() else { continue };
            let Some(place) = world.entity_at(*index).and_then(|entity| world.place(entity)) else {
                continue;
            };
            let placed = Mat4::of(&place).0;
            let Some(entity) = world.entity_at(*index) else { continue };
            let nodes = key.nodes(rig, (&self.blends, &self.swinging), world, entity).nodes;
            let bones = rig.bones();
            let at = |bone: usize| {
                let m = frost_assets::rig::multiply(&placed, &nodes[bone]);
                on_picture([m[12], m[13], m[14]])
            };
            for &bone in &bones {
                let Some(from) = at(bone) else { continue };
                joints.push(from);
                let Some(to) = rig.bone_above(bone, &bones).and_then(at) else { continue };
                let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                let steps = dx.abs().max(dy.abs()).round().min(8192.0);
                if !steps.is_finite() {
                    continue;
                }
                for step in 0..=steps as i32 {
                    let along = if steps > 0.0 { step as f32 / steps } else { 0.0 };
                    dot((from.0 + dx * along).round() as i32, (from.1 + dy * along).round() as i32, BONE);
                }
            }
        }
        for (x, y) in joints.into_iter().filter(|(x, y)| x.is_finite() && y.is_finite()) {
            let (x, y) = (x.round() as i32, y.round() as i32);
            for (sx, sy) in (-1..=1).flat_map(|sy| (-1..=1).map(move |sx| (sx, sy))) {
                dot(x + sx, y + sy, JOINT);
            }
        }
    }
}

/// The clip `clip` (its place) of `rig` at `moment` parts of a step; None for none (the rest).
fn clip_at(rig: &Rig, clip: i32, moment: u32) -> Option<(&frost_assets::rig::Clip, f32)> {
    let clip = rig.clips.get(usize::try_from(clip).ok()?)?;
    Some((clip, moment as i32 as f32 / (STEPS * PARTS as f32)))
}

/// How tall the box `reach` placed by `placed` is drawn by `view`, as a part of the
/// picture's height (1: all of it), along its own up from its foot; 1 for one at or behind
/// the eye, which is never far.
fn drawn_height(view: &[f32; 16], placed: &[f32; 16], (min, max): ([f32; 3], [f32; 3])) -> f32 {
    let on_screen = |p: [f32; 3]| -> Option<f32> {
        let world: [f32; 3] = std::array::from_fn(|r| {
            placed[r] * p[0] + placed[4 + r] * p[1] + placed[8 + r] * p[2] + placed[12 + r]
        });
        let clip: [f32; 4] = std::array::from_fn(|r| {
            view[r] * world[0] + view[4 + r] * world[1] + view[8 + r] * world[2] + view[12 + r]
        });
        (clip[3] > 0.0).then(|| clip[1] / clip[3])
    };
    let middle = [(min[0] + max[0]) / 2.0, 0.0, (min[2] + max[2]) / 2.0];
    match (on_screen([middle[0], min[1], middle[2]]), on_screen([middle[0], max[1], middle[2]])) {
        (Some(foot), Some(top)) => (top - foot).abs() / 2.0,
        _ => 1.0,
    }
}

/// Whether any of the box `reach` placed by `placed` can be in what `view` (world to clip,
/// depth reversed: 1 near, 0 far) sees: not when all eight of its corners are beyond one
/// side of it, the near and the far included.
fn seen(view: &[f32; 16], placed: &[f32; 16], (min, max): ([f32; 3], [f32; 3])) -> bool {
    let mut outside = [true; 7];
    for corner in 0..8 {
        let p = [
            if corner & 1 == 0 { min[0] } else { max[0] },
            if corner & 2 == 0 { min[1] } else { max[1] },
            if corner & 4 == 0 { min[2] } else { max[2] },
        ];
        let world: [f32; 3] = std::array::from_fn(|r| {
            placed[r] * p[0] + placed[4 + r] * p[1] + placed[8 + r] * p[2] + placed[12 + r]
        });
        let clip: [f32; 4] = std::array::from_fn(|r| {
            view[r] * world[0] + view[4 + r] * world[1] + view[8 + r] * world[2] + view[12 + r]
        });
        let w = clip[3];
        let sides =
            [clip[0] < -w, clip[0] > w, clip[1] < -w, clip[1] > w, w <= 0.0, clip[2] < 0.0, clip[2] > w];
        for (out, side) in outside.iter_mut().zip(sides) {
            *out &= side;
        }
    }
    !outside.iter().any(|out| *out)
}

/// Whether an emitter or a burst of `world` has specks that fade before a surface or lie on
/// the ground, or `world` has a decal: each reads how far ahead each surface is.
#[cfg(feature = "3d")]
fn fades(world: &World) -> bool {
    let decals = world.component(frost_core::DECAL).is_some_and(|part| world.len(part) > 0);
    decals
        || [frost_core::EMITTER, frost_core::BURST, frost_core::RIBBON]
            .iter()
            .filter_map(|name| world.component(name))
            .any(|part| {
                let fade = world
                    .column_f32(part, "depth_fade")
                    .is_some_and(|fades| fades.iter().any(|fade| fade > 0.0));
                fade || world
                    .column_str(part, "face")
                    .is_some_and(|faces| faces.iter().any(|face| face == "ground"))
            })
}

#[cfg(test)]
mod tests {
    use super::seen;

    #[test]
    fn a_box_beyond_one_side_of_the_picture_is_not_seen_and_one_across_it_is() {
        // Clip space itself: x and y from -1 to 1, w 1.
        let view = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let at = |x: f32| {
            let mut m = view;
            m[12] = x;
            m
        };
        let unit = ([-0.5, -0.5, -0.5], [0.5, 0.5, 0.5]);
        assert!(seen(&view, &at(0.0), unit));
        assert!(seen(&view, &at(1.2), unit), "half in");
        assert!(!seen(&view, &at(3.0), unit), "all to the right");
        assert!(!seen(&view, &at(-3.0), unit), "all to the left");
        let deep = |z: f32| {
            let mut m = at(0.0);
            m[14] = z;
            m
        };
        assert!(!seen(&view, &deep(-2.0), unit), "beyond the far end");
        assert!(!seen(&view, &deep(3.0), unit), "nearer than the near end");
        assert!(seen(&view, &deep(0.5), unit));
    }
}
