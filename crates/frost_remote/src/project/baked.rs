//! `[render.baked]`: light bounced round the game's still meshes, baked once into a grid of
//! probes the lit pass reads in place of the light that is everywhere (`parts/baking.rs`).

use super::{find, Item, ProjectError, Reader, Table};

/// A box, its low and high corners.
type Span = ([f32; 3], [f32; 3]);

/// How the game's light is baked.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Baking {
    /// Metres between probes (1).
    pub(crate) spacing: f32,
    /// Rays from each probe (256).
    pub(crate) rays: u32,
    /// Points drawn on the glowing surfaces from each probe (256).
    pub(crate) glows: u32,
    /// How many times light bounces (3).
    pub(crate) bounces: u32,
    /// The box the grid fills, `from` and `to`; None: round the still meshes.
    pub(crate) bounds: Option<Span>,
    /// Denser grids where the camera goes: `boxes = [{ from, to, spacing }]`.
    pub(crate) boxes: Vec<([f32; 3], [f32; 3], f32)>,
    /// The things that move, by name, with what is under them: left out of the bake, and
    /// lit by it as they go.
    pub(crate) moving: Vec<String>,
}

impl Default for Baking {
    fn default() -> Self {
        Self {
            spacing: 1.0,
            rays: 256,
            glows: 256,
            bounces: 3,
            bounds: None,
            boxes: Vec::new(),
            moving: Vec::new(),
        }
    }
}

impl Reader<'_> {
    /// The `[render]` table's `baked`, if it has one: only a 3D game's may.
    pub(super) fn baked_of(
        &self,
        render: Item<'_, '_>,
        space: frost_core::Space,
    ) -> Result<Option<Baking>, ProjectError> {
        let Some(baked) = self.table("render", render).ok().and_then(|table| find(table, "baked")) else {
            return Ok(None);
        };
        if space == frost_core::Space::Two {
            return Err(ProjectError::BadValue {
                path: "render.baked".to_owned(),
                problem: "bakes the light of a 3D game's meshes, and this game is 2D (`space = \"3d\"` makes one 3D).".to_owned(),
                line: self.line(baked.span().start),
            });
        }
        self.baked(baked).map(Some)
    }

    /// Reads `[render.baked]`.
    pub(super) fn baked(&self, item: Item<'_, '_>) -> Result<Baking, ProjectError> {
        let table = self.table("render.baked", item)?;
        self.only(table, "render.baked.", &super::keys::names(super::keys::BAKED))?;
        let mut baking = Baking::default();
        if let Some(spacing) = self.spacing(table, "render.baked")? {
            baking.spacing = spacing;
        }
        if let Some(item) = find(table, "rays") {
            baking.rays =
                self.whole("render.baked.rays", item, 16, 4096, "how many rays each probe sends")? as u32;
        }
        if let Some(item) = find(table, "glows") {
            baking.glows = self.whole(
                "render.baked.glows",
                item,
                16,
                16384,
                "how many points on the glowing surfaces each probe draws",
            )? as u32;
        }
        if let Some(item) = find(table, "bounces") {
            baking.bounces =
                self.whole("render.baked.bounces", item, 1, 8, "how many times light bounces")? as u32;
        }
        baking.bounds = self.span(table, item, "render.baked")?;
        if let Some(item) = find(table, "boxes") {
            let path = "render.baked.boxes";
            let list = item.get_ref().as_array().ok_or_else(|| self.wrong(path, "a list of boxes", item))?;
            if list.len() > frost_gfx::BAKED_BOXES {
                return Err(ProjectError::BadValue {
                    path: path.to_owned(),
                    problem: format!(
                        "has {} boxes, and a bake has at most {}: make one box hold what two did.",
                        list.len(),
                        frost_gfx::BAKED_BOXES
                    ),
                    line: self.line(item.span().start),
                });
            }
            for (at, one) in list.iter().enumerate() {
                let path = format!("{path}[{at}]");
                let boxed = self.table(&path, one)?;
                self.only(boxed, &format!("{path}."), &super::keys::names(super::keys::BAKED_BOX))?;
                let span = self.span(boxed, one, &path)?;
                let spacing = self.spacing(boxed, &path)?;
                let (Some((from, to)), Some(spacing)) = (span, spacing) else {
                    return Err(ProjectError::BadValue {
                        path,
                        problem:
                            "is a denser box where the camera goes: write its `from`, `to` and `spacing`."
                                .to_owned(),
                        line: self.line(one.span().start),
                    });
                };
                baking.boxes.push((from, to, spacing));
            }
        }
        if let Some(item) = find(table, "moving") {
            baking.moving = self.strings("render.baked.moving", item)?;
        }
        Ok(baking)
    }

    /// A table's `spacing`, from 0.05 to 100 metres.
    fn spacing(&self, table: Table<'_, '_>, path: &str) -> Result<Option<f32>, ProjectError> {
        let Some(item) = find(table, "spacing") else { return Ok(None) };
        let path = format!("{path}.spacing");
        let spacing = self.number(&path, item)?;
        if !(0.05..=100.0).contains(&spacing) {
            return Err(ProjectError::BadValue {
                path,
                problem: format!("is {spacing}, but it is the metres between probes, from 0.05 to 100."),
                line: self.line(item.span().start),
            });
        }
        Ok(Some(spacing))
    }

    /// A table's box, `from` and `to`: both or neither, `from` below `to` on every axis.
    fn span(
        &self,
        table: Table<'_, '_>,
        item: Item<'_, '_>,
        path: &str,
    ) -> Result<Option<Span>, ProjectError> {
        let corner = |name: &str| -> Result<Option<[f32; 3]>, ProjectError> {
            let Some(item) = find(table, name) else { return Ok(None) };
            let path = format!("{path}.{name}");
            let list = item.get_ref().as_array().filter(|list| list.len() == 3);
            let list = list.ok_or_else(|| self.wrong(&path, "three numbers, [x, y, z]", item))?;
            let mut out = [0.0; 3];
            for (at, value) in list.iter().enumerate() {
                out[at] = self.number(&format!("{path}[{at}]"), value)?;
            }
            Ok(Some(out))
        };
        match (corner("from")?, corner("to")?) {
            (Some(from), Some(to)) if (0..3).all(|k| from[k] < to[k]) => Ok(Some((from, to))),
            (None, None) => Ok(None),
            _ => {
                let item = find(table, "from").or_else(|| find(table, "to")).unwrap_or(item);
                Err(ProjectError::BadValue {
                    path: format!("{path}.from"),
                    problem:
                        "and `to` are the box the probes fill: write both, `from` below `to` on every axis."
                            .to_owned(),
                    line: self.line(item.span().start),
                })
            }
        }
    }
}
