//! What a rigged model is bent by on the device (`frost_gfx`'s `skin.wgsl`): its joints, one
//! list for the whole model, and each corner's four of them (eight where a corner of its
//! mesh has more) with how much each moves it.
//!
//! A model's list ([`Plan`]) starts with one that moves nothing (a corner nothing moves:
//! one of a mesh no node places, or a skinned mesh's corner the file gives no joints),
//! then for each mesh its node moves, that node's matrix, and for each skinned mesh its
//! skin's joints, each taken back first from where the cook placed the mesh (`undo`,
//! [`Rig::placed`]), as the CPU's posing does. Meshes that share a skin and a frame share
//! their joints, so a bought character's thirteen meshes on one skin are its skin's joints
//! once. A pose is the list worked out once (a matrix product a joint), three texels a
//! joint of the frame's joints.
//!
//! A model with shapes has their weights in the places of two joints before the list
//! (`frost_gfx`'s `shapes.rs`), written with the pose: the list is the same with none, so a
//! level of detail with no shapes is bent by the joints of a model with some.

use frost_assets::mesh::Primitive;
use frost_assets::rig::{inverse, multiply, Posed, Rig};
use frost_render::MeshData;

/// Four joints a corner and their weights, a corner after another.
pub(super) type Four<'a> = (&'a [f32], &'a [f32]);

/// The joints of a primitive's corners as the cook kept them: four each, and four more where a
/// corner has them (`frost_assets`'s `held.rs`).
pub(super) fn fours(primitive: &Primitive) -> [Option<Four<'_>>; 2] {
    let of = |name: &str| {
        let extra = primitive.extras.iter().find(|extra| extra.name == name && extra.width == 4);
        extra.map(|extra| extra.values.as_slice())
    };
    [["JOINTS_0", "WEIGHTS_0"], ["JOINTS_1", "WEIGHTS_1"]]
        .map(|[joints, weights]| of(joints).zip(of(weights)))
}

/// How the corners of one mesh of a model are moved: not at all, by one joint of the list
/// (a mesh its node moves), or by their own of a skin's, from its first in the list.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Moves {
    Still,
    Rigid(u32),
    Skinned { first: u32, count: u32 },
}

/// One run of a model's joints: a node's matrix, or a skin's joints, each after `undo`.
#[derive(Clone, Debug)]
struct Run {
    skin: Option<usize>,
    node: usize,
    undo: [f32; 16],
    first: u32,
}

/// A rigged model's list of joints, and how each of its meshes is moved by it.
#[derive(Clone, Debug)]
pub(crate) struct Plan {
    runs: Vec<Run>,
    meshes: Vec<Moves>,
    /// How many joints the list has, the one that moves nothing first.
    pub(crate) joints: u32,
    /// How many joints' places before the list its shapes' weights take.
    pub(crate) before: u32,
}

impl Plan {
    /// The list of `rig`, its nodes at rest placed as `rest` has them.
    pub(crate) fn of(rig: &Rig, rest: &[[f32; 16]]) -> Self {
        let mut runs: Vec<Run> = Vec::new();
        let before = if rig.shapes.is_empty() { 0 } else { frost_gfx::SHAPE_JOINTS };
        let mut joints = 1;
        let mut meshes = Vec::with_capacity(rig.drawn.len());
        for (at, drawn) in rig.drawn.iter().enumerate() {
            let undo = rig.placed(at, rest).and_then(|placed| inverse(&placed));
            let (Some(node), Some(undo)) = (drawn.node, undo) else {
                meshes.push(Moves::Still);
                continue;
            };
            let count = match drawn.skin {
                Some(skin) => rig.skins.get(skin).map_or(0, |skin| skin.joints.len() as u32),
                None => 1,
            };
            let same = |run: &&Run| {
                run.skin == drawn.skin && (drawn.skin.is_some() || run.node == node) && run.undo == undo
            };
            let first = match runs.iter().find(same) {
                Some(run) => run.first,
                None => {
                    runs.push(Run { skin: drawn.skin, node, undo, first: joints });
                    joints += count;
                    joints - count
                }
            };
            meshes.push(match drawn.skin {
                Some(_) => Moves::Skinned { first, count },
                None => Moves::Rigid(first),
            });
        }
        Self { runs, meshes, joints, before }
    }

    /// Adds the joints and weights of `primitive`'s corners, of the model's mesh `mesh`, to
    /// `data`'s: a joint with no weight, or one its skin has not, is left out.
    pub(crate) fn corners(&self, mesh: u32, primitive: &Primitive, data: &mut MeshData) {
        let corners = primitive.vertices.len() / frost_assets::mesh::VERTEX;
        let moves = self.meshes.get(mesh as usize).copied().unwrap_or(Moves::Still);
        let [four, more] = fours(primitive);
        let held = |first: u32, count: u32, (joints, weights): Four<'_>, at: usize| {
            let (mut which, mut much) = ([0; 4], [0.0; 4]);
            for k in 0..4 {
                let (joint, weight) = (joints[at * 4 + k] as u32, weights[at * 4 + k]);
                if weight != 0.0 && joint < count {
                    (which[k], much[k]) = (first + joint, weight);
                }
            }
            (which, much)
        };
        let before = data.joints.len();
        for at in 0..corners {
            let (which, much) = match (moves, four) {
                (Moves::Rigid(joint), _) => ([joint, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]),
                (Moves::Skinned { first, count }, Some(four)) => held(first, count, four, at),
                _ => ([0; 4], [1.0, 0.0, 0.0, 0.0]),
            };
            data.joints.push(which);
            data.weights.push(much);
        }
        if let (Moves::Skinned { first, count }, Some(more)) = (moves, more) {
            data.more.resize(before, Default::default());
            data.more.extend((0..corners).map(|at| held(first, count, more, at)));
        }
    }

    /// Writes the list posed as `posed` places the nodes into `out` from texel `3 * first`:
    /// three texels a joint, the rows of its matrix; and before it how it weighs the shapes.
    pub(crate) fn pose(&self, rig: &Rig, posed: &Posed, out: &mut [[f32; 4]], first: usize) {
        if self.before > 0 {
            let weights = frost_gfx::shape_texels(&posed.shapes);
            out[(first - self.before as usize) * 3..][..weights.len()].copy_from_slice(&weights);
        }
        let posed = &posed.nodes;
        let mut put = |joint: u32, m: &[f32; 16]| {
            let at = (first + joint as usize) * 3;
            for (row, texel) in out[at..at + 3].iter_mut().enumerate() {
                *texel = [m[row], m[4 + row], m[8 + row], m[12 + row]];
            }
        };
        put(0, &IDENTITY);
        for run in &self.runs {
            match run.skin {
                Some(skin) => {
                    for (at, joint) in rig.joints(skin, posed).iter().enumerate() {
                        put(run.first + at as u32, &multiply(joint, &run.undo));
                    }
                }
                None => put(run.first, &multiply(posed.get(run.node).unwrap_or(&IDENTITY), &run.undo)),
            }
        }
    }
}

const IDENTITY: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meshes_on_one_skin_share_its_joints_and_a_mesh_its_node_moves_has_one() {
        let model = frost_assets::rig::read(
            &std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/arm/art/arm.gltf")).unwrap(),
            &|_| Err("no files beside".to_owned()),
        )
        .unwrap();
        let rest = model.pose(None, 0.0);
        let plan = Plan::of(&model, &rest);
        let skinned = model.drawn.iter().filter(|drawn| drawn.skin.is_some()).count();
        let rigid = model.drawn.iter().filter(|drawn| drawn.skin.is_none() && drawn.node.is_some()).count();
        assert!(skinned > 0 && rigid > 0, "the arm has both: {:?}", model.drawn);
        let skin = model.skins[0].joints.len() as u32;
        assert!(plan.joints <= 1 + skin + rigid as u32, "{} joints", plan.joints);
        // At rest every joint of the list is where the mesh already is: none moves.
        let mut out = vec![[0.0; 4]; plan.joints as usize * 3];
        plan.pose(&model, &Posed { nodes: rest, shapes: Vec::new() }, &mut out, 0);
        for joint in out.chunks(3) {
            for (row, texel) in joint.iter().enumerate() {
                for (column, value) in texel.iter().enumerate() {
                    let identity = if row == column { 1.0 } else { 0.0 };
                    assert!((value - identity).abs() < 1e-5, "{joint:?}");
                }
            }
        }
    }
}
