//! 2D lights (the `lights2d` feature): a 2D game whose scenes give a thing a `Light` has it
//! declared, its graph lit (`Graph::lit`: each pipeline of quads with the lit quads'
//! beside it) and its layers' names on the light's `from` and `to`. Scripts are not read to
//! decide it, as for the physics: a game whose scripts alone make lights gives one in a
//! scene (`Light = { energy = 0 }`). `Occluder` likewise, in such a game whose scenes give
//! a thing one (the `shadows2d` feature, which a player has only for such a game: in any
//! other nothing can cast a shadow). A game with none has none of this.

use frost_core::{World, WorldError};

use super::{graph::Drawing, Painter};
use crate::project::Project;

impl Painter {
    /// Declares `Light` in a 2D `world` and draws with a lit graph, as a game loads whose
    /// scenes `named` give a thing one, the project's layers named on its `from` and `to`.
    pub(crate) fn light(
        &mut self,
        world: &mut World,
        named: &[String],
        project: &Project,
    ) -> Result<(), WorldError> {
        let layers = &project.layers;
        if project.space != frost_core::Space::Two
            || !named.iter().any(|scene| crate::parts::has_key(scene, "Light"))
        {
            return Ok(());
        }
        self.renderer.declare_lights(world)?;
        #[cfg(feature = "shadows2d")]
        if named.iter().any(|scene| crate::parts::has_key(scene, "Occluder")) {
            self.renderer.declare_occluders(world)?;
        }
        if let Some(light) = world.component("Light") {
            for field in ["from", "to"] {
                world.name_values(light, field, layers);
            }
        }
        self.drawing.light(true);
        self.renderer.set_passes(self.drawing.graph.passes.iter().map(|pass| pass.name.clone()).collect());
        Ok(())
    }
}

impl Drawing {
    /// Draws with the lit quads beside every pipeline of quads ([`frost_gfx::graph::Graph::lit`]), when `lit`.
    pub(crate) fn light(&mut self, lit: bool) {
        if !lit {
            return;
        }
        self.lit = true;
        self.graph = self.graph.clone().lit();
        self.ready = false;
        #[cfg(feature = "protocol")]
        if let Ok(compiled) = self.drawn().compile() {
            self.compiled = compiled;
        }
    }
}

#[cfg(feature = "protocol")]
impl crate::Session {
    /// Whether the game has 2D lights (a scene gives a thing a `Light`): a player for a game
    /// with none is built without the lit quads.
    pub fn lit(&self) -> bool {
        !self.three() && self.game.world.component("Light").is_some()
    }

    /// Whether the game has 2D shadows: a lit game whose scenes give a thing an `Occluder`,
    /// declared only then, so in any other no script can make one and no light casts a
    /// shadow. A player for a game with none is built without them.
    pub fn shadowed(&self) -> bool {
        self.lit() && self.game.world.component("Occluder").is_some()
    }
}

/// What `frost check` says of a scene's 2D lights (`world`, the scene in `file`): a light
/// that lights no layer the scene draws on (`W1210`), lit layers no ambient light reaches,
/// which are black wherever no lamp reaches (`W1211`, with the line to add), a kind of
/// light a 2D game has not (`W1212`), more lights than a picture draws with (`W1213`), and a
/// thing under a `Mask` on a lit layer, which a mask's cut draws unlit (`W1214`).
#[cfg(feature = "protocol")]
pub(crate) fn warnings(world: &World, file: &std::path::Path) -> Vec<(std::path::PathBuf, String)> {
    // A 3D game's `Light` has no layers: these are a 2D game's.
    let Some(light) =
        world.component("Light").filter(|light| world.schema(*light).field_index("from").is_some())
    else {
        return Vec::new();
    };
    let shown = frost_platform::slashed(file);
    let (kinds, froms, tos) = (
        world.column_str(light, "kind").unwrap_or_default(),
        world.column_i32(light, "from").unwrap_or_default(),
        world.column_i32(light, "to").unwrap_or_default(),
    );
    // The layers the scene draws on, in the world (not on the screen).
    let screen = world.component("Screen");
    let (mut drawn, mut masked) = (Vec::new(), Vec::new());
    for name in ["Rect", "Sprite", "Text", "Tilemap", "Shape"] {
        let Some(component) = world.component(name) else { continue };
        let layers = world.column_i32(component, "layer").unwrap_or_default();
        for (row, entity) in world.entities(component).enumerate() {
            if screen.and_then(|screen| world.row(entity, screen)).is_none() {
                let layer = layers.get(row).copied().unwrap_or(0);
                drawn.push(layer);
                if under_mask(world, entity) {
                    masked.push((entity, layer));
                }
            }
        }
    }
    let mut found = Vec::new();
    let mut ambient = Vec::new();
    for (row, entity) in world.entities(light).enumerate() {
        let who = world.name_of(entity).map_or_else(|| "a light".to_owned(), |name| format!("`{name}`"));
        let (from, to) = (froms[row], tos[row]);
        let layers = if (from, to) == (i32::MIN, i32::MAX) {
            "every layer".to_owned()
        } else {
            format!("layers {from} to {to}")
        };
        match kinds[row].as_str() {
            "ambient" => ambient.push((from, to)),
            "point" | "spot" => {}
            other => found.push(format!(
                "W1212 {shown}: {who} is a `{other}` light, which a 2D game has not: it lights nothing. A 2D light is a `point`, a `spot` (along its thing's `Rotation`) or `ambient`."
            )),
        }
        if !drawn.iter().any(|layer| (from..=to).contains(layer)) {
            found.push(format!(
                "W1210 {shown}: {who} lights {layers}, where nothing of the scene is drawn: it lights nothing. Give it the layers its things are on (`from`, `to`)."
            ));
        }
    }
    let lit: Vec<i32> = drawn
        .iter()
        .copied()
        .filter(|layer| froms.iter().zip(tos).any(|(from, to)| (*from..=*to).contains(layer)))
        .collect();
    if let Some(dark) = lit.iter().find(|layer| !ambient.iter().any(|(from, to)| (from..=to).contains(layer)))
    {
        found.push(format!(
            "W1211 {shown}: layer {dark} is lit and no ambient light reaches it, so it is black wherever no lamp reaches. If that is not meant, add a thing with `Light = {{ kind = \"ambient\", color = 0x404858 }}` (its `from` and `to` the lit layers)."
        ));
    }
    if let Some((entity, layer)) = masked.iter().find(|(_, layer)| lit.contains(layer)) {
        let who = world.name_of(*entity).map_or_else(|| "a thing".to_owned(), |name| format!("`{name}`"));
        found.push(format!(
            "W1214 {shown}: {who} is under a `Mask` on lit layer {layer}, and what a mask cuts is drawn unlit. Put the mask's things on a layer no light names, or light them without a mask."
        ));
    }
    found.extend(shadow_warnings(world, &shown));
    let count = world.len(light);
    if count > frost_gfx::lit2d::LIGHTS2D {
        found.push(format!(
            "W1213 {shown}: the scene has {count} lights; a picture is drawn with the {} that give the view the most light, the last faded as the next nears them. More in view at once are left out (the profiler counts `lights2d.left_out`).",
            frost_gfx::lit2d::LIGHTS2D
        ));
    }
    found.into_iter().map(|message| (file.to_owned(), message)).collect()
}

/// What `frost check` says of a scene's shadows: more shadowed lights or occluder edges
/// than a picture casts with (`W1215`), and an `Occluder` with nothing to take a shape from
/// (`W1216`).
#[cfg(feature = "protocol")]
fn shadow_warnings(world: &World, shown: &str) -> Vec<String> {
    use frost_gfx::lit2d::shadows::{EDGES2D, SHADOWED2D};
    let mut found = Vec::new();
    let (shadowed, edges) = frost_render::Renderer::shadows_counted(world);
    if shadowed > SHADOWED2D {
        found.push(format!(
            "W1215 {shown}: {shadowed} lights cast shadows; a picture draws the shadows of the {SHADOWED2D} that give the view the most light, and the rest light without (the profiler counts `lights2d.unshadowed`)."
        ));
    }
    if edges > EDGES2D {
        found.push(format!(
            "W1215 {shown}: the occluders have up to {edges} edges; a picture's shadowed lights take the {EDGES2D} nearest them, and the rest cast nothing (the profiler counts `lights2d.edges_left_out`). A map's solid tiles in long runs, or fewer occluders, cast with fewer."
        ));
    }
    let Some(occluder) = world.component("Occluder") else { return found };
    let shapes = world.column_str(occluder, "shape").unwrap_or_default();
    let has = |entity, names: &[&str]| {
        names.iter().any(|name| world.component(name).is_some_and(|c| world.row(entity, c).is_some()))
    };
    for (row, entity) in world.entities(occluder).enumerate() {
        let colliders = has(entity, &["Collider", "TileCollider"]);
        let drawn = has(entity, &["Sprite", "Rect", "Tilemap"]);
        let shape = shapes.get(row).map_or("auto", String::as_str);
        let none = match shape {
            "collider" => !colliders,
            _ => !colliders && !drawn,
        };
        if none {
            let who = world.name_of(entity).map_or_else(|| "a thing".to_owned(), |name| format!("`{name}`"));
            found.push(format!(
                "W1216 {shown}: {who} has an `Occluder` (shape \"{shape}\") and nothing to take its shape from, so it casts no shadow. Give it a `Collider`, a `Sprite`, a `Rect` or a `Tilemap`."
            ));
        }
    }
    found
}

/// Whether `entity` is under a thing with a `Mask` (`Parent`, up to 32 deep, as a load allows).
#[cfg(feature = "protocol")]
fn under_mask(world: &World, entity: frost_core::Entity) -> bool {
    let (Some(mask), Some(parent)) = (world.component("Mask"), world.component("Parent")) else {
        return false;
    };
    let ofs = world.column_str(parent, "of").unwrap_or_default();
    let mut at = entity;
    for _ in 0..32 {
        let Some(row) = world.row(at, parent) else { return false };
        let Some(up) = ofs.get(row).and_then(|name| world.named(name)) else { return false };
        if world.row(up, mask).is_some() {
            return true;
        }
        at = up;
    }
    false
}

/// The name of the normal map of the picture `name` (2D normal maps): the picture beside it
/// named `_n`, a PNG (`art/brick.png` and `art/brick_n.png`, `art/wall.jpg` and
/// `art/wall_n.png`). None for an atlas, a KTX2 picture or a normal map itself.
#[cfg(feature = "normals2d")]
pub(crate) fn normal_name(name: &str) -> Option<String> {
    let (stem, kind) = name.rsplit_once('.')?;
    let picture = ["png", "jpg", "jpeg"].iter().any(|ending| kind.eq_ignore_ascii_case(ending));
    let own = stem.rsplit('/').next()?;
    (picture && !own.is_empty() && !own.ends_with("_n")).then(|| format!("{stem}_n.png"))
}

#[cfg(feature = "normals2d")]
impl Painter {
    /// Hands the renderer the normal map of the picture `name` (`folder` the game's), in a lit
    /// game when there is one ([`normal_name`]): its file, which is then one of the game's, taken
    /// or not (a normal map of another size than its picture is not, `W1217`).
    pub(crate) fn normal_of(
        &mut self,
        name: &str,
        folder: &std::path::Path,
        source: &crate::source::Source,
    ) -> Option<std::path::PathBuf> {
        if !self.drawing.lit {
            return None;
        }
        let file = folder.join(normal_name(name)?);
        let png = source.read_bytes(&file).ok()?;
        if let Ok((width, height, pixels)) = super::atlases::decoded(&png) {
            self.renderer.set_normal(name, width, height, pixels);
        }
        Some(file)
    }

    /// What `frost check` says of the normal maps of the pictures `images` (`folder` the game's):
    /// one of another size than its picture, which is not drawn (`W1217`), and one beside an
    /// atlas's sheet or packed as an atlas's frame, whose pages are lit flat (`W1218`).
    #[cfg(feature = "protocol")]
    pub(crate) fn normal_warnings(
        &self,
        images: &[String],
        folder: &std::path::Path,
        source: &crate::source::Source,
    ) -> Vec<(std::path::PathBuf, String)> {
        if !self.drawing.lit {
            return Vec::new();
        }
        let size = |file: &std::path::Path| {
            source.read_bytes(file).ok().and_then(|bytes| frost_assets::image::size(&bytes).ok())
        };
        let shown = |name: &str| frost_platform::slashed(std::path::Path::new(name));
        let mut found = Vec::new();
        for name in images {
            if super::atlases::is_atlas(name) {
                if let Some(said) = self.normal_in_atlas(name, folder, source) {
                    let message = format!(
                        "W1218 {}: {said}, and an atlas's pages are lit flat: a normal map is drawn with a picture, not with an atlas's frames, which are trimmed and turned as they pack. Draw these sprites from a picture with `NAME_n.png` beside it (a sheet as a picture, each frame its part, `src_x` to `src_h`).",
                        shown(name)
                    );
                    found.push((folder.join(name), message));
                }
                continue;
            }
            let Some(normal) = normal_name(name) else { continue };
            let (Some(theirs), Some(ours)) = (size(&folder.join(&normal)), size(&folder.join(name))) else {
                continue;
            };
            if theirs != ours {
                let message = format!(
                    "W1217 {}: the normal map of {} is {} by {} pixels and its picture {} by {}: it is not drawn, and the picture is lit flat. A normal map is its picture's very size.",
                    shown(&normal),
                    shown(name),
                    theirs.0,
                    theirs.1,
                    ours.0,
                    ours.1
                );
                found.push((folder.join(normal), message));
            }
        }
        found
    }

    /// What of the atlas `name` looks like a normal map: a frame `X_n` beside a frame `X` (a
    /// pattern took both), or a normal map beside its `sheet`.
    #[cfg(feature = "protocol")]
    fn normal_in_atlas(
        &self,
        name: &str,
        folder: &std::path::Path,
        source: &crate::source::Source,
    ) -> Option<String> {
        let frames = self.renderer.frame_names(name);
        let packed =
            frames.iter().find(|frame| frame.strip_suffix("_n").is_some_and(|of| frames.contains(&of)));
        if let Some(frame) = packed {
            return Some(format!(
                "it packs `{frame}`, which looks like the normal map of `{}`",
                &frame[..frame.len() - 2]
            ));
        }
        let file = folder.join(name);
        let text = source.read(&file).ok()?;
        let sheet = text
            .lines()
            .find_map(|line| {
                line.trim().strip_prefix("sheet")?.trim_start().strip_prefix('=').map(str::trim)
            })?
            .strip_prefix('"')?
            .split('"')
            .next()?
            .to_owned();
        let normal = normal_name(&sheet)?;
        let near = file.parent().unwrap_or(folder);
        source
            .read_bytes(&near.join(&normal))
            .is_ok()
            .then(|| format!("its sheet {sheet} has a normal map beside it, {normal}"))
    }
}

#[cfg(all(feature = "protocol", feature = "normals2d"))]
impl crate::Session {
    /// Whether the game has 2D normal maps: a lit game that loads a picture with a normal map
    /// of its size beside it. A player for a game with none is built without them.
    pub fn normaled(&self) -> bool {
        self.lit() && self.game.painter.renderer.normal_maps() > 0
    }
}

#[cfg(all(test, feature = "normals2d"))]
mod tests {
    #[test]
    fn a_pictures_normal_map_is_the_picture_beside_it_named_n() {
        let named = super::normal_name;
        assert_eq!(named("art/brick.png").as_deref(), Some("art/brick_n.png"));
        assert_eq!(named("wall.JPG").as_deref(), Some("wall_n.png"), "a JPEG's is a PNG");
        assert_eq!(named("../shared.v2/tiles.png").as_deref(), Some("../shared.v2/tiles_n.png"));
        for none in ["art/brick_n.png", "art/hero.atlas.toml", "sky.ktx2", "art/.png", "noending"] {
            assert_eq!(named(none), None, "{none}");
        }
    }
}
