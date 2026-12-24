//! `Tints.list` made into what the draws read: for a model and a text, the colour each of
//! its parts is multiplied by (white where none is named). Each pair is worked out once,
//! when it is first seen, and kept, so a frame that draws things whose tints have not
//! changed reads them and makes nothing.

use std::collections::HashMap;

use frost_core::{parse_tints, ComponentId, Entity, TintKey, World};

use crate::meshes::{Parts, DECLARED};

/// How many texts are kept before they are all let go and worked out again as they are
/// met: a script that writes a new text every step does not grow this without end.
const MOST: usize = 1024;

/// The colours each model's parts are multiplied by, by its tints' text.
#[derive(Debug, Default)]
pub(crate) struct Tinted {
    by_model: HashMap<String, HashMap<String, Vec<u32>>>,
    kept: usize,
    /// The versions of `Tints.list` and `Mesh.file` when every thing's was last looked
    /// at: while they stand, nothing new can be met and nothing is looked at.
    seen: Option<(u64, u64)>,
}

impl Tinted {
    /// Lets go of every text kept, when a model is handed over again.
    pub(crate) fn clear(&mut self) {
        self.by_model.clear();
        self.kept = 0;
        self.seen = None;
    }

    /// Works out the parts' colours of every thing of `world` with a `Mesh` and `Tints`
    /// (`mesh`, `tints`) whose text was not seen with its model before. A text that cannot
    /// tint its model (`frost check` and the load say why: [`first_wrong`]) tints nothing.
    pub(crate) fn keep(
        &mut self,
        world: &World,
        (mesh, tints): (ComponentId, ComponentId),
        models: &[(String, std::sync::Arc<Parts>)],
    ) {
        let now =
            (world.version(tints, "list").expect(DECLARED), world.version(mesh, "file").expect(DECLARED));
        if self.seen == Some(now) {
            return;
        }
        let files = world.column_str(mesh, "file").expect(DECLARED);
        let texts = world.column_str(tints, "list").expect(DECLARED);
        for (entity, text) in world.entities(tints).zip(texts) {
            let Some(file) = world.row(entity, mesh).map(|at| &files[at]) else { continue };
            if text.is_empty() || self.by_model.get(file).is_some_and(|texts| texts.contains_key(text)) {
                continue;
            }
            let Some((_, parts)) = models.iter().find(|(name, _)| name == file) else { continue };
            if self.kept >= MOST {
                self.clear();
            }
            let colours = colours(text, parts).unwrap_or_default();
            self.by_model.entry(file.clone()).or_default().insert(text.clone(), colours);
            self.kept += 1;
        }
        // A pair let go by a clear above is met again next frame, so then look again.
        self.seen = (self.kept < MOST).then_some(now);
    }

    /// The colour each part of `model` is multiplied by under `text`, as `0xRRGGBB` in the
    /// parts' order; None (all white) for an empty text or a pair not kept.
    pub(crate) fn of(&self, model: &str, text: &str) -> Option<&[u32]> {
        if text.is_empty() {
            return None;
        }
        let kept = self.by_model.get(model).and_then(|texts| texts.get(text));
        kept.map(Vec::as_slice).filter(|colours| !colours.is_empty())
    }
}

/// Each part's colour under `text`: the colour of the entry that names its material, by
/// name or by place, else white. An error, in words, for a text that is not tints or
/// names a material the model's parts are not painted with.
pub(crate) fn colours(text: &str, parts: &Parts) -> Result<Vec<u32>, String> {
    let tints = parse_tints(text).map_err(|error| error.to_string())?;
    let mut colours = vec![0xff_ffff; parts.len()];
    for (key, colour) in &tints {
        let mut met = false;
        for (part, (_, look)) in parts.iter().enumerate() {
            let named = look.material.as_ref().is_some_and(|(at, name)| match key {
                TintKey::Name(wanted) => name == wanted,
                TintKey::Index(wanted) => at == wanted,
            });
            if named {
                colours[part] = *colour;
                met = true;
            }
        }
        if !met {
            let mut known: Vec<String> = Vec::new();
            for (_, look) in parts {
                if let Some((at, name)) = &look.material {
                    let one = format!("#{at} \"{name}\"");
                    if !known.contains(&one) {
                        known.push(one);
                    }
                }
            }
            let what = match key {
                TintKey::Name(name) => format!("\"{name}\""),
                TintKey::Index(at) => format!("#{at}"),
            };
            let known = if known.is_empty() { "none".to_owned() } else { known.join(", ") };
            return Err(format!(
                "the model's parts are painted with no material {what}; its materials: {known}"
            ));
        }
    }
    Ok(colours)
}

/// The first thing of `world` with a `Mesh` whose `Tints.list` cannot tint its model: the
/// thing, the text, and why. A model not handed over is another error's
/// ([`crate::Renderer::missing_model`]); a `Tints` with no `Mesh` tints nothing.
pub(crate) fn first_wrong<'a>(
    world: &'a World,
    (mesh, tints): (ComponentId, ComponentId),
    models: &[(String, std::sync::Arc<Parts>)],
) -> Option<(Entity, &'a str, String)> {
    let files = world.column_str(mesh, "file").expect(DECLARED);
    let texts = world.column_str(tints, "list").expect(DECLARED);
    world.entities(tints).zip(texts).find_map(|(entity, text)| {
        if text.is_empty() {
            return None;
        }
        let file = &files[world.row(entity, mesh)?];
        let (_, parts) = models.iter().find(|(name, _)| name == file)?;
        colours(text, parts).err().map(|why| (entity, text.as_str(), why))
    })
}

/// `colour` multiplied by `by`, each of red, green and blue as a fraction of 255.
pub(crate) fn times(colour: i32, by: u32) -> i32 {
    let channel = |shift: u32| {
        let a = (colour as u32 >> shift) & 0xff;
        let b = (by >> shift) & 0xff;
        ((a * b + 127) / 255) << shift
    };
    (channel(16) | channel(8) | channel(0)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meshes::Look;
    use frost_gfx::MeshData;

    fn parts() -> Parts {
        let look = |material: Option<(u32, &str)>| Look {
            material: material.map(|(at, name)| (at, name.to_owned())),
            ..Look::default()
        };
        vec![
            (MeshData::default(), look(Some((0, "body")))),
            (MeshData::default(), look(Some((1, "wax_seal")))),
            (MeshData::default(), look(None)),
            (MeshData::default(), look(Some((2, "trim")))),
        ]
    }

    #[test]
    fn a_named_material_s_parts_take_its_colour_and_the_rest_stay_white() {
        assert_eq!(
            colours("wax_seal = 0xff3020", &parts()),
            Ok(vec![0xffffff, 0xff3020, 0xffffff, 0xffffff])
        );
        assert_eq!(
            colours("#2 = 0x2050ff, body = 0x000000,", &parts()),
            Ok(vec![0, 0xffffff, 0xffffff, 0x2050ff])
        );
        assert_eq!(colours("", &parts()), Ok(vec![0xffffff; 4]));
        assert_eq!(
            colours("seal = 0xff3020", &parts()),
            Err("the model's parts are painted with no material \"seal\"; its materials: #0 \"body\", #1 \"wax_seal\", #2 \"trim\"".to_owned())
        );
        assert_eq!(
            colours("#7 = 0xff3020", &parts()).unwrap_err().split(';').next(),
            Some("the model's parts are painted with no material #7")
        );
        assert!(colours("wax_seal = red", &parts()).unwrap_err().starts_with("at character 12: "));
    }

    #[test]
    fn white_changes_nothing_and_black_takes_all() {
        assert_eq!(times(0x80c0ff, 0xffffff), 0x80c0ff);
        assert_eq!(times(0x80c0ff, 0x000000), 0);
        assert_eq!(times(0xffffff, 0xff3020), 0xff3020);
        assert_eq!(times(0x808080, 0x808080), 0x404040);
    }
}
