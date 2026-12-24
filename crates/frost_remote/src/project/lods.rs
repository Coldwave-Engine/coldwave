//! The `[lods]` table of a project file: below what part of the picture's height a model's
//! level 1, then level 2, is drawn, and how far from the eye anything is drawn at all:
//! `[lods] sizes = [0.25, 0.08]`, `far = 120`, and how far either way of a size two levels
//! are both drawn through a screen door, `band = 0.10` (`frost_render`'s `lods.rs`); and
//! whether a shadow map draws a scatter's models by their size in it, `shadows = true`; and
//! below what part of the picture's height a model of many triangles is drawn from its far
//! pictures, `impostor = 0.05` (`frost_render`'s `far.rs`).

use super::{find, Item, ProjectError, Reader};

impl Reader<'_> {
    pub(super) fn lods(&self, item: Item<'_, '_>) -> Result<([f32; 2], f32, f32, bool, f32), ProjectError> {
        let table = self.table("lods", item)?;
        self.only(table, "lods.", &super::keys::names(super::keys::LODS))?;
        let bad = |key: &str, problem: &str, item: Item<'_, '_>| ProjectError::BadValue {
            path: format!("lods.{key}"),
            problem: problem.to_owned(),
            line: self.line(item.span().start),
        };
        let mut sizes = [0.25, 0.08];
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
        let mut far = 0.0;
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
        let mut band = 0.10;
        if let Some(item) = find(table, "band") {
            band = self.number("lods.band", item)?;
            // The two bands may not meet: below the larger size's, above the smaller's.
            let apart = sizes[1] * (1.0 + band) < sizes[0] * (1.0 - band);
            if !((0.0..0.45).contains(&band) && apart) {
                return Err(bad("band", "is how far either way of each of `sizes`, as a part of it, two levels are both drawn through a screen door: from 0 (none: a level changes at once) to under 0.45, and narrow enough that the two sizes' bands do not meet, as `band = 0.10`.", item));
            }
        }
        let mut shadows = false;
        if let Some(item) = find(table, "shadows") {
            shadows =
                item.get_ref().as_bool().ok_or_else(|| self.wrong("lods.shadows", "true or false", item))?;
        }
        let mut impostor = 0.05;
        if let Some(item) = find(table, "impostor") {
            impostor = self.number("lods.impostor", item)?;
            if !(0.0..=1.0).contains(&impostor) {
                return Err(bad("impostor", "is the part of the picture's height below which a model of many triangles is drawn from pictures of it, from 0 (none is) to 1, as `impostor = 0.05`.", item));
            }
        }
        Ok((sizes, far, band, shadows, impostor))
    }
}
