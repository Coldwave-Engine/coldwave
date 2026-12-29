//! Component declarations and renderer construction.
use super::*;
use frost_core::{Range, Schema, Space, Value, WorldError};
impl Renderer {
    /// Declares the `Transform`, `Rect`, `Sprite`, `Text`, `Tilemap`, `Camera`, `Screen`
    /// `Opacity` and `Rotation` components on `world`. Call
    /// it before loading a scene that uses them. Fails if a name is already declared.
    pub fn new(world: &mut World) -> Result<Self, WorldError> {
        Self::with(world, true)
    }

    /// As [`Renderer::new`], and `Font` is declared only when `fonts` is true: a game
    /// that writes every text in the built-in font has no use for the component.
    pub fn with(world: &mut World, fonts: bool) -> Result<Self, WorldError> {
        Self::in_space(world, fonts, Space::Two)
    }

    /// As [`Renderer::with`], for a game in `space`. In 3D the game's own `Transform`
    /// (declared by whoever loads it, from [`Space::transform`]) is found, not declared,
    /// and the 2D `Rotation` and `Scale` are not declared: a 3D Transform turns and scales.
    /// Until 3D is drawn, a 3D game is drawn as 2D from its `x` and `y`.
    pub fn in_space(world: &mut World, fonts: bool, space: Space) -> Result<Self, WorldError> {
        let transform = match world.component("Transform").filter(|_| space == Space::Three) {
            Some(found) => found,
            None => world.declare(space.transform())?,
        };
        let rect = world.declare(
            Schema::new("Rect")
                .field("w", Value::F32(1.0))
                .field("h", Value::F32(1.0))
                .color("color", 0xffffff)
                .field("layer", Value::I32(0))
                // Its fill's own alpha: see-through without fading what is under it.
                .field("alpha", Value::F32(1.0))
                .range("alpha", Range { min: 0.0, max: 1.0, step: None })
                .added("alpha"),
        )?;
        let sprite = world.declare(
            Schema::new("Sprite")
                .field("image", Value::Str(String::new()))
                .field("frame", Value::Str(String::new()))
                .field("w", Value::F32(0.0))
                .field("h", Value::F32(0.0))
                .field("src_x", Value::I32(0))
                .field("src_y", Value::I32(0))
                .field("src_w", Value::I32(0))
                .field("src_h", Value::I32(0))
                .color("tint", 0xffffff)
                .field("flip_x", Value::Bool(false))
                .field("flip_y", Value::Bool(false))
                .field("layer", Value::I32(0))
                .field("cover", Value::Bool(false))
                .added("frame")
                .added("cover"),
        )?;
        let text = world.declare(
            Schema::new("Text")
                .field("text", Value::Str(String::new()))
                .field("size", Value::I32(1))
                .color("color", 0xffffff)
                .field("align", Value::F32(0.5))
                .field("layer", Value::I32(0))
                .field("source", Value::Str(String::new()))
                .words("source", &["", "fps", "error"])
                .added("source"),
        )?;
        let tilemap = world.declare(
            Schema::new("Tilemap")
                .field("image", Value::Str(String::new()))
                .field("tile", Value::I32(16))
                .field("tile_h", Value::I32(0))
                .field("legend", Value::Str(String::new()))
                .field("rows", Value::Str(String::new()))
                .field("layer", Value::I32(0))
                .field("turns", Value::Str(String::new()))
                .added("turns")
                .field("clips", Value::Str(String::new()))
                .added("clips"),
        )?;
        // A 3D game's Camera is a lens; a 2D game's zooms.
        let camera = match space {
            Space::Three => world.declare(meshes::camera())?,
            Space::Two => world.declare(Schema::new("Camera").field("zoom", Value::F32(1.0)))?,
        };
        let pass = passes::declare(world)?;
        let solid = match space {
            // None in a program without 3D, which refuses a 3D game before it gets here.
            Space::Three => match frost_gfx::Three::new() {
                Some(three) => Some(meshes::Components::declare(world, camera, three)?),
                None => None,
            },
            Space::Two => None,
        };
        let screen = world.declare(Schema::new("Screen"))?;
        let opacity = world.declare(
            Schema::new("Opacity")
                .field("alpha", Value::F32(1.0))
                .range("alpha", Range { min: 0.0, max: 1.0, step: None }),
        )?;
        let tint = world.declare(Schema::new("Tint").color("color", 0xffffff))?;
        let flat = space == Space::Two;
        let rotation = match flat {
            true => Some(
                world.declare(
                    Schema::new("Rotation")
                        .field("angle", Value::F32(0.0))
                        .range("angle", Range { min: 0.0, max: 360.0, step: None }),
                )?,
            ),
            false => None,
        };
        let shadow = world.declare(
            Schema::new("Shadow")
                .color("color", 0x000000)
                .field("x", Value::F32(2.0))
                .field("y", Value::F32(-2.0))
                .field("blur", Value::F32(0.0))
                .added("blur"),
        )?;
        // A 3D game's meshes declared it; a text's is the same part.
        let outline = match world.component("Outline") {
            Some(found) => found,
            None => world.declare(outline())?,
        };
        #[cfg(not(feature = "fonts"))]
        let _ = outline;
        let pivot =
            world.declare(Schema::new("Pivot").field("x", Value::F32(0.0)).field("y", Value::F32(0.0)))?;
        let blend = world.declare(Schema::new("Blend").field("add", Value::F32(1.0)))?;
        let slice = world.declare(
            Schema::new("Slice")
                .field("left", Value::I32(0))
                .field("right", Value::I32(0))
                .field("top", Value::I32(0))
                .field("bottom", Value::I32(0)),
        )?;
        let y_sort = world.declare(Schema::new("YSort").field("foot", Value::F32(0.0)))?;
        let mask = world.declare(Schema::new("Mask"))?;
        let ordered = world
            .declare(Schema::new("Order").field("at", Value::I32(0)).field("group", Value::Bool(false)))?;
        // Every game knows both; a program without `order` draws them as if absent.
        #[cfg(not(feature = "order"))]
        let _ = (mask, ordered);
        let scale = match flat {
            true => Some(
                world
                    .declare(Schema::new("Scale").field("x", Value::F32(1.0)).field("y", Value::F32(1.0)))?,
            ),
            false => None,
        };
        let shape = world.declare(
            Schema::new("Shape")
                .field("kind", Value::Str("ring".to_owned()))
                .words("kind", &["ring", "disc", "line"])
                .field("w", Value::F32(1.0))
                .field("h", Value::F32(1.0))
                .field("width", Value::F32(1.0))
                .field("from", Value::F32(0.0))
                .field("to", Value::F32(360.0))
                .field("dash", Value::F32(0.0))
                .color("color", 0xffffff)
                .field("layer", Value::I32(0)),
        )?;
        let boxes = boxes::Ids::declare(world)?;
        let repeat = world.declare(Schema::new("Repeat"))?;
        let font = match fonts {
            true => Some(world.declare(Schema::new("Font").field("style", Value::Str(String::new())))?),
            false => None,
        };
        let wrap = world.declare(
            Schema::new("Wrap")
                .field("w", Value::F32(0.0))
                .field("ellipsis", Value::Bool(false))
                .added("ellipsis"),
        )?;
        // Last, so every part before it keeps its id.
        let skin = world.declare(crate::skin2d::schema())?;
        let built_in = Picture {
            width: font::ATLAS.0,
            height: font::ATLAS.1,
            pixels: font::atlas(),
            filter: Filter::Nearest,
            fixed: true,
            levels: Vec::new(),
            model: false,
            texels: frost_gfx::Texels::Rgba8,
            alpha: Vec::new(),
            cooked: None,
        };
        Ok(Self {
            transform,
            rect,
            sprite,
            text,
            tilemap,
            camera,
            screen,
            opacity,
            tint,
            rotation,
            shadow,
            #[cfg(feature = "fonts")]
            outline,
            pivot,
            blend,
            slice,
            y_sort,
            #[cfg(feature = "order")]
            ordered,
            #[cfg(feature = "order")]
            ranks: Default::default(),
            #[cfg(feature = "order")]
            mask,
            #[cfg(feature = "masks")]
            masked: Default::default(),
            #[cfg(feature = "lights2d")]
            lit: Default::default(),
            scale,
            shape,
            boxes,
            repeat,
            font,
            wrap,
            broken: String::new(),
            ui_fit: 0,
            #[cfg(feature = "fonts")]
            faces: Default::default(),
            stale: Vec::new(),
            gone: Vec::new(),
            sorted: Vec::new(),
            order: Default::default(),
            images_of: ((u64::MAX, 0), Vec::new()),
            frames: frames::Frames::default(),
            quarters: Vec::new(),
            tiles_from: 0,
            quads: Vec::new(),
            notice: None,
            layers: Vec::new(),
            clips: Vec::new(),
            clip_rects: Vec::new(),
            solid,
            atmosphere: Box::default(),
            pass,
            passes: Vec::new(),
            meshes: Vec::new(),
            grounds: Vec::new(),
            target_tall: 0,
            pixels: 0.0,
            glass_blur: 0.0,
            on_device: Vec::new(),
            handed: Vec::new(),
            kept_of: Vec::new(),
            wants: Default::default(),
            held: built::Held::default(),
            posing: posed::Posing::default(),
            lods: lods::Lods::default(),
            placed: Vec::new(),
            tinted: tinted::Tinted::default(),
            casting: casting::Casting::default(),
            places: crate::placed::Cache::default(),
            inherited: crate::lineage::Cached::default(),
            drawn_clip: None,
            player: frost_core::PlayerId(0),
            looking: None,
            built: (None, Vec::new()),
            filling: false,
            #[cfg(feature = "pixel")]
            pixel: false,
            draws: Vec::new(),
            view_model: Default::default(),
            specks: 0,
            materials: Vec::new(),
            moves: Vec::new(),
            worn: Default::default(),
            own_names: Vec::new(),
            sprites: Default::default(),
            skins: crate::skin2d::Skins::new(skin),
            pictures: vec![built_in],
            named: HashMap::new(),
            flipbooks: HashMap::new(),
            #[cfg(feature = "specks")]
            looks: specks::Looks::default(),
            filter: Filter::default(),
            uploaded: Vec::new(),
            rate: 60,
            clock: 0.0,
            error: String::new(),
            lines: tilemap::Lines::default(),
            turned: tilemap::Lines::default(),
            kinds: tilemap::Kinds::default(),
            #[cfg(feature = "terrain")]
            terrains: Vec::new(),
            #[cfg(feature = "terrain")]
            picked: picked::Kept::default(),
        })
    }
}
/// The `Outline` part: a line round a thing in one colour, `width` units wide. Round a
/// 3D thing's meshes (`frost_gfx`'s `outlines.rs`), and round the letters of a `Text`
/// in a style kept as distance fields.
pub(crate) fn outline() -> Schema {
    Schema::new("Outline").color("color", 0x000000).field("width", Value::F32(2.0))
}
