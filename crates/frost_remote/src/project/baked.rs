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
    /// Its reflection probes: `reflections = "auto"` or `[{ at, from, to }]`.
    pub(crate) reflections: Reflecting,
    /// Kept live as the game plays (`live = { probes, rays }`): how many probes are traced
    /// again a step (64) and how many rays each sends (128); None, baked once.
    pub(crate) live: Option<(u32, u32)>,
    /// Each probe keeps what it sees, so light does not leak through a thin wall
    /// (`visibility = true`); off, the probes round a point are mixed by nearness alone.
    pub(crate) visibility: bool,
}

/// Where a bake's reflection probes are (`frost_render::bake::Reflections`).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum Reflecting {
    /// None.
    #[default]
    None,
    /// `"auto"`: one in each denser box and a few across the grid.
    Auto,
    /// Each where it gathers its light, and the box it answers for.
    Placed(Vec<([f32; 3], [f32; 3], [f32; 3])>),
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
            reflections: Reflecting::None,
            live: None,
            visibility: false,
        }
    }
}

/// What light round the eye traces a step when the project says nothing: probes, and rays each.
#[cfg(feature = "protocol")]
const ROUND: (u32, u32) = (128, 64);

#[cfg(feature = "protocol")]
impl Baking {
    /// Whether it says where its probes are, and so stands still.
    pub(crate) fn boxed(&self) -> bool {
        self.bounds.is_some() || !self.boxes.is_empty()
    }

    /// The probes a step and rays each of light round the eye, or why it cannot be as written.
    pub(crate) fn round(&self) -> Result<(u32, u32), String> {
        let only = |key: &str| {
            format!(
                "`{key}` is for a grid that stands still, and the light of a world with a ground or a \
                 scatter goes with the eye: write the box it is wanted in, `from` and `to`, or leave \
                 `{key}` out"
            )
        };
        if self.visibility {
            return Err(only("visibility"));
        }
        if self.reflections != Reflecting::None {
            return Err(only("reflections"));
        }
        Ok(self.live.unwrap_or(ROUND))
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
        if let Some(item) = find(table, "reflections") {
            baking.reflections = self.reflections(item)?;
        }
        if let Some(item) = find(table, "live") {
            let live = self.table("render.baked.live", item)?;
            self.only(live, "render.baked.live.", &super::keys::names(super::keys::BAKED_LIVE))?;
            let mut pace = (64, 128);
            if let Some(item) = find(live, "probes") {
                pace.0 = self.whole(
                    "render.baked.live.probes",
                    item,
                    1,
                    4096,
                    "how many probes are traced again a step",
                )? as u32;
            }
            if let Some(item) = find(live, "rays") {
                pace.1 =
                    self.whole("render.baked.live.rays", item, 16, 1024, "how many rays each sends")? as u32;
            }
            baking.live = Some(pace);
        }
        if let Some(item) = find(table, "visibility") {
            baking.visibility = item
                .get_ref()
                .as_bool()
                .ok_or_else(|| self.wrong("render.baked.visibility", "true or false", item))?;
        }
        Ok(baking)
    }

    /// `[render.baked] reflections`: `"auto"`, or up to `frost_gfx::REFLECTIONS` probes, each
    /// its `at` inside its box `from` to `to`.
    fn reflections(&self, item: Item<'_, '_>) -> Result<Reflecting, ProjectError> {
        let path = "render.baked.reflections";
        if item.get_ref().as_str() == Some("auto") {
            return Ok(Reflecting::Auto);
        }
        let expected = "\"auto\" or a list of probes, `{ at, from, to }` each";
        let list = item.get_ref().as_array().ok_or_else(|| self.wrong(path, expected, item))?;
        if list.len() > frost_gfx::REFLECTIONS {
            return Err(ProjectError::BadValue {
                path: path.to_owned(),
                problem: format!(
                    "has {} probes, and a scene has at most {}: give one probe a box that holds what two did.",
                    list.len(),
                    frost_gfx::REFLECTIONS
                ),
                line: self.line(item.span().start),
            });
        }
        let mut placed = Vec::new();
        for (at, one) in list.iter().enumerate() {
            let path = format!("{path}[{at}]");
            let probe = self.table(&path, one)?;
            self.only(probe, &format!("{path}."), &super::keys::names(super::keys::BAKED_REFLECTION))?;
            let span = self.span(probe, one, &path)?;
            let point = find(probe, "at").map(|item| self.point(&format!("{path}.at"), item)).transpose()?;
            let (Some((from, to)), Some(point)) = (span, point) else {
                return Err(ProjectError::BadValue {
                    path,
                    problem:
                        "is a reflection probe: write where it sees from, `at`, and its box, `from` and `to`."
                            .to_owned(),
                    line: self.line(one.span().start),
                });
            };
            if !(0..3).all(|k| from[k] < point[k] && point[k] < to[k]) {
                return Err(ProjectError::BadValue {
                    path: format!("{path}.at"),
                    problem: "is outside the probe's box: put `at` between `from` and `to`.".to_owned(),
                    line: self.line(one.span().start),
                });
            }
            placed.push((point, from, to));
        }
        Ok(Reflecting::Placed(placed))
    }

    /// Three numbers, `[x, y, z]`.
    fn point(&self, path: &str, item: Item<'_, '_>) -> Result<[f32; 3], ProjectError> {
        let list = item.get_ref().as_array().filter(|list| list.len() == 3);
        let list = list.ok_or_else(|| self.wrong(path, "three numbers, [x, y, z]", item))?;
        let mut out = [0.0; 3];
        for (at, value) in list.iter().enumerate() {
            out[at] = self.number(&format!("{path}[{at}]"), value)?;
        }
        Ok(out)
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
