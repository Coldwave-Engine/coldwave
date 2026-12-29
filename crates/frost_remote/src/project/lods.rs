//! The `[lods]` table of a project file: below what part of the picture's height a model's
//! level 1, then level 2, is drawn, and how far from the eye anything is drawn at all:
//! `[lods] sizes = [0.25, 0.08]`, `far = 120`, and how far past a size a thing's own is before
//! it changes level, `band = 0.10` (`frost_render`'s `lods.rs`); and
//! whether a shadow map draws a scatter's models by their size in it and a ground's squares
//! by its texels, `shadows = true`; and
//! below what part of the picture's height a model of many triangles is drawn from its far
//! pictures, `impostor = 0.05` (`frost_render`'s `far.rs`); and how many pixels a coarser
//! square of a ground may move its surface, `ground = 1` (`frost_render`'s `grounds.rs`).

use super::{find, Item, ProjectError, Reader};

/// The `[lods]` table.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Lods {
    /// Below what parts of the picture's height a model's levels 1 and 2 are drawn.
    pub(crate) sizes: [f32; 2],
    /// How many metres from the eye things are drawn; 0: no end.
    pub(crate) far: f32,
    /// How far past a size, as a part of it, a thing's own is before it changes level.
    pub(crate) band: f32,
    /// Whether the sun's maps draw a scatter's models and a ground's squares as finely as
    /// each map asks for.
    pub(crate) shadows: bool,
    /// Below what part of the picture's height a model is drawn from its far pictures.
    pub(crate) impostor: f32,
    /// How many pixels a coarser square of a ground may move its surface.
    pub(crate) ground: f32,
}

impl Default for Lods {
    fn default() -> Self {
        Self { sizes: [0.25, 0.08], far: 0.0, band: 0.10, shadows: false, impostor: 0.05, ground: 0.5 }
    }
}

impl Reader<'_> {
    pub(super) fn lods(&self, item: Item<'_, '_>) -> Result<Lods, ProjectError> {
        let table = self.table("lods", item)?;
        self.only(table, "lods.", &super::keys::names(super::keys::LODS))?;
        let bad = |key: &str, problem: &str, item: Item<'_, '_>| ProjectError::BadValue {
            path: format!("lods.{key}"),
            problem: problem.to_owned(),
            line: self.line(item.span().start),
        };
        let Lods { mut sizes, mut far, mut band, mut shadows, mut impostor, mut ground } = Lods::default();
        if let Some(item) = find(table, "sizes") {
            let list = item
                .get_ref()
                .as_array()
                .ok_or_else(|| self.wrong("lods.sizes", "a list of two numbers", item))?;
            let said: Vec<f32> = list
                .iter()
                .enumerate()
                .map(|(at, size)| self.number(&format!("lods.sizes[{at}]"), size))
                .collect::<Result<_, _>>()?;
            match said.as_slice() {
                [one, two] if *one > *two && *two > 0.0 && *one <= 1.0 => sizes = [*one, *two],
                _ => return Err(bad("sizes", "is two parts of the picture's height, the first larger, both above 0 and at most 1: below the first a model's level 1 is drawn, below the second its level 2, as `sizes = [0.25, 0.08]`.", item)),
            }
        }
        if let Some(item) = find(table, "far") {
            far = self.number("lods.far", item)?;
            if !(far >= 0.0 && far.is_finite()) {
                return Err(bad(
                    "far",
                    "is how many metres from the eye a thing is drawn, 0 for no end.",
                    item,
                ));
            }
        }
        if let Some(item) = find(table, "band") {
            band = self.number("lods.band", item)?;
            // The two bands may not meet: below the larger size's, above the smaller's.
            let apart = sizes[1] * (1.0 + band) < sizes[0] * (1.0 - band);
            if !((0.0..0.45).contains(&band) && apart) {
                return Err(bad("band", "is how far past each of `sizes`, as a part of it, a thing's own size is before it changes level: from 0 (a level changes at once) to under 0.45, and narrow enough that the two sizes' bands do not meet, as `band = 0.10`.", item));
            }
        }
        if let Some(item) = find(table, "shadows") {
            shadows =
                item.get_ref().as_bool().ok_or_else(|| self.wrong("lods.shadows", "true or false", item))?;
        }
        if let Some(item) = find(table, "impostor") {
            impostor = self.number("lods.impostor", item)?;
            if !(0.0..=1.0).contains(&impostor) {
                return Err(bad("impostor", "is the part of the picture's height below which a model of many triangles is drawn from pictures of it, from 0 (none is) to 1, as `impostor = 0.05`.", item));
            }
        }
        if let Some(item) = find(table, "ground") {
            ground = self.number("lods.ground", item)?;
            if !(ground > 0.0 && ground <= 16.0) {
                return Err(bad("ground", "is how many pixels of the picture a coarser square of a ground may move its surface, above 0 and at most 16, as `ground = 1`.", item));
            }
        }
        Ok(Lods { sizes, far, band, shadows, impostor, ground })
    }
}
