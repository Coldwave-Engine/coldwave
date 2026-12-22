//! A 2D game's materials on its things: in a game whose frame graph draws no meshes, a
//! thing with a `Material` has every quad it draws (a sprite's, a rectangle's, a letter's,
//! a tile's; never a shape's) drawn through that material's `fragment`, with its own eight
//! numbers (frost_gfx's `sprite.wgsl`). The same part and the same `[render.materials]` as a
//! 3D game's, where a `Material` gives a material its numbers for every mesh drawn with it.

use frost_core::{ComponentId, Entity, Rows, Schema, Value, World};

/// The numbers a `Material` has: sixteen in 3D, the first eight in 2D.
pub(crate) const NUMBERS: [&str; 16] =
    ["p0", "p1", "p2", "p3", "p4", "p5", "p6", "p7", "p8", "p9", "p10", "p11", "p12", "p13", "p14", "p15"];

/// The `Material` part: the material it names (`of`) and its first `numbers` numbers, 8 for
/// a 2D game, 16 for a 3D one. Declared by a 2D game only when its graph has materials
/// ([`frost_gfx::graph::Graph::sprites`]), so every other game's parts keep their ids.
pub fn material_schema(numbers: usize) -> Schema {
    NUMBERS.iter().take(numbers).enumerate().fold(
        Schema::new("Material").field("of", Value::Str(String::new())),
        |schema, (at, name)| {
            // The second eight came later: left out of the checksum at their default.
            let schema = schema.field(*name, Value::F32(0.0));
            if at >= 8 {
                schema.added(name)
            } else {
                schema
            }
        },
    )
}

/// Each `Material` row of the batch built last: the material it names (its place among the
/// graph's plus one, 0 for none) and its eight numbers, which the batch's quads name by row.
#[derive(Debug, Default)]
pub(crate) struct Sprites {
    material: Option<ComponentId>,
    of: Vec<u8>,
    pub(crate) numbers: Vec<[f32; 8]>,
}

impl Sprites {
    /// Reads every `Material` of `world` against the graph's `materials`; none in a 3D game
    /// (`flat` false), or one with no materials.
    pub(crate) fn read(&mut self, world: &World, materials: &[String], flat: bool) {
        self.of.clear();
        self.numbers.clear();
        self.material = world.component("Material").filter(|_| flat && !materials.is_empty());
        let Some(material) = self.material.filter(|material| world.len(*material) > 0) else { return };
        let column = |name| world.column_f32(material, name).unwrap_or_default();
        let columns: [Rows<'_, f32>; 8] = std::array::from_fn(|at| column(NUMBERS[at]));
        for (row, of) in world.column_str(material, "of").unwrap_or_default().iter().enumerate() {
            let number = materials.iter().position(|name| name == of).map_or(0, |at| at as u8 + 1);
            self.of.push(number);
            self.numbers.push(columns.map(|column| column.get(row).unwrap_or(0.0)));
        }
    }

    /// The material `entity`'s quads are drawn through and the row of its numbers, when it
    /// names one the graph has.
    pub(crate) fn of(&self, world: &World, entity: Entity) -> Option<(u8, u32)> {
        let row = world.row(entity, self.material?)?;
        let material = self.of.get(row).copied().filter(|material| *material != 0)?;
        Some((material, row as u32))
    }

    /// Why a 2D world's `Material` cannot be drawn: a thing that names a material the graph
    /// has not (E0437, as the game loads).
    pub(crate) fn check(world: &World, materials: &[String]) -> Result<(), String> {
        let Some(material) = world.component("Material") else { return Ok(()) };
        let ofs = world.column_str(material, "of").unwrap_or_default();
        let Some((entity, of)) = world
            .entities(material)
            .zip(ofs)
            .find(|(_, of)| !of.is_empty() && !materials.iter().any(|known| known == *of))
        else {
            return Ok(());
        };
        let name = world.name_of(entity).map_or_else(|| format!("thing {}", entity.index()), str::to_owned);
        let declared = match materials.is_empty() {
            true => "[render.materials] declares none".to_owned(),
            false => format!("[render.materials] declares {}", materials.join(", ")),
        };
        Err(format!("`{name}.Material` draws it with material `{of}`, and {declared}"))
    }
}
