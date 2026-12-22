//! A frame graph pass's numbers as the world gives them each frame: `Pass = { of,
//! threshold, strength, p0..p7 }` on one thing draws pass `of` with those numbers instead
//! of its own, so a script can turn a bloom up or bend a wide view by a Panini projection as
//! the game goes; a game's own effect reads the eight more by `numbers()`. One thing per pass.

use frost_core::{ComponentId, Entity, Rows, Schema, Value, World, WorldError};

const DECLARED: &str = "passes::declare declared this field with this type";

/// The `Pass` part: declared in every game.
pub(crate) fn declare(world: &mut World) -> Result<ComponentId, WorldError> {
    let pass = Schema::new("Pass")
        .field("of", Value::Str(String::new()))
        .field("threshold", Value::F32(0.6))
        .field("strength", Value::F32(1.0));
    // The eight more came later: left out of the checksum at their default.
    let more = crate::sprites::NUMBERS[..8]
        .iter()
        .fold(pass, |pass, name| pass.field(*name, Value::F32(0.0)).added(name));
    world.declare(more)
}

impl crate::Renderer {
    /// The frame graph's passes, by name, which `Pass.of` names.
    pub fn set_passes(&mut self, names: Vec<String>) {
        self.pass_names = names;
    }

    /// This frame's numbers for the passes things give them: each pass's name, threshold
    /// and strength, then `p0..p7`; the lowest slot's when two give one (the load refuses that).
    pub(crate) fn tuned<'w>(&self, world: &'w World) -> Vec<(&'w str, [f32; 10])> {
        let ofs = world.column_str(self.pass, "of").expect(DECLARED);
        let fields =
            ["threshold", "strength"].into_iter().chain(crate::sprites::NUMBERS[..8].iter().copied());
        let columns: Vec<Rows<'_, f32>> =
            fields.map(|field| world.column_f32(self.pass, field).expect(DECLARED)).collect();
        let mut tuned: Vec<(&str, [f32; 10])> = Vec::new();
        for (row, of) in ofs.iter().enumerate() {
            if !of.is_empty() && !tuned.iter().any(|(known, _)| known == of) {
                tuned.push((of.as_str(), std::array::from_fn(|at| columns[at].at(row))));
            }
        }
        // How far down a backdrop's blur reaches, from the strongest its glass asks.
        if self.glass_blur > 0.0 {
            tuned.extend(crate::boxes::glass_strengths(self.glass_blur));
        }
        tuned
    }

    /// Why the world's `Pass` parts cannot be drawn: one names a pass the graph has not,
    /// or two give one pass its numbers.
    pub fn check_passes(&self, world: &World) -> Result<(), String> {
        let name = |entity: Entity| {
            world.name_of(entity).map_or_else(|| format!("thing {}", entity.index()), str::to_owned)
        };
        let ofs = world.column_str(self.pass, "of").expect(DECLARED);
        let givers: Vec<(Entity, &str)> =
            world.entities(self.pass).zip(ofs.iter().map(String::as_str)).collect();
        for (at, (entity, of)) in givers.iter().enumerate() {
            if !of.is_empty() && !self.pass_names.iter().any(|known| known == of) {
                return Err(format!(
                    "`{}.Pass` gives the numbers of pass `{of}`, and the frame graph's passes are {}",
                    name(*entity),
                    self.pass_names.join(", ")
                ));
            }
            if let Some((first, _)) = givers[..at].iter().find(|(_, before)| before == of) {
                return Err(format!(
                    "`{}.Pass` gives the numbers of pass `{of}`, which `{}.Pass` already gives: one thing gives a pass its numbers",
                    name(*entity),
                    name(*first)
                ));
            }
        }
        Ok(())
    }
}
