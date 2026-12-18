//! Things drawn bent by joints: a thing posed by its `Pose` is drawn with its own model's
//! meshes, which the device bends by the frame's joints (`frost_gfx`'s `skin.wgsl`), so every
//! thing on one model is one instanced draw a part whatever its pose. The host says which
//! thing is bent by which of the frame's joints ([`Renderer::set_posed`]) and writes them
//! ([`Renderer::joints_mut`]); for a tool that asks what a pixel shows, it can keep a pose's
//! shapes on the CPU too ([`Renderer::set_shapes`]), which never go to the device.

use crate::meshes::Parts;
use crate::Renderer;

/// What the renderer holds of posed things.
#[derive(Debug, Default)]
pub(crate) struct Posing {
    /// The things drawn bent, by slot, in slot order: the first of their joints among the
    /// frame's plus one, and the name of their pose's shapes (which may be kept or not).
    pub(crate) posed: Vec<(u32, u32, String)>,
    /// The frame's joints: three texels a joint, the rows of its 3 by 4 matrix.
    pub(crate) joints: Vec<[f32; 4]>,
    /// Poses' shapes, by name, kept on the CPU for questions alone.
    pub(crate) shapes: Vec<(String, Parts)>,
}

impl Posing {
    /// What thing `slot` is bent by: its skin, and the name of its pose's shapes.
    pub(crate) fn of(&self, slot: u32) -> Option<(u32, &str)> {
        let at = self.posed.binary_search_by_key(&slot, |(slot, _, _)| *slot).ok()?;
        let (_, skin, shape) = &self.posed[at];
        Some((*skin, shape.as_str()))
    }

    /// The shapes kept as `name`, and their place among them.
    pub(crate) fn shapes(&self, name: &str) -> Option<(usize, &Parts)> {
        self.shapes
            .iter()
            .enumerate()
            .find(|(_, (known, _))| known == name)
            .map(|(at, (_, parts))| (at, parts))
    }
}

impl Renderer {
    /// Draws the things `posed` names, each by its slot, bent by the frame's joints from the
    /// first plus one beside it ([`frost_gfx::MeshDraw::skin`]), its pose's shapes called by
    /// the name after it ([`Self::set_shapes`]): a thing posed by its `Pose`. Every other
    /// thing is drawn as its file's model is.
    pub fn set_posed(&mut self, mut posed: Vec<(u32, u32, String)>) {
        posed.sort_unstable_by_key(|(slot, _, _)| *slot);
        self.posing.posed = posed;
    }

    /// The frame's joints, for the host to write: three texels a joint, the rows of the 3
    /// by 4 matrix that takes a corner of a mesh to where the joint has it.
    pub fn joints_mut(&mut self) -> &mut Vec<[f32; 4]> {
        &mut self.posing.joints
    }

    /// Keeps the shapes of a pose as `name` on the CPU, for [`Self::model`] and
    /// [`Self::solids`] to answer of a thing [`Self::set_posed`] says shows it; they are
    /// never drawn.
    pub fn set_shapes(&mut self, name: &str, parts: Parts) {
        match self.posing.shapes.iter_mut().find(|(known, _)| known == name) {
            Some((_, kept)) => *kept = parts,
            None => self.posing.shapes.push((name.to_owned(), parts)),
        }
    }

    /// Lets go of every pose's shapes.
    pub fn forget_shapes(&mut self) {
        self.posing.shapes.clear();
    }
}
