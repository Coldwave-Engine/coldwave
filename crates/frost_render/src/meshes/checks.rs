//! What a 3D game's world asks of its meshes that cannot be drawn: a model not handed
//! over, tints its model cannot take, a material the graph has not, a view model with no
//! camera. Asked as the game loads; none in a 2D game.

use frost_core::World;

impl crate::Renderer {
    /// The first thing whose `Mesh` (or then whose `Emitter`) names a model that was not
    /// handed over (`set_mesh`), and that name. An empty name is no model and is never reported.
    pub fn missing_model<'a>(&self, world: &'a World) -> Option<(frost_core::Entity, &'a str)> {
        let solid = self.solid.as_ref()?;
        let named = |component, field| {
            let files = world.column_str(component, field).unwrap_or_default();
            world.entities(component).zip(files).find(|(_, file)| !self.knows(world, file))
        };
        let emitter = world.component(frost_core::EMITTER);
        named(solid.mesh, "file")
            .or_else(|| emitter.and_then(|emitter| named(emitter, "model")))
            .map(|(entity, file)| (entity, file.as_str()))
    }

    /// The first thing whose `Tints.list` cannot tint its model: the thing, the text, and
    /// why in words (not tints, or a material its model's parts are not painted with).
    pub fn wrong_tints<'a>(&self, world: &'a World) -> Option<(frost_core::Entity, &'a str, String)> {
        let solid = self.solid.as_ref()?;
        crate::tinted::first_wrong(world, (solid.mesh, solid.tints), &self.meshes)
    }

    /// Why the world's materials cannot be drawn: a thing that names a material the
    /// graph has not, or two things that give one material its numbers; in a 2D game, a
    /// thing drawn with a material the graph has not (`sprites.rs`).
    pub fn check_materials(&self, world: &World) -> Result<(), String> {
        let Some(solid) = &self.solid else { return crate::sprites::Sprites::check(world, &self.materials) };
        let name =
            |entity| world.name_of(entity).map_or_else(|| format!("thing {}", entity.index()), str::to_owned);
        let unknown = |of: &str| !of.is_empty() && !self.materials.iter().any(|known| known == of);
        let declared = || match self.materials.is_empty() {
            true => "[render.materials] declares none".to_owned(),
            false => format!("[render.materials] declares {}", self.materials.join(", ")),
        };
        for (entity, of) in solid.givers(world) {
            if unknown(of) {
                return Err(format!(
                    "`{}.Material` gives the numbers of material `{of}`, and {}",
                    name(entity),
                    declared()
                ));
            }
        }
        for (entity, of) in solid.drawn_with(world) {
            if unknown(of) {
                return Err(format!(
                    "`{}.Mesh` is drawn with material `{of}`, and {}",
                    name(entity),
                    declared()
                ));
            }
        }
        // A scatter's kind is drawn with a material as a thing is (`scatter.rs`).
        for file in self.scatter_names(world) {
            let kinds = solid.strewn.iter().find(|(known, _)| known == file);
            let wrong = kinds.and_then(|(_, strewn)| strewn.materials().find(|(_, of)| unknown(of)));
            if let Some((model, of)) = wrong {
                return Err(format!(
                    "`{file}` draws its kind `{model}` with material `{of}`, and {}",
                    declared()
                ));
            }
        }
        let givers: Vec<_> = solid.givers(world).collect();
        for (at, (entity, of)) in givers.iter().enumerate() {
            if let Some((first, _)) = givers[..at].iter().find(|(_, before)| before == of) {
                return Err(format!(
                    "`{}.Material` gives the numbers of material `{of}`, which `{}.Material` already gives: one thing gives a material its numbers",
                    name(*entity),
                    name(*first)
                ));
            }
        }
        Ok(())
    }

    /// Why the world's `ViewModel` cannot be drawn: two, or one with no `Camera` to hold
    /// it (`viewmodel.rs`). In a 3D game; a 2D game has no such part.
    pub fn check_view_models(&self, world: &World) -> Result<(), String> {
        let Some(solid) = &self.solid else { return Ok(()) };
        crate::viewmodel::check(world, solid.view_model, solid.camera)
    }
}
