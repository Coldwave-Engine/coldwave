//! The frame graph's materials and the game's own effects as the renderer knows them: the
//! materials' names, which `Mesh.material` and `Material.of` name, and the pictures of
//! their own each reads, which the frame's table gives the device by number.

use frost_gfx::View3;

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
