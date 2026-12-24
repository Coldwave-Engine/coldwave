//! The warm list: which variants of the lit pipelines a game can draw with, made as it
//! loads (DISCIPLINE: nothing compiles while playing). A graph's own pipelines are made
//! with it; the variants are made only for a game that can draw what needs them, so a
//! game without keeps the pipelines, and the compiled code, it had: a masked part
//! (`masks.rs`), a posed thing (`skin.rs`), a thing that fades (a level of detail or a far cut
//! through a screen door, an opacity), far places (`impostor.rs`), a see-through thing (`over.rs`), a physical sky
//! (`physical.rs`), an outline (`outlines.rs`), a painted ground, its grass and a thing's fur (`painted.rs`).
//!
//! Whoever loads the game says which it can draw ([`crate::Gfx::warm`]), and a mesh put on
//! the device adds what its paint needs. The list is kept: each frame makes, of the
//! variants it names, those of pipelines made since (a posed one's physical twin, an
//! outline's of a masked one), and a new graph is warmed with it at its first frame. A
//! frame that draws something the list did not name makes its variants then, once, under
//! a `pipeline.late` span, so a profile of that hitch names its cause.

use super::{Device, Runner};
use crate::MeshDraw;

/// The variants a game can draw with: made as it loads, so none is made while it plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Warm {
    /// A masked part, cut by its cutoff.
    pub masked: bool,
    /// A posed thing, bent by its joints.
    pub posed: bool,
    /// A thing that fades: through a screen door (a model's levels of detail, a far cut), by
    /// its opacity, or see-through and writing depth.
    pub doors: bool,
    /// A scatter's far places ([`crate::impostor`]).
    pub impostors: bool,
    /// A see-through thing, which writes no depth.
    pub over: bool,
    /// A physical sky.
    pub sky: bool,
    /// An outline.
    pub outline: bool,
    /// A painted ground (`frost_assets::ground::painted`).
    pub painted: bool,
    /// Grass on a painted ground (`shaders/grass.wgsl`).
    pub grass: bool,
    /// Fur on a thing (`shaders/fur.wgsl`).
    pub fur: bool,
    /// More point and spot lights than the strongest at once: no pipeline of its own, but the
    /// game's lit modules then add them (`Graph::many_lit`). Only in a program that draws 3D.
    #[cfg(feature = "3d")]
    pub many: bool,
    /// A speck that fades out before the surface behind it (`Emitter.depth_fade`): no
    /// pipeline of its own, but the graph then draws how far ahead each surface is, which
    /// the specks' pass reads (`Graph::outlined`). Only in a program that draws 3D.
    #[cfg(feature = "3d")]
    pub fades: bool,
    /// A lamp that lights the fog ([`crate::PointLight::fog`]): no pipeline of its own
    /// either, but the game's graph then has that light in every lit module and in its sky's
    /// (`Graph::fog_lit`). Only in a program that draws 3D.
    #[cfg(feature = "3d")]
    pub fog_lights: bool,
    /// A camera whose lens blurs ([`crate::view3::View3::lens`]): the game's graph then has
    /// its passes (`Graph::lensed`). Only in a program that draws 3D.
    #[cfg(feature = "3d")]
    pub lens: bool,
}

impl Warm {
    /// Both lists in one.
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        Self {
            masked: self.masked | other.masked,
            posed: self.posed | other.posed,
            doors: self.doors | other.doors,
            impostors: self.impostors | other.impostors,
            over: self.over | other.over,
            sky: self.sky | other.sky,
            outline: self.outline | other.outline,
            painted: self.painted | other.painted,
            grass: self.grass | other.grass,
            fur: self.fur | other.fur,
            #[cfg(feature = "3d")]
            many: self.many | other.many,
            #[cfg(feature = "3d")]
            fades: self.fades | other.fades,
            #[cfg(feature = "3d")]
            fog_lights: self.fog_lights | other.fog_lights,
            #[cfg(feature = "3d")]
            lens: self.lens | other.lens,
        }
    }

    /// Whether the game's graph draws how far ahead each surface is: for an outline, or a
    /// speck that fades out before one.
    pub fn ahead(self) -> bool {
        #[cfg(feature = "3d")]
        return self.outline || self.fades;
        #[cfg(not(feature = "3d"))]
        self.outline
    }

    /// Whether it names something `other` does not.
    fn beyond(self, other: Self) -> bool {
        self.or(other) != other
    }
}

/// A runner's warm list, and what was made so far, by the list or by a frame.
#[derive(Debug, Default)]
pub(super) struct Kept {
    list: Warm,
    made: Warm,
}

impl Runner {
    /// The warm list: what the game said it can draw, and what its meshes' paints need.
    pub(crate) fn warm_list(&self) -> Warm {
        self.warm.list
    }

    /// Adds `warm` to the list and makes now every variant it names that is not made.
    pub(crate) fn warm<D: Device + ?Sized>(&mut self, device: &mut D, warm: Warm) {
        self.warm.list = self.warm.list.or(warm);
        self.variants(device, self.warm.list);
    }

    /// Makes the variants a frame of `meshes` draws with, by its `draws`, what `any` of them is and
    /// whether it has a `physical` sky: those of the list, and those it draws that the list
    /// did not name, under a span that says they were made late.
    pub(super) fn ready_variants<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        meshes: &[D::Mesh],
        draws: &[MeshDraw],
        any: super::survey::Any,
        physical: bool,
    ) {
        let made = self.warm.made;
        let glass = !made.doors && meshes.iter().any(D::blends);
        // A see-through model drawn by its own look (a scatter's) writes depth and blends.
        let own = |draw: &MeshDraw| {
            draw.look[2].abs() <= 0.5 && meshes.get(draw.mesh as usize).is_some_and(D::blends)
        };
        let drawn = Warm {
            masked: !made.masked && meshes.iter().any(|mesh| D::paint(mesh).1),
            posed: any.skin,
            doors: any.door || (glass && draws.iter().any(own)),
            impostors: any.impostors,
            over: any.over || (!made.over && meshes.iter().any(D::blends)),
            sky: physical,
            outline: any.outline,
            painted: any.painted,
            grass: any.grass,
            fur: any.fur,
            #[cfg(feature = "3d")]
            many: false,
            #[cfg(feature = "3d")]
            fades: false,
            #[cfg(feature = "3d")]
            fog_lights: false,
            #[cfg(feature = "3d")]
            lens: false,
        };
        let _late = drawn.beyond(made).then(|| frost_profile::span("pipeline.late"));
        self.variants(device, drawn.or(self.warm.list));
    }

    /// Makes the variants `wanted` names that are not made yet, of every lit pipeline
    /// made so far: masked first, then posed, through a door and far places', which make more lit
    /// pipelines, then their physical-sky twins, then the twins of all of those that
    /// draw a see-through thing and an outline, then a painted ground's, its grass's and fur's.
    fn variants<D: Device + ?Sized>(&mut self, device: &mut D, wanted: Warm) {
        // Every variant is of a pipeline of meshes, which a program without 3D has none of.
        if crate::Three::new().is_none() {
            return;
        }
        self.warm.made = self.warm.made.or(wanted);
        if wanted.masked {
            self.warm_masks(device);
        }
        let (materials, effects) = (&self.graph.materials, &self.graph.effects);
        // What a distance pass may not draw as whole: what fades, a masked part, a see-through one.
        let cuts = wanted.doors || wanted.masked || wanted.over;
        self.skinned.ready(device, (wanted.posed, wanted.doors, cuts, wanted.impostors), materials, effects);
        if wanted.sky {
            self.physical.ready(device, &self.skinned, materials, effects);
        }
        let lit = (&self.skinned, &self.physical);
        self.over.ready(device, (wanted.over, wanted.fur), lit, materials, effects);
        self.outlines.ready(device, wanted.outline, lit, materials, effects);
        let mut painted = std::mem::take(&mut self.skinned.painted);
        let lit = (&self.skinned, &self.physical);
        painted.ready(device, wanted, lit, (materials, effects));
        self.skinned.painted = painted;
    }
}
