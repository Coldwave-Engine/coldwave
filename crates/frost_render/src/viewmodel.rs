//! A view model: what a first-person game holds (its arms, its weapon), drawn over the
//! world with a field of view of its own, so it keeps its shape when the world's changes and
//! never reaches into a wall or is cut by the near plane.
//!
//! `ViewModel = { fov = 55 }` on a thing marks it and every thing under it. Each of their
//! draws is kept out of the world's: from every shadow map (its mask is the camera's alone,
//! as `Mesh.cast = false` makes it) and from the camera's own selection (its ball is put
//! behind the eye, which every frustum leaves out, on the GPU and on the CPU alike), so
//! it is in no depth prepass and no ambient occlusion. They are handed to the device apart
//! ([`frost_gfx::Batch::held`]) with a clip of their own ([`frost_gfx::View3::held`]): the
//! camera's place through a lens of `fov`, its depth reversed over the whole range as the
//! world's is. Last in the pass that draws the world, the device takes every pixel's depth
//! back to the farthest (`frost_gfx`'s `shaders/reset.wgsl`, one triangle that writes no
//! colour) and then draws the rig: so no surface of the world is ever before it, however
//! near the eye, and its parts are tested against one another alone with the precision the
//! world's surfaces have, with no second depth target and no second pass of the frame.
//! (Squeezed into the 1/256 of reversed depth nearest the eye, as it was first drawn, it
//! had 14 depths a millimetre at 0.3 m where it now has some 30,000, and the last bit of a
//! corner's place decided which part a pixel along a seam showed.) No pass reads the
//! frame's depth after the rig. It is lit where it is, by the world's lights, sky and
//! shadows, with no haze or fog and no ambient occlusion.
//!
//! A game with no `ViewModel` masks nothing and hands nothing apart: its frame is as before.
//! In a game of many players each has one of their own (`For`), and a picture holds its
//! player's.

use frost_core::{Entity, Mat4, PlayerId, Schema, Value, World};

/// The `ViewModel` part: declared in a 3D game.
pub(crate) fn schema() -> Schema {
    Schema::new("ViewModel").field("fov", Value::F32(55.0))
}

/// A view model's own near plane, in metres: nearer the eye than this it is cut.
pub(crate) const NEAR: f64 = 0.02;

/// A view model's lens: `fov` degrees from the bottom of the picture to its top at
/// `aspect`, its depth reversed, 1 at [`NEAR`] falling towards 0 far away.
pub(crate) fn lens(fov: f64, aspect: f64) -> [f64; 16] {
    Mat4::lens(fov, aspect, NEAR, 0.0)
}

/// What the renderer keeps of the frame's view model.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    /// By thing's slot, whether it is a view model's or under one.
    pub(crate) slots: Vec<bool>,
    /// Its draws this frame, in the world's order (whole ones, then see-through ones).
    pub(crate) draws: Vec<frost_gfx::MeshDraw>,
    /// Where each of them is among the frame's draws, this frame and the last.
    pub(crate) at: Vec<usize>,
    last: Vec<usize>,
}

impl Kept {
    /// Marks the slots of the things a `ViewModel` (component `marked`) is on, and those
    /// under them, among the things with a `Mesh`. Nothing is marked with none.
    pub(crate) fn mark(
        &mut self,
        world: &World,
        (marked, mesh): (frost_core::ComponentId, frost_core::ComponentId),
    ) {
        self.slots.clear();
        if world.len(marked) == 0 {
            return;
        }
        for entity in world.entities(mesh) {
            let (chain, _) = world.parents(entity);
            if std::iter::once(entity).chain(chain).any(|one: Entity| world.row(one, marked).is_some()) {
                let slot = entity.index() as usize;
                if self.slots.len() <= slot {
                    self.slots.resize(slot + 1, false);
                }
                self.slots[slot] = true;
            }
        }
    }

    /// Whether the thing in `slot` is held.
    pub(crate) fn holds(&self, slot: u32) -> bool {
        self.slots.get(slot as usize) == Some(&true)
    }

    /// Takes the frame's held draws from `draws` (each with its slot in `placed`, the last
    /// `specks` none of them), and says whether they are other draws than the last frame's.
    pub(crate) fn take(
        &mut self,
        draws: &[frost_gfx::MeshDraw],
        placed: &[(u32, u32)],
        specks: usize,
    ) -> bool {
        std::mem::swap(&mut self.at, &mut self.last);
        self.at.clear();
        self.draws.clear();
        if !self.slots.is_empty() {
            let end = draws.len().saturating_sub(specks);
            for (at, (draw, (_, slot))) in draws[..end].iter().zip(placed).enumerate() {
                if self.holds(*slot) {
                    self.at.push(at);
                    self.draws.push(*draw);
                }
            }
        }
        self.at != self.last
    }
}

/// A ball no frustum holds: a point a kilometre behind the eye at `eye`, which looks along
/// `ahead`. What a held draw's bounds are, so no view of the world selects it.
pub(crate) fn behind(eye: [f32; 3], ahead: [f32; 3]) -> [f32; 4] {
    [eye[0] - ahead[0] * 1000.0, eye[1] - ahead[1] * 1000.0, eye[2] - ahead[2] * 1000.0, 0.0]
}

/// Why the world's view models cannot be drawn: more than one shown to one player, or one
/// with no camera to be held before. `marked` is `ViewModel`, `camera` the 3D `Camera`.
pub(crate) fn check(
    world: &World,
    marked: frost_core::ComponentId,
    camera: frost_core::ComponentId,
) -> Result<(), String> {
    let name = |entity: Entity| {
        world.name_of(entity).map_or_else(|| format!("thing {}", entity.index()), str::to_owned)
    };
    let Some(first) = world.entities(marked).next() else { return Ok(()) };
    // Whoever is shown one is shown no other: its player, or for one that is for everyone a
    // player no `For` names.
    let eyes = world.eyes(PlayerId(u8::MAX));
    for held in world.entities(marked) {
        let eyes = eyes.owner(held).map_or(eyes, |player| world.eyes(player));
        if let Some(other) = world.entities(marked).find(|other| *other != held && eyes.see(*other)) {
            return Err(format!(
                "`{}.ViewModel` and `{}.ViewModel`: a camera holds one view model; put both under one thing and mark that, or in a game of many players give each the `For` of its player",
                name(held),
                name(other)
            ));
        }
    }
    if world.len(camera) == 0 {
        return Err(format!(
            "`{}.ViewModel` is drawn before the camera, and no thing has a `Camera`",
            name(first)
        ));
    }
    Ok(())
}
