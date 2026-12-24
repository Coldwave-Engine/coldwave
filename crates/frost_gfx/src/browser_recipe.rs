//! Which pipeline `browser.c` is asked to build for a kind: the numbers that name it, worked
//! out from the kind, its materials and effects and its mode, before `browser.rs` asks.

use std::ffi::c_int;

use crate::graph::{EffectSpec, Lit, MaterialSpec, PipelineKind};

/// A lit-mesh pipeline's numbers (`mesh_pipeline` in `browser.c`): whether it tests depth,
/// its material, what it adds to the plain lit pass, whether it writes light past one,
/// and how it is lit.
pub(super) struct Meshes {
    pub(super) depth: bool,
    pub(super) material: u32,
    pub(super) adds: i32,
    pub(super) hdr: bool,
    pub(super) lit: Lit,
}

/// The numbers of the mesh pipeline `kind` is in `mode`, or none for a kind of no meshes.
/// A program without 3D has no mesh pipelines: its arms are left out by the feature itself
/// ([`crate::Three`]), as a guard would change a 3D player's code.
#[cfg_attr(not(feature = "3d"), allow(unused_variables))]
pub(super) fn meshes(kind: &PipelineKind, mode: crate::raster::Mode) -> Option<Meshes> {
    let numbers: Option<(bool, u32, i32, bool, Lit)> = match kind {
        // 9: the depth reset before a view model (`run/views.rs`), of its own module (11: in
        // a distance pass for `taa`).
        #[cfg(feature = "3d")]
        PipelineKind::Meshes(..) | PipelineKind::Distance(..) if mode.reset => {
            Some((true, 0, 9 + 2 * i32::from(mode.motion), false, Lit::default()))
        }
        #[cfg(feature = "3d")]
        PipelineKind::Meshes(_, depth, material, lit) => {
            // 3: lit as 0 is, testing depth and writing none (a see-through thing's);
            // 4 and 5: the same, only its far side and only its near side; 7: an
            // outline's hull before its thing, 8 after it (`outlines.rs`); 13: as 0, of whole
            // things alone, so never blended (`Mode::blends`).
            let adds = match (mode.over, mode.outline) {
                (true, _) => 3 + mode.side as i32,
                (false, true) => 7 + i32::from(mode.after),
                (false, false) if mode.blends() => 0,
                (false, false) => 13,
            };
            Some((*depth, *material, adds, mode.hdr, *lit))
        }
        #[cfg(feature = "3d")]
        PipelineKind::Specks(_, depth) => Some((*depth, 0, 1, mode.hdr, Lit::default())),
        // How far ahead each surface is, never light (10: with its motion beside, for `taa`;
        // 12: filling the depth the lit pass then tests, `Mode::fills`).
        #[cfg(feature = "3d")]
        PipelineKind::Distance(_, depth, material) => {
            let adds = match (mode.motion, mode.fills) {
                (true, _) => 10,
                (false, true) => 12,
                (false, false) => 2,
            };
            Some((*depth, *material, adds, false, Lit::default()))
        }
        _ => None,
    };
    numbers.map(|(depth, material, adds, hdr, lit)| Meshes { depth, material, adds, hdr, lit })
}

/// A ground's tiles in a mesh pipeline: 1 in its layers, 2 in its colour, 4 in its painted
/// layers; 5 its grass and 6 a thing's fur, a mesh's corners; 0 for any other.
pub(super) fn ground(material: u32) -> c_int {
    match material {
        crate::stage::GROUND => 1,
        crate::stage::GROUND_PLAIN => 2,
        crate::stage::PAINTED => 4,
        crate::stage::GRASS => 5,
        crate::stage::FUR => 6,
        _ => 0,
    }
}

/// A shadow pipeline's: 1 for a ground's tiles, 3 for the square cleared to far (`kept.rs`).
pub(super) fn shadow_ground(material: u32) -> c_int {
    match material {
        crate::stage::GROUND => 1,
        crate::stage::FAR => 3,
        _ => 0,
    }
}

/// How a pipeline of one function is drawn (`frost_webgpu_effect_pipeline`): 0 over its
/// target, 4 the same with its own pictures as group 1, 1 laid over it (a ring), 2 on a
/// material's quads, 3 the same with its pictures as group 3.
pub(super) fn one_function(kind: &PipelineKind, materials: &[MaterialSpec], effects: &[EffectSpec]) -> c_int {
    let pictured = crate::stage::pictured(kind, materials, effects).is_some();
    match kind {
        PipelineKind::Sprite(..) => 2 + c_int::from(pictured),
        PipelineKind::Ring(_) => 1,
        _ => 4 * c_int::from(pictured),
    }
}
