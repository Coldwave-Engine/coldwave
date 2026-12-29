//! The frame graph's materials and the game's own effects as the renderer knows them: the
//! materials' names, which `Mesh.material` and `Material.of` name, and the pictures of
//! their own each reads, which the frame's table gives the device by number.

use frost_gfx::View3;

/// Which materials are drawn on the parts of models whose own have a name (`[render.materials]
/// on`), and so each mesh's on the device: one more than its place, 0 for none. No mesh's while
/// no material says a name.
#[derive(Debug, Default)]
pub(crate) struct Worn {
    on: Vec<(String, u32)>,
    meshes: Vec<u32>,
}

impl Worn {
    /// The number of the material a part that looks so is drawn with.
    fn of(&self, look: &crate::Look) -> Option<u32> {
        let (_, name) = look.material.as_ref()?;
        self.on.iter().find(|(part, _)| part == name).map(|(_, number)| *number)
    }

    /// Each mesh's own.
    pub(super) fn meshes(&self) -> &[u32] {
        &self.meshes
    }

    /// Lets go of what each mesh is drawn with: the models changed.
    pub(super) fn forget(&mut self) {
        self.meshes.clear();
    }
}

/// The game's materials as a frame's draws read them: their names, how far each may move a
/// point, and each mesh's own.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Materials<'a> {
    pub(crate) names: &'a [String],
    pub(crate) moves: &'a [f32],
    pub(crate) worn: &'a [u32],
}

impl Materials<'_> {
    /// The number of the material `name`: one more than its place, 0 for none.
    pub(crate) fn number(&self, name: &str) -> u32 {
        self.names.iter().position(|known| known == name).map_or(0, |at| at as u32 + 1)
    }

    /// What `mesh` is drawn with where what draws it names `named` (0: nothing).
    pub(crate) fn of(&self, named: u32, mesh: u32) -> u32 {
        match named {
            0 => self.worn.get(mesh as usize).copied().unwrap_or(0),
            named => named,
        }
    }

    /// What a picture of the whole model is drawn with: what every one of its parts is, else
    /// nothing.
    pub(crate) fn whole(&self, named: u32, (first, count): (u32, u32)) -> u32 {
        let of = self.of(named, first);
        if (first..first + count).all(|mesh| self.of(named, mesh) == of) {
            of
        } else {
            0
        }
    }

    /// How far a point of the model is moved at most, of what says so.
    pub(crate) fn moved(&self, named: u32, (first, count): (u32, u32)) -> f32 {
        let moved = |mesh| (self.of(named, mesh) as usize).checked_sub(1).and_then(|at| self.moves.get(at));
        (first..first + count).filter_map(moved).filter(|moved| moved.is_finite()).fold(0.0, |a, b| a.max(*b))
    }
}

impl crate::Renderer {
    /// The frame graph's materials, in its order: their names, which `Mesh.material` and
    /// `Material.of` name, and the pictures of their own they read; and those its own
    /// `effects` read.
    pub fn set_materials(
        &mut self,
        materials: &[frost_gfx::graph::MaterialSpec],
        effects: &[frost_gfx::graph::EffectSpec],
    ) {
        use frost_gfx::graph::MATERIALS;
        self.materials = materials.iter().map(|material| material.name.clone()).collect();
        // One with no `vertex` moves nothing; one with it as far as it says, or anywhere.
        let moves = |material: &frost_gfx::graph::MaterialSpec| match (&material.vertex, material.reach) {
            (None, _) => 0.0,
            (Some(_), reach) if reach > 0.0 => reach,
            (Some(_), _) => f32::INFINITY,
        };
        self.moves = materials.iter().map(moves).collect();
        let on = |(at, material): (usize, &frost_gfx::graph::MaterialSpec)| {
            material.on.iter().map(move |part| (part.clone(), at as u32 + 1)).collect::<Vec<_>>()
        };
        let on: Vec<(String, u32)> = materials.iter().enumerate().flat_map(on).collect();
        if self.worn.on != on {
            self.worn = Worn { on, meshes: Vec::new() };
            if let Some(solid) = &self.solid {
                *solid.kept.borrow_mut() = super::kept::Kept::default();
            }
        }
        // A far place stands where its model does: no `vertex` moves it.
        let near = |material: &frost_gfx::graph::MaterialSpec| {
            material.vertex.is_some() || frost_gfx::impostor::lost(material).is_some()
        };
        self.lods.cache.forget();
        self.lods.cache.near = materials.iter().map(near).collect();
        self.strew_far();
        let mut rows: Vec<Vec<String>> = materials.iter().map(|material| material.pictures.clone()).collect();
        rows.resize(MATERIALS, Vec::new());
        rows.extend(effects.iter().map(|effect| effect.pictures.clone()));
        self.own_names = rows;
    }

    /// Works out what each mesh is drawn with, when the models or the materials changed.
    pub(super) fn wear(&mut self) {
        let parts = || self.meshes.iter().flat_map(|(_, parts)| parts.iter());
        if self.worn.on.is_empty() || self.worn.meshes.len() == parts().count() {
            return;
        }
        self.worn.meshes = parts().map(|(_, look)| self.worn.of(look).unwrap_or(0)).collect();
    }

    /// The material the whole of `model` is drawn with, by name, where what draws it names
    /// `named` (empty: none); None: its parts have several of their own.
    pub(crate) fn whole<'a>(&'a self, model: &str, named: &'a str) -> Option<&'a str> {
        let parts = self.model(model).filter(|_| named.is_empty());
        let mut own = parts.into_iter().flat_map(|parts| parts.iter().map(|(_, look)| self.worn.of(look)));
        let Some(first) = own.next() else { return Some(named) };
        own.all(|other| other == first)
            .then(|| first.map_or("", |number| &self.materials[number as usize - 1]))
    }

    /// The names `[render.materials] on` gives that no part of a model handed over has, each with
    /// its material's.
    pub fn worn_by_none(&self) -> Vec<(&str, &str)> {
        let there = |part: &str| {
            let looks = self.meshes.iter().flat_map(|(_, parts)| parts.iter().map(|(_, look)| look));
            looks.filter_map(|look| look.material.as_ref()).any(|(_, name)| name == part)
        };
        let lacking = self.worn.on.iter().filter(|(part, _)| !there(part));
        lacking.map(|(part, at)| (part.as_str(), self.materials[*at as usize - 1].as_str())).collect()
    }

    /// Each material's and effect's own pictures as the frame's pictures' numbers (one more
    /// than their place; 0 for none, or one not loaded).
    pub(super) fn own_pictures(&self) -> [[u32; frost_gfx::graph::PICTURES]; frost_gfx::graph::OWNERS] {
        let mut out = [[0; frost_gfx::graph::PICTURES]; frost_gfx::graph::OWNERS];
        for (at, names) in self.own_names.iter().enumerate().take(out.len()) {
            for (slot, name) in names.iter().enumerate().take(frost_gfx::graph::PICTURES) {
                out[at][slot] = self.named.get(name).map_or(0, |picture| picture + 1);
            }
        }
        out
    }

    /// The view of a game that draws no meshes: what its materials read on its sprites,
    /// the step's clock and their own pictures (`sprites.rs`).
    pub(super) fn flat_view(&self) -> View3 {
        View3 { clock: self.clock, pictures: self.own_pictures(), ..View3::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Meshes 0 to 3 of three materials: a model of the first two, whose second part has its
    /// own, and a model of the last two, both of the third.
    #[test]
    fn a_part_s_own_material_is_drawn_where_none_is_named_and_a_whole_model_s_where_all_have_it() {
        let names = ["stone", "leaf", "bark"].map(str::to_owned);
        let materials = Materials { names: &names, moves: &[0.5, 0.25, f32::INFINITY], worn: &[0, 2, 3, 3] };
        assert_eq!([0, 1, 2, 3, 9].map(|mesh| materials.of(0, mesh)), [0, 2, 3, 3, 0]);
        assert_eq!([0, 1, 2].map(|mesh| materials.of(1, mesh)), [1, 1, 1], "what draws it comes first");
        assert_eq!(materials.whole(0, (0, 2)), 0, "a picture of two materials has neither");
        assert_eq!((materials.whole(0, (2, 2)), materials.whole(1, (0, 2))), (3, 1));
        // As far as the part moved most, of what says so.
        assert_eq!((materials.moved(0, (0, 2)), materials.moved(1, (0, 2))), (0.25, 0.5));
        assert_eq!((materials.moved(0, (2, 2)), materials.moved(0, (0, 1))), (0.0, 0.0));
        assert_eq!((materials.number("bark"), materials.number("")), (3, 0));
    }
}
