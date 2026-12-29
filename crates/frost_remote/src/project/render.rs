//! The `[render]` table of a project file: the frame graph, the targets a frame is drawn
//! into and the passes that draw it. A project without one has the implicit graph, one
//! pass that draws every layer into the frame. The graph is compiled here too, so a
//! graph that cannot run is refused with the line of the pass at fault when the project
//! is read, never while playing.

use frost_gfx::graph::{
    EffectSpec, Format, Graph, GraphError, MaterialSpec, PassSpec, Size, Stage, TargetSpec, Work, FRAME,
};

/// What `[render] lights` and a tier's `lights` are, as their errors say it. A key of a
/// program that draws 3D: a 2D game's player knows no such key, and `frost export` gives
/// the player of a game that writes it `3d` (`parts::three`).
#[cfg(feature = "3d")]
pub(super) const LIGHTS: &str = "how many point and spot lights a frame is lit by at most (1 to 144)";
#[cfg(feature = "3d")]
const _: () = assert!(frost_gfx::MOST_LIGHTS == 144, "LIGHTS says the most");

use super::{find, Item, ProjectError, Reader};

/// The two numbers of a shorthand of `[render]`, when it is written: a `bloom`'s
/// threshold and strength, an `ao`'s radius and strength.
type Shorthand = Option<(f32, f32)>;

impl Reader<'_> {
    /// Reads the `[render]` table: the graph it declares, its `bloom`'s threshold and
    /// strength, which the painter adds to the graph the engine makes, and its `ao`'s
    /// radius and strength, which it adds to either.
    pub(super) fn render(&self, item: Item<'_, '_>) -> Result<(Graph, [Shorthand; 2]), ProjectError> {
        let table = self.table("render", item)?;
        self.only(table, "render.", &super::keys::names(super::keys::RENDER))?;
        let bad = |path: String, problem: String, item: Item<'_, '_>| ProjectError::BadValue {
            path,
            problem,
            line: self.line(item.span().start),
        };
        let bloom = match find(table, "bloom") {
            None => None,
            Some(item) => {
                if find(table, "passes").is_some() {
                    let problem = "is for the graph the engine makes, and this game writes its own passes: say where its bloom goes in them (a `bright`, a `blur` and an `add` pass; see `effects`), or take the passes out and keep this line. Write one of the two.".to_owned();
                    return Err(bad("render.bloom".to_owned(), problem, item));
                }
                let bloom = self.table("render.bloom", item)?;
                self.only(bloom, "render.bloom.", &super::keys::names(super::keys::BLOOM))?;
                let mut numbers = (0.85, 1.5);
                if let Some(item) = find(bloom, "threshold") {
                    numbers.0 = self.number("render.bloom.threshold", item)?;
                    if !(0.0..=1.0).contains(&numbers.0) {
                        let problem = format!(
                            "is {}, but it is how bright a colour must be to glow, from 0 to 1.",
                            numbers.0
                        );
                        return Err(bad("render.bloom.threshold".to_owned(), problem, item));
                    }
                }
                if let Some(item) = find(bloom, "strength") {
                    numbers.1 = self.number("render.bloom.strength", item)?;
                    if !(numbers.1.is_finite() && numbers.1 >= 0.0) {
                        let problem = format!(
                            "is {}, but it is how many times the glow is added back: 0 or more.",
                            numbers.1
                        );
                        return Err(bad("render.bloom.strength".to_owned(), problem, item));
                    }
                }
                Some(numbers)
            }
        };
        let mut raster = frost_gfx::Raster::default();
        if let Some(item) = find(table, "msaa") {
            let n = self.whole("render.msaa", item, 1, 4, "sample count (1 or 4)")? as u32;
            if ![1, 4].contains(&n) {
                return Err(bad("render.msaa".to_owned(), "must be 1 or 4.".to_owned(), item));
            }
            raster.samples = n;
        }
        let flags = [
            ("cull", &mut raster.cull),
            ("samplers", &mut raster.samplers),
            ("shadows", &mut raster.shadows),
        ];
        for (key, value) in flags {
            if let Some(item) = find(table, key) {
                *value = item
                    .get_ref()
                    .as_bool()
                    .ok_or_else(|| self.wrong(&format!("render.{key}"), "true or false", item))?;
            }
        }
        // The most cascades a sun's map is split into, whatever its light asks.
        if let Some(item) = find(table, "cascades") {
            let what = "the most cascades a sun's shadow map is split into (1 to 4)";
            raster.cascades = self.whole("render.cascades", item, 1, 4, what)? as u32;
        }
        // How many point and spot lights a frame is lit by at most.
        #[cfg(feature = "3d")]
        if let Some(item) = find(table, "lights") {
            raster.lights =
                self.whole("render.lights", item, 1, frost_gfx::MOST_LIGHTS as u64, LIGHTS)? as u32;
        }
        // A pictured sky: how many texels a side it is seen at.
        if let Some(item) = find(table, "sky") {
            let sky = self.table("render.sky", item)?;
            self.only(sky, "render.sky.", &super::keys::names(super::keys::SKY))?;
            if let Some(item) = find(sky, "size") {
                let what = "texels a side a pictured sky is seen at (64 to 1024)";
                raster.sky = self.whole("render.sky.size", item, 64, 1024, what)? as u32;
            }
        }
        // Baked light (`[render.baked]`, read by `Reader::baked_of`): the lit pipelines read it.
        #[cfg(feature = "baked")]
        {
            raster.baked = find(table, "baked").is_some();
        }
        // Ambient occlusion: how far round a point is looked, in metres, and how dark.
        let ao = match find(table, "ao") {
            None => None,
            Some(item) => {
                let ao = self.table("render.ao", item)?;
                self.only(ao, "render.ao.", &super::keys::names(super::keys::AO))?;
                let mut numbers = (1.0, 1.0);
                if let Some(item) = find(ao, "radius") {
                    numbers.0 = self.number("render.ao.radius", item)?;
                    if !(numbers.0 > 0.0 && numbers.0 <= 100.0) {
                        let problem = format!("is {}, but it is how far round a point is looked for what shades it, in metres: more than 0, at most 100.", numbers.0);
                        return Err(bad("render.ao.radius".to_owned(), problem, item));
                    }
                }
                if let Some(item) = find(ao, "strength") {
                    numbers.1 = self.number("render.ao.strength", item)?;
                    if !(0.0..=1.0).contains(&numbers.1) {
                        let problem = format!(
                            "is {}, but it is how dark a closed corner gets, from 0 (as lit as the open) to 1.",
                            numbers.1
                        );
                        return Err(bad("render.ao.strength".to_owned(), problem, item));
                    }
                }
                Some((item, numbers))
            }
        };
        let mut graph = Graph {
            targets: Vec::new(),
            passes: Vec::new(),
            materials: Vec::new(),
            effects: Vec::new(),
            raster,
        };
        let bloom = [bloom, ao.map(|(_, numbers)| numbers)];
        let options = bloom.iter().any(Option::is_some)
            || ["msaa", "cull", "samplers", "sky", "scale", "shadows", "cascades", "taa"]
                .iter()
                .any(|key| find(table, key).is_some());
        #[cfg(feature = "3d")]
        let options = options || find(table, "lights").is_some();
        #[cfg(feature = "mirror")]
        let options = options || find(table, "mirror").is_some() || find(table, "ssr").is_some();
        #[cfg(feature = "baked")]
        let options = options || find(table, "baked").is_some();
        if options
            && ["targets", "passes", "materials", "effects"].iter().all(|key| find(table, key).is_none())
        {
            return Ok((graph, bloom));
        }
        if let Some(item) = find(table, "targets") {
            for (name, item) in self.table("render.targets", item)? {
                let path = format!("render.targets.{}", name.get_ref());
                let target = self.table(&path, item)?;
                self.only(target, &format!("{path}."), &super::keys::names(super::keys::TARGET))?;
                let format = match find(target, "format") {
                    None => Format::Rgba8,
                    Some(item) => match self.string(&format!("{path}.format"), item)?.as_str() {
                        "rgba8" => Format::Rgba8,
                        "rgba16f" => Format::Rgba16Float,
                        "depth" => Format::Depth,
                        other => {
                            let problem = format!("is \"{other}\", but must be \"rgba8\" (8-bit colour, as the frame), \"rgba16f\" (16-bit float, for light) or \"depth\" (what a pass that draws meshes tests).");
                            return Err(bad(format!("{path}.format"), problem, item));
                        }
                    },
                };
                let size = match find(target, "size") {
                    None => Size::Frame,
                    Some(item) => self.size(&format!("{path}.size"), item)?,
                };
                graph.targets.push(TargetSpec { name: name.get_ref().to_string(), format, size });
            }
        }
        if let Some(item) = find(table, "materials") {
            for (name, item) in self.table("render.materials", item)? {
                let path = format!("render.materials.{}", name.get_ref());
                let material = self.table(&path, item)?;
                self.only(material, &format!("{path}."), &super::keys::names(super::keys::MATERIAL))?;
                let stage = |key: &str| {
                    find(material, key)
                        .map(|item| self.string(&format!("{path}.{key}"), item))
                        .transpose()
                        .map(|file| file.map(|file| Stage { file, wgsl: String::new() }))
                };
                let (vertex, fragment, light) = (stage("vertex")?, stage("fragment")?, stage("light")?);
                let pictures = self.own_pictures(material, &path, "a material")?;
                let name = name.get_ref().to_string();
                let mut reach = 0.0;
                if let Some(item) = find(material, "reach") {
                    reach = self.number(&format!("{path}.reach"), item)?;
                    if !(reach > 0.0 && reach.is_finite() && vertex.is_some()) {
                        let problem = "is how many metres the material's `vertex` moves a point at most, above 0, for a material with a `vertex`: what it is drawn on is left out of a view it is that far out of, as `reach = 0.5`.".to_owned();
                        return Err(bad(format!("{path}.reach"), problem, item));
                    }
                }
                let mut on = Vec::new();
                if let Some(item) = find(material, "on") {
                    let path = format!("{path}.on");
                    on = self.strings(&path, item)?;
                    let taken = |part: &String| graph.materials.iter().find(|other| other.on.contains(part));
                    if let Some((part, other)) = on.iter().find_map(|part| Some((part, taken(part)?))) {
                        let problem = format!("names \"{part}\", and so does `render.materials.{}`: a part is drawn with one material.", other.name);
                        return Err(bad(path, problem, item));
                    }
                    if on.is_empty() || on.iter().any(String::is_empty) {
                        let problem = "names no material of a model: it lists the names the models' files give theirs, as `on = [\"Leaves\"]`, whose parts are drawn with this one.".to_owned();
                        return Err(bad(path, problem, item));
                    }
                }
                let material = MaterialSpec { name, on, vertex, fragment, light, pictures, reach };
                if material.stages().into_iter().all(Option::is_none) {
                    let problem = "has no `vertex`, `fragment` or `light`: a material names the WGSL file of at least one of its functions.".to_owned();
                    return Err(bad(path, problem, item));
                }
                graph.materials.push(material);
            }
        }
        // A game's own effects: each a WGSL file and how many targets it reads.
        let mut effect_lines = Vec::new();
        if let Some(item) = find(table, "effects") {
            for (name, item) in self.table("render.effects", item)? {
                let path = format!("render.effects.{}", name.get_ref());
                let effect = self.table(&path, item)?;
                self.only(effect, &format!("{path}."), &super::keys::names(super::keys::EFFECT))?;
                let Some(file) = find(effect, "file") else {
                    let problem =
                        "has no `file`: an effect names the WGSL file of its `effect` function.".to_owned();
                    return Err(bad(path, problem, item));
                };
                let file = self.string(&format!("{path}.file"), file)?;
                let reads = match find(effect, "reads") {
                    None => 1,
                    Some(item) => {
                        self.whole(&format!("{path}.reads"), item, 1, 2, "how many targets it reads")?
                            as usize
                    }
                };
                let stage = Stage { file, wgsl: String::new() };
                let pictures = self.own_pictures(effect, &path, "an effect")?;
                graph.effects.push(EffectSpec { name: name.get_ref().to_string(), reads, stage, pictures });
                effect_lines.push((path, self.line(item.span().start)));
            }
        }
        // Materials alone keep the implicit passes, which the game's space gives.
        if find(table, "passes").is_none() && !graph.materials.is_empty() {
            if let Err(error @ GraphError::Materials(_)) = graph.compile() {
                let problem = format!("does not run: {error}.");
                return Err(bad("render.materials".to_owned(), problem, item));
            }
            return Ok((graph, bloom));
        }
        let Some(passes) = find(table, "passes") else {
            return Err(bad("render".to_owned(), "has no `passes`: the passes a frame is drawn in, in order, as `passes = [{ name = \"world\", draw = \"layers\" }]`.".to_owned(), item));
        };
        let list = passes
            .get_ref()
            .as_array()
            .ok_or_else(|| self.wrong("render.passes", "a list of tables", passes))?;
        let mut lines = Vec::new();
        for (at, item) in list.iter().enumerate() {
            let path = format!("render.passes[{at}]");
            let pass = self.table(&path, item)?;
            self.only(pass, &format!("{path}."), &super::keys::names(super::keys::PASS))?;
            let text = |key: &str| {
                find(pass, key).map(|item| self.string(&format!("{path}.{key}"), item)).transpose()
            };
            let name = text("name")?.ok_or_else(|| bad(path.clone(), "has no `name`: each pass is named, and the name is what `render.passes` and `blame.pixel` say.".to_owned(), item))?;
            let layer = |key: &str, default: i32| match find(pass, key) {
                None => Ok(default),
                Some(item) => item
                    .get_ref()
                    .as_integer()
                    .and_then(|x| i32::from_str_radix(x.as_str(), x.radix()).ok())
                    .ok_or_else(|| self.wrong(&format!("{path}.{key}"), "a whole number: a layer", item)),
            };
            let number = |key: &str, default: f32| {
                find(pass, key).map_or(Ok(default), |item| self.number(&format!("{path}.{key}"), item))
            };
            let draw = text("draw")?;
            if draw.as_deref() != Some("outline") {
                let outlined =
                    pass.iter().find(|(key, _)| ["ink", "rim", "widths"].contains(&&**key.get_ref()));
                if let Some((key, item)) = outlined {
                    let problem = "is for a pass that draws an outline (`draw = \"outline\"`).".to_owned();
                    return Err(bad(format!("{path}.{}", key.get_ref()), problem, item));
                }
            }
            let work = match (draw, text("effect")?) {
                (Some(draw), None) if draw == "layers" => {
                    if let Some((key, item)) = pass
                        .iter()
                        .find(|(key, _)| ["threshold", "strength", "read"].contains(&&**key.get_ref()))
                    {
                        let problem = "is for an effect, and this pass draws layers.".to_owned();
                        return Err(bad(format!("{path}.{}", key.get_ref()), problem, item));
                    }
                    let (from, to) = (layer("from", i32::MIN)?, layer("to", i32::MAX)?);
                    if from > to {
                        let problem = format!("is {from}, above `to` ({to}): the pass would draw no layer.");
                        return Err(bad(format!("{path}.from"), problem, item));
                    }
                    Work::Layers { from, to }
                }
                (Some(draw), None) if draw == "outline" => {
                    if let Some(item) = find(pass, "read") {
                        let problem = "is for an effect, and this pass draws an outline.".to_owned();
                        return Err(bad(format!("{path}.read"), problem, item));
                    }
                    let mut ring = frost_gfx::graph::Ring::default();
                    for (key, colour) in [("ink", &mut ring.ink), ("rim", &mut ring.rim)] {
                        if let Some(item) = find(pass, key) {
                            *colour = self.whole(
                                &format!("{path}.{key}"),
                                item,
                                0,
                                0xff_ffff,
                                "a colour (0xRRGGBB)",
                            )? as u32;
                        }
                    }
                    if let Some(item) = find(pass, "widths") {
                        let at = format!("{path}.widths");
                        let what = "how far the ink and the rim reach, in points: [ink, rim]";
                        let list = item.get_ref().as_array().filter(|list| list.len() == 2);
                        let list = list.ok_or_else(|| self.wrong(&at, what, item))?;
                        for (width, item) in ring.widths.iter_mut().zip(list.iter()) {
                            *width = self.number(&at, item)?;
                        }
                    }
                    let (from, to) = (layer("from", i32::MIN)?, layer("to", i32::MAX)?);
                    Work::Outline {
                        from,
                        to,
                        ring,
                        threshold: number("threshold", 0.55)?,
                        strength: number("strength", 1.0)?,
                    }
                }
                (Some(draw), None) if draw == "meshes" => {
                    let effectish = ["threshold", "strength", "read", "from", "to"];
                    if let Some((key, item)) =
                        pass.iter().find(|(key, _)| effectish.contains(&&**key.get_ref()))
                    {
                        let problem = "is not for a pass that draws meshes.".to_owned();
                        return Err(bad(format!("{path}.{}", key.get_ref()), problem, item));
                    }
                    Work::Meshes
                }
                (Some(draw), None) if draw == "sky" => {
                    let effectish = ["threshold", "strength", "read", "from", "to"];
                    if let Some((key, item)) =
                        pass.iter().find(|(key, _)| effectish.contains(&&**key.get_ref()))
                    {
                        let problem = "is not for a pass that draws the sky.".to_owned();
                        return Err(bad(format!("{path}.{}", key.get_ref()), problem, item));
                    }
                    Work::Sky
                }
                (Some(draw), None) => {
                    let problem = format!("is \"{draw}\", but a pass draws \"layers\" (the quads of the layers from `from` to `to`), \"outline\" (a ring round what those layers draw), \"meshes\" (the world's meshes, lit) or \"sky\" (a 3D world's `Sky`).");
                    return Err(bad(format!("{path}.draw"), problem, item));
                }
                (None, Some(effect)) => {
                    if let Some((key, item)) =
                        pass.iter().find(|(key, _)| ["from", "to"].contains(&&**key.get_ref()))
                    {
                        let problem =
                            "is for a pass that draws layers, and this pass runs an effect.".to_owned();
                        return Err(bad(format!("{path}.{}", key.get_ref()), problem, item));
                    }
                    Work::Effect {
                        name: effect,
                        threshold: number("threshold", 0.6)?,
                        strength: number("strength", 1.0)?,
                    }
                }
                _ => {
                    let problem =
                        "needs either `draw = \"layers\"` or `effect = \"NAME\"`, not both and not neither."
                            .to_owned();
                    return Err(bad(path, problem, item));
                }
            };
            let read = match find(pass, "read") {
                Some(item) => self.strings(&format!("{path}.read"), item)?,
                None => Vec::new(),
            };
            let into = text("into")?.unwrap_or_else(|| FRAME.to_owned());
            let depth = text("depth")?;
            graph.passes.push(PassSpec { name, work, into, read, depth });
            lines.push(self.line(item.span().start));
        }
        // Compiled now, so what cannot run is said with the line of its pass.
        if let Err(error) = graph.compile() {
            let named = |name: &str| graph.passes.iter().position(|pass| pass.name == name);
            let at = match &error {
                GraphError::Twice(name) => named(name),
                GraphError::NoTarget { pass, .. }
                | GraphError::ReadsItself { pass, .. }
                | GraphError::ReadBeforeWritten { pass, .. }
                | GraphError::NotDrawn { pass, .. }
                | GraphError::Effect { pass, .. } => named(pass),
                GraphError::GameEffect { effect, .. } => {
                    let at = graph.effects.iter().position(|known| known.name == *effect);
                    if let Some((path, line)) = at.and_then(|at| effect_lines.get(at)).cloned() {
                        return Err(ProjectError::BadValue {
                            path,
                            problem: format!("does not run: {error}."),
                            line,
                        });
                    }
                    None
                }
                GraphError::NoFrame | GraphError::Materials(_) => None,
            };
            let path = at.map_or_else(|| "render".to_owned(), |at| format!("render.passes[{at}]"));
            let line = at.map_or_else(|| self.line(item.span().start), |at| lines[at]);
            return Err(ProjectError::BadValue { path, problem: format!("does not run: {error}."), line });
        }
        // Occlusion goes before the passes that draw meshes: the game's passes must have
        // one, and none of the names it brings.
        if let Some((item, (radius, strength))) = ao {
            if !graph.passes.iter().any(|pass| pass.work == Work::Meshes) {
                let problem = "shades the light of the passes that draw meshes, and none of this game's `passes` has `draw = \"meshes\"`.".to_owned();
                return Err(bad("render.ao".to_owned(), problem, item));
            }
            if let Err(error) = graph.clone().occluded(radius, strength).compile() {
                let problem = format!("does not run with this game's passes: {error}. It adds the targets `ao`, `ao_distance`, `ao_depth` and `ao_rough` and the passes `ao_seen`, `ao_occlude` and `ao_soften`: name the game's own another way.");
                return Err(bad("render.ao".to_owned(), problem, item));
            }
        }
        Ok((graph, bloom))
    }

    /// `[render] mirror = { y, materials, size }`: a flat mirror in the plane at
    /// height `y`, the parts painted with the models' `materials` (by name) its glass, its
    /// target `size` ("frame/2" when left out). Only a 3D game's, whose graph draws meshes.
    #[cfg(feature = "mirror")]
    pub(super) fn mirror_of(
        &self,
        item: Item<'_, '_>,
        space: frost_core::Space,
        graph: &Graph,
    ) -> Result<Option<(f32, Vec<String>, Size)>, ProjectError> {
        let Some(item) = self.table("render", item).ok().and_then(|table| find(table, "mirror")) else {
            return Ok(None);
        };
        let bad = |path: &str, problem: &str, item: Item<'_, '_>| ProjectError::BadValue {
            path: path.to_owned(),
            problem: problem.to_owned(),
            line: self.line(item.span().start),
        };
        let mirror = self.table("render.mirror", item)?;
        self.only(mirror, "render.mirror.", &super::keys::names(super::keys::MIRROR))?;
        if space == frost_core::Space::Two {
            let problem = "is a flat mirror of a 3D game's meshes, and this game is 2D (`space = \"3d\"` makes one 3D).";
            return Err(bad("render.mirror", problem, item));
        }
        let Some(height) = find(mirror, "y") else {
            return Err(bad(
                "render.mirror",
                "has no `y`: the height of the mirror's plane, in metres.",
                item,
            ));
        };
        let y = self.number("render.mirror.y", height)?;
        if !y.is_finite() {
            return Err(bad("render.mirror.y", "is not a finite number.", height));
        }
        let Some(named) = find(mirror, "materials") else {
            let problem = "has no `materials`: the names of the models' materials that are the mirror (a floor's), as their files name them.";
            return Err(bad("render.mirror", problem, item));
        };
        let materials = self.strings("render.mirror.materials", named)?;
        if materials.is_empty() {
            return Err(bad(
                "render.mirror.materials",
                "names no material, so nothing would be the mirror.",
                named,
            ));
        }
        let size =
            find(mirror, "size").map_or(Ok(Size::Divided(2)), |at| self.size("render.mirror.size", at))?;
        let explicit = !graph.passes.is_empty();
        if explicit && !graph.passes.iter().any(|pass| pass.work == Work::Meshes) {
            let problem = "mirrors the passes that draw meshes, and none of this game's `passes` has `draw = \"meshes\"`.";
            return Err(bad("render.mirror", problem, item));
        }
        if explicit {
            if let Err(error) = graph.clone().mirrored(y, materials.clone(), size).compile() {
                let problem = format!("does not run with this game's passes: {error}. It adds the targets `mirror` and `mirror_depth` and the pass `mirrored`: name the game's own another way.");
                return Err(bad("render.mirror", &problem, item));
            }
        }
        Ok(Some((y, materials, size)))
    }

    /// `[render] taa = { strength }`: temporal anti-aliasing (`frost_gfx::steady`), how much
    /// of what was kept stays from 0 to 1 (1 when left out). Only a 3D game's, whose graph
    /// draws meshes.
    pub(super) fn taa_of(
        &self,
        item: Item<'_, '_>,
        space: frost_core::Space,
        graph: &Graph,
    ) -> Result<Option<f32>, ProjectError> {
        let Some(item) = self.table("render", item).ok().and_then(|table| find(table, "taa")) else {
            return Ok(None);
        };
        let bad = |path: &str, problem: String, item: Item<'_, '_>| ProjectError::BadValue {
            path: path.to_owned(),
            problem,
            line: self.line(item.span().start),
        };
        let taa = self.table("render.taa", item)?;
        self.only(taa, "render.taa.", &super::keys::names(super::keys::TAA))?;
        let strength = find(taa, "strength").map_or(Ok(1.0), |at| self.number("render.taa.strength", at))?;
        if !(0.0..=1.0).contains(&strength) {
            let problem =
                format!("is {strength}, but it is how much of the frames before stays, from 0 (none) to 1.");
            return Err(bad("render.taa.strength", problem, item));
        }
        if space == frost_core::Space::Two {
            let problem = "steadies a 3D game's meshes, and this game is 2D (`space = \"3d\"` makes one 3D)."
                .to_owned();
            return Err(bad("render.taa", problem, item));
        }
        let explicit = !graph.passes.is_empty();
        if explicit && !graph.passes.iter().any(|pass| pass.work == Work::Meshes) {
            let problem = "steadies the passes that draw meshes, and none of this game's `passes` has `draw = \"meshes\"`.".to_owned();
            return Err(bad("render.taa", problem, item));
        }
        if explicit {
            if let Err(error) = graph.clone().steadied(strength).compile() {
                let problem = format!("does not run with this game's passes: {error}. It adds the targets `taa_steady`, `taa_scene`, `taa_distance` and `taa_depth` and the passes `taa_seen`, `taa` and `taa_shown`: name the game's own another way.");
                return Err(bad("render.taa", problem, item));
            }
        }
        Ok(Some(strength))
    }

    /// `[render] ssr = {}`: screen-space reflections (`frost_gfx`'s `ssr.rs`), traced in what
    /// `taa` kept, so only beside `[render] taa`.
    #[cfg(feature = "mirror")]
    pub(super) fn ssr_of(&self, item: Item<'_, '_>, taa: Option<f32>) -> Result<bool, ProjectError> {
        let Some(item) = self.table("render", item).ok().and_then(|table| find(table, "ssr")) else {
            return Ok(false);
        };
        let ssr = self.table("render.ssr", item)?;
        self.only(ssr, "render.ssr.", &super::keys::names(super::keys::SSR))?;
        if taa.is_none() {
            return Err(ProjectError::BadValue {
                path: "render.ssr".to_owned(),
                problem: "traces reflections in the picture temporal anti-aliasing keeps, and this game has none (`taa = {}` beside it gives it one).".to_owned(),
                line: self.line(item.span().start),
            });
        }
        Ok(true)
    }

    /// A material's or an effect's own `pictures` in its table at `path`, at most two: what
    /// its functions read as `picture_0` and `picture_1`. `what` is what it is, as said.
    fn own_pictures(
        &self,
        table: super::Table<'_, '_>,
        path: &str,
        what: &str,
    ) -> Result<Vec<String>, ProjectError> {
        let Some(item) = find(table, "pictures") else { return Ok(Vec::new()) };
        let pictures = self.strings(&format!("{path}.pictures"), item)?;
        if pictures.len() <= frost_gfx::graph::PICTURES {
            return Ok(pictures);
        }
        Err(ProjectError::BadValue {
            path: format!("{path}.pictures"),
            problem: format!(
                "names {} pictures, but {what} reads {} at most (`picture_0` and `picture_1`): a browser with WebGL 2 has sixteen picture slots, and the engine's own lighting takes fourteen. Pack more into one picture's red, green, blue and alpha.",
                pictures.len(),
                frost_gfx::graph::PICTURES
            ),
            line: self.line(item.span().start),
        })
    }

    /// A target's size: "frame", "frame/N" for the frame's size divided by N (2 to 16),
    /// or a whole number of pixels each way.
    fn size(&self, path: &str, item: Item<'_, '_>) -> Result<Size, ProjectError> {
        if item.get_ref().as_integer().is_some() {
            return Ok(Size::Pixels(self.whole(path, item, 1, 8192, "a side in pixels")? as u32));
        }
        let written = self.string(path, item)?;
        let divided = written.strip_prefix("frame/").and_then(|by| by.parse::<u32>().ok());
        match (written.as_str(), divided) {
            ("frame", _) => Ok(Size::Frame),
            (_, Some(by)) if (2..=16).contains(&by) => Ok(Size::Divided(by)),
            _ => Err(ProjectError::BadValue {
                path: path.to_owned(),
                problem: format!("is \"{written}\", but must be \"frame\", \"frame/N\" (the frame's size divided by N, from 2 to 16), or a whole number of pixels each way."),
                line: self.line(item.span().start),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use frost_gfx::graph::{Format, Size, Work};

    use crate::project::parse;

    const BLOOM: &str = r#"scene = "a"
[render]
targets = { scene = {}, glow = { size = "frame/4" }, soft = { format = "rgba16f", size = 64 } }
passes = [
    { name = "world", draw = "layers", to = 99, into = "scene" },
    { name = "bright", effect = "bright", read = ["scene"], into = "glow", threshold = 0.5 },
    { name = "soften", effect = "blur", read = ["glow"], into = "soft" },
    { name = "bloom", effect = "add", read = ["scene", "soft"], strength = 2 },
    { name = "ui", draw = "layers", from = -5 },
]
"#;

    #[test]
    fn a_render_table_reads_into_a_graph_that_compiles() {
        let graph = parse(BLOOM).unwrap().unwrap().render.expect("the project has a [render] table");
        // In the order of their names, as TOML keeps a table's keys.
        let shapes: Vec<_> =
            graph.targets.iter().map(|target| (target.name.as_str(), target.format, target.size)).collect();
        assert_eq!(
            shapes,
            [
                ("glow", Format::Rgba8, Size::Divided(4)),
                ("scene", Format::Rgba8, Size::Frame),
                ("soft", Format::Rgba16Float, Size::Pixels(64))
            ]
        );
        let passes = &graph.passes;
        assert_eq!(
            (passes[0].work.clone(), passes[0].into.as_str()),
            (Work::Layers { from: i32::MIN, to: 99 }, "scene")
        );
        let bright = Work::Effect { name: "bright".to_owned(), threshold: 0.5, strength: 1.0 };
        assert_eq!(passes[1].work, bright);
        assert_eq!(
            (passes[3].into.as_str(), passes[3].read.len()),
            ("frame", 2),
            "`into` left out is the frame"
        );
        assert_eq!(passes[4].work, Work::Layers { from: -5, to: i32::MAX });
        assert_eq!(graph.compile().unwrap().steps.len(), 5);
        assert_eq!(parse("scene = \"a\"\n").unwrap().unwrap().render, None, "no table, the implicit graph");
    }

    #[test]
    fn ambient_occlusion_is_a_radius_and_a_strength_for_a_game_that_draws_meshes() {
        let game = |render: &str| format!("scene = \"a\"\nspace = \"3d\"\n[render]\n{render}\n");
        let read = |render: &str| parse(&game(render)).unwrap().unwrap();
        assert_eq!(read("ao = {}").ao, Some((1.0, 1.0)), "a metre round, as dark as it gets");
        assert_eq!(read("ao = { radius = 2, strength = 0.25 }").ao, Some((2.0, 0.25)));
        assert_eq!(read("bloom = {}").ao, None, "not asked, not there");
        assert!(read("ao = {}").render.unwrap().passes.is_empty(), "the painter gives it the passes");
        let passes = "targets = { depth = { format = \"depth\" } }\npasses = [{ name = \"world\", draw = \"meshes\", depth = \"depth\" }, { name = \"ui\", draw = \"layers\" }]";
        assert_eq!(
            read(&format!("ao = {{}}\n{passes}")).ao,
            Some((1.0, 1.0)),
            "with a game's own passes too"
        );
        let refused = |render: &str| parse(&game(render)).unwrap_err().to_string();
        for (render, said) in [
            ("ao = { radius = 0 }", "`render.ao.radius` is 0, but it is how far round"),
            ("ao = { radius = 101 }", "more than 0, at most 100"),
            ("ao = { strength = 1.5 }", "`render.ao.strength` is 1.5, but it is how dark"),
            ("ao = { samples = 4 }", "render.ao.samples"),
            ("ao = 1", "render.ao"),
            (
                "ao = {}\npasses = [{ name = \"ui\", draw = \"layers\" }]",
                "none of this game's `passes` has `draw = \"meshes\"`",
            ),
        ] {
            assert!(refused(render).contains(said), "{render}: {}", refused(render));
        }
        let named = refused(&format!("ao = {{}}\n{}", passes.replace("depth = {", "ao = {}, depth = {")));
        assert!(
            named.contains("`render.ao` does not run with this game's passes") && named.contains("line 4"),
            "{named}"
        );
        let flat = parse("scene = \"a\"\n[render]\nao = {}\n").unwrap_err().to_string();
        assert!(
            flat.contains("`render.ao` shades the light of a 3D game's meshes, and this game is 2D"),
            "{flat}"
        );
    }

    #[cfg(feature = "mirror")]
    #[test]
    fn screen_space_reflections_need_temporal_anti_aliasing() {
        let game = |render: &str| format!("scene = \"a\"\nspace = \"3d\"\n[render]\n{render}\n");
        let ssr = |render: &str| parse(&game(render)).unwrap().unwrap().render.is_some_and(|g| g.raster.ssr);
        assert!(ssr("taa = {}\nssr = {}"));
        assert!(!ssr("taa = {}"), "not asked, not there");
        let refused = |render: &str| parse(&game(render)).unwrap_err().to_string();
        assert!(
            refused("ssr = {}").contains("`render.ssr` traces reflections in the picture"),
            "{}",
            refused("ssr = {}")
        );
        assert!(refused("taa = {}\nssr = { steps = 8 }").contains("render.ssr.steps"));
    }

    #[test]
    fn temporal_anti_aliasing_is_a_strength_for_a_game_that_draws_meshes() {
        let game = |render: &str| format!("scene = \"a\"\nspace = \"3d\"\n[render]\n{render}\n");
        let read = |render: &str| parse(&game(render)).unwrap().unwrap();
        assert_eq!(read("taa = {}").taa, Some(1.0), "as steady as it gets");
        assert_eq!(read("taa = { strength = 0.5 }").taa, Some(0.5));
        assert_eq!(read("ao = {}").taa, None, "not asked, not there");
        let passes = "targets = { hdr = { format = \"rgba16f\" }, depth = { format = \"depth\" } }\npasses = [{ name = \"world\", draw = \"meshes\", into = \"hdr\", depth = \"depth\" }, { name = \"tone\", effect = \"aces\", read = [\"hdr\"] }]";
        assert_eq!(read(&format!("taa = {{}}\n{passes}")).taa, Some(1.0), "with a game's own passes too");
        let refused = |render: &str| parse(&game(render)).unwrap_err().to_string();
        for (render, said) in [
            ("taa = { strength = 1.5 }", "`render.taa.strength` is 1.5, but it is how much"),
            ("taa = { places = 8 }", "render.taa.places"),
            ("taa = 1", "render.taa"),
            ("taa = {}\npasses = [{ name = \"ui\", draw = \"layers\" }]", "none of this game's `passes` has"),
            (
                &format!("taa = {{}}\n{}", passes.replace("hdr = {", "taa_steady = {}, hdr = {")),
                "`render.taa` does not run",
            ),
        ] {
            assert!(refused(render).contains(said), "{render}: {}", refused(render));
        }
        let flat = parse("scene = \"a\"\n[render]\ntaa = {}\n").unwrap_err().to_string();
        assert!(flat.contains("`render.taa` steadies a 3D game's meshes, and this game is 2D"), "{flat}");
    }

    #[test]
    fn an_outline_pass_rings_a_range_of_layers_with_the_author_s_colours_and_widths() {
        let text = "scene = \"a\"\n[render]\npasses = [\n{ name = \"floor\", draw = \"layers\", to = 9 },\n{ name = \"rings\", draw = \"outline\", from = 10, to = 19 },\n{ name = \"world\", draw = \"layers\", from = 10 },\n]\n";
        let graph = parse(text).unwrap().unwrap().render.unwrap();
        let ring = frost_gfx::graph::Ring::default();
        assert_eq!(
            graph.passes[1].work,
            Work::Outline { from: 10, to: 19, ring, threshold: 0.55, strength: 1.0 },
            "the defaults: a 2.5-point ink line, #14151c, in a white rim of 4"
        );
        let own = text.replace(
            "to = 19 }",
            "to = 19, ink = 0x000000, rim = 0xffee00, widths = [1, 2], threshold = 0.3, strength = 0 }",
        );
        let Work::Outline { ring, threshold, strength, .. } =
            parse(&own).unwrap().unwrap().render.unwrap().passes[1].work
        else {
            panic!("an outline");
        };
        assert_eq!(
            (ring.ink, ring.rim, ring.widths, threshold, strength),
            (0, 0xffee00, [1.0, 2.0], 0.3, 0.0)
        );
        let refused = |from: &str, to: &str| parse(&text.replace(from, to)).unwrap_err().to_string();
        for (from, to, says) in [
            ("to = 19 }", "to = 19, widths = [3] }", "`render.passes[1].widths`"),
            ("to = 19 }", "to = 19, widths = [3, 20] }", "at most 16"),
            ("to = 19 }", "to = 19, threshold = 0.95 }", "under 0.9"),
            ("to = 19 }", "to = 19, read = [\"x\"] }", "`render.passes[1].read` is for an effect"),
            ("to = 9 }", "to = 9, ink = 0 }", "`render.passes[0].ink` is for a pass that draws an outline"),
        ] {
            assert!(refused(from, to).contains(says), "{to}: {}", refused(from, to));
        }
    }

    #[test]
    fn a_pass_draws_meshes_tested_against_a_depth_target() {
        let text = "scene = \"a\"\n[render]\ntargets = { depth = { format = \"depth\" } }\npasses = [\n{ name = \"world\", draw = \"meshes\", depth = \"depth\" },\n{ name = \"ui\", draw = \"layers\" },\n]\n";
        let graph = parse(text).unwrap().unwrap().render.unwrap();
        assert_eq!((graph.targets[0].format, graph.passes[0].work.clone()), (Format::Depth, Work::Meshes));
        assert_eq!(graph.passes[0].depth.as_deref(), Some("depth"));
        let refused = parse(&text.replace("depth = \"depth\" }", "depth = \"depth\", to = 3 }")).unwrap_err();
        assert!(
            refused.to_string().contains("`render.passes[0].to` is not for a pass that draws meshes"),
            "{refused}"
        );
    }

    #[test]
    fn an_effect_reads_distance_which_no_target_is_after_meshes_and_last() {
        let text = "scene = \"a\"\nspace = \"3d\"\n[render]\ntaa = {}\nao = {}\ntargets = { light = {}, depth = { format = \"depth\" } }\neffects = { lens = { file = \"lens.wgsl\", reads = 2 } }\npasses = [\n{ name = \"world\", draw = \"meshes\", into = \"light\", depth = \"depth\" },\n{ name = \"lens\", effect = \"lens\", read = [\"light\", \"distance\"] },\n]\n";
        let graph = parse(text).unwrap().unwrap().render.unwrap();
        assert_eq!(graph.passes[1].read, ["light", "distance"]);
        let refused = |from: &str, to: &str| parse(&text.replace(from, to)).unwrap_err().to_string();
        let first = refused("[\"light\", \"distance\"]", "[\"distance\", \"light\"]");
        assert!(first.starts_with("E0408 line 10: `render.passes[1]` does not run: pass `lens` reads `distance` before another target"), "{first}");
    }

    #[test]
    fn materials_alone_keep_the_implicit_passes_and_name_their_functions_files() {
        let text = "scene = \"a\"\nspace = \"3d\"\n[render]\nmaterials = { road = { vertex = \"road.wgsl\" }, sea = { fragment = \"sea.wgsl\", vertex = \"s.wgsl\" }, toon = { light = \"toon.wgsl\" } }\n";
        let graph = parse(text).unwrap().unwrap().render.unwrap();
        assert!(graph.passes.is_empty(), "the painter gives it the implicit passes");
        let names: Vec<(&str, [Option<&str>; 3])> = graph
            .materials
            .iter()
            .map(|m| (m.name.as_str(), m.stages().map(|stage| stage.as_ref().map(|s| s.file.as_str()))))
            .collect();
        let named = [
            ("road", [Some("road.wgsl"), None, None]),
            ("sea", [Some("s.wgsl"), Some("sea.wgsl"), None]),
            ("toon", [None, None, Some("toon.wgsl")]),
        ];
        assert_eq!(names, named);
        let none = parse(&text.replace("{ vertex = \"road.wgsl\" }", "{}")).unwrap_err().to_string();
        assert!(none.contains("`render.materials.road` has no `vertex`, `fragment` or `light`"), "{none}");
        let other =
            parse(&text.replace("{ vertex = \"road.wgsl\" }", "{ pixel = \"x\" }")).unwrap_err().to_string();
        assert!(other.contains("render.materials.road.pixel"), "{other}");
        // How far a `vertex` moves a point: a number above 0, of a material that has one.
        let reach = |of: &str| parse(&text.replace("{ vertex = \"road.wgsl\" }", of)).map(|p| p.unwrap());
        let said = reach("{ vertex = \"road.wgsl\", reach = 0.5 }").unwrap().render.unwrap();
        assert_eq!(said.materials.iter().map(|m| m.reach).collect::<Vec<_>>(), [0.5, 0.0, 0.0]);
        for wrong in ["{ vertex = \"road.wgsl\", reach = 0 }", "{ fragment = \"road.wgsl\", reach = 2 }"] {
            let refused = reach(wrong).unwrap_err().to_string();
            assert!(refused.contains("`render.materials.road.reach` is how many metres"), "{refused}");
        }
        let many: Vec<String> = (0..9).map(|at| format!("m{at} = {{ vertex = \"m.wgsl\" }}")).collect();
        let text = format!("scene = \"a\"\n[render]\nmaterials = {{ {} }}\n", many.join(", "));
        let refused = parse(&text).unwrap_err().to_string();
        assert!(refused.contains("9 materials are declared, and a game has at most 8"), "{refused}");
    }

    #[test]
    fn a_game_s_effects_name_their_files_and_what_cannot_run_is_said_at_the_effect_s_line() {
        let text = "scene = \"a\"\n[render]\neffects = { lines = { file = \"lines.wgsl\" }, mix = { file = \"mix.wgsl\", reads = 2 } }\ntargets = { t = {} }\npasses = [{ name = \"w\", draw = \"layers\", into = \"t\" }, { name = \"show\", effect = \"lines\", read = [\"t\"] }]\n".to_owned();
        let graph = parse(&text).unwrap().unwrap().render.unwrap();
        let named: Vec<(&str, usize, &str)> =
            graph.effects.iter().map(|e| (e.name.as_str(), e.reads, e.stage.file.as_str())).collect();
        assert_eq!(named, [("lines", 1, "lines.wgsl"), ("mix", 2, "mix.wgsl")]);
        let three = parse(&text.replace("reads = 2", "reads = 3")).unwrap_err().to_string();
        assert!(three.contains("render.effects.mix.reads") && three.contains("from 1 to 2"), "{three}");
        let clash = parse(&text.replace("mix = {", "blur = {")).unwrap_err().to_string();
        assert!(clash.contains("render.effects.blur") && clash.contains("line 3"), "{clash}");
        let none = parse(&text.replace("{ file = \"lines.wgsl\" }", "{}")).unwrap_err().to_string();
        assert!(none.contains("`render.effects.lines` has no `file`"), "{none}");
        // Its own pictures, two at most, as a material's.
        let lut =
            text.replace("{ file = \"lines.wgsl\" }", "{ file = \"lines.wgsl\", pictures = [\"lut.png\"] }");
        let graph = parse(&lut).unwrap().unwrap().render.unwrap();
        assert_eq!(graph.effects[0].pictures, ["lut.png"]);
        assert!(graph.effects[1].pictures.is_empty());
        let three = parse(&lut.replace("[\"lut.png\"]", "[\"a.png\", \"b.png\", \"c.png\"]"))
            .unwrap_err()
            .to_string();
        assert!(
            three.contains("render.effects.lines.pictures") && three.contains("an effect reads 2 at most"),
            "{three}"
        );
    }

    #[test]
    fn a_graph_that_cannot_run_is_refused_with_the_line_of_its_pass() {
        let with = |passes: &str| {
            format!("scene = \"a\"\n[render]\ntargets = {{ scene = {{}} }}\npasses = [\n{passes}\n]\n")
        };
        let cases = [
            (with("{ name = \"a\", draw = \"layers\", into = \"scene\" },\n{ name = \"b\", effect = \"sparkle\", read = [\"scene\"] },"), "E0408 line 6: `render.passes[1]` does not run: pass `b` runs `sparkle`, which is not an effect: copy, bright, blur, add, panini, aces, ao, ao_blur, resample, glass_down, glass_up, taa."),
            (with("{ name = \"a\", effect = \"copy\", read = [\"scene\"] },"), "E0408 line 5: `render.passes[0]` does not run: pass `a` reads `scene`, which no pass before it writes."),
            (with("{ name = \"a\", draw = \"layers\", into = \"scene\" },"), "E0408 line 2: `render` does not run: no pass writes `frame`, so nothing would be seen."),
            (with("{ name = \"scene\", draw = \"layers\" },"), "E0408 line 5: `render.passes[0]` does not run: `scene` is named twice"),
            (with("{ name = \"a\", draw = \"lines\" },"), "E0408 line 5: `render.passes[0].draw` is \"lines\", but a pass draws \"layers\""),
            (with("{ name = \"a\", draw = \"layers\", effect = \"copy\" },"), "E0408 line 5: `render.passes[0]` needs either `draw = \"layers\"` or `effect = \"NAME\"`"),
            (with("{ name = \"a\", draw = \"layers\", from = 10, to = 2 },"), "E0408 line 5: `render.passes[0].from` is 10, above `to` (2)"),
            (with("{ name = \"a\", draw = \"layers\", threshold = 0.5 },"), "E0408 line 5: `render.passes[0].threshold` is for an effect"),
            (with("{ draw = \"layers\" },"), "E0408 line 5: `render.passes[0]` has no `name`"),
            (with("{ name = \"a\", draw = \"layers\", depth = \"scene\" },"), "E0408 line 5: `render.passes[0]` does not run: pass `a` names a depth target, which only a pass that draws meshes tests"),
            ("scene = \"a\"\n[render]\ntargets = { s = { size = \"frame/1\" } }\npasses = []\n".to_owned(), "E0408 line 3: `render.targets.s.size` is \"frame/1\", but must be \"frame\", \"frame/N\""),
            ("scene = \"a\"\n[render]\ntargets = { s = { format = \"rgb\" } }\npasses = []\n".to_owned(), "E0408 line 3: `render.targets.s.format` is \"rgb\""),
            ("scene = \"a\"\n[render]\n".to_owned(), "E0408 line 2: `render` has no `passes`"),
        ];
        for (text, says) in cases {
            let message = parse(&text).unwrap_err().to_string();
            assert!(message.starts_with(says), "{text:?} gave: {message}");
        }
    }
}

#[cfg(test)]
mod raster_tests {
    use crate::project::parse;
    #[test]
    fn mesh_quality_options_are_opt_in_and_available_without_explicit_passes() {
        let project = |render: &str| {
            parse(&format!("space = \"3d\"\nscene = \"scene.toml\"\n[render]\n{render}")).unwrap().unwrap()
        };
        assert_eq!(project("msaa = 1").render.unwrap().raster, frost_gfx::Raster::default());
        assert_eq!(
            project("msaa = 4\ncull = true\nsamplers = true").render.unwrap().raster,
            frost_gfx::Raster {
                samples: 4,
                cull: true,
                samplers: true,
                sky: 0,
                shadows: true,
                ..Default::default()
            }
        );
        for invalid in ["msaa = 2", "msaa = 8", "cull = 1", "samplers = \"yes\""] {
            assert!(parse(&format!("scene = \"scene.toml\"\n[render]\n{invalid}")).is_err());
        }
        // A pictured sky's size is a raster setting too, and alone keeps the implicit passes.
        let sized = project("sky = { size = 256 }").render.unwrap();
        assert_eq!((sized.raster.sky, sized.passes.len()), (256, 0));
        for invalid in ["sky = { size = 32 }", "sky = { size = 4096 }", "sky = { side = 256 }", "sky = 256"] {
            assert!(parse(&format!("scene = \"scene.toml\"\n[render]\n{invalid}")).is_err(), "{invalid}");
        }
    }
}
