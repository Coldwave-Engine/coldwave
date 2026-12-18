//! The world in three dimensions: what a 3D game's `Mesh`, `Camera`, `Light` and `Sky`
//! make of the frame graph's `meshes` and `sky` passes, the list of placed meshes, the
//! view, the lights and the sky.
//! Everything is worked out on the CPU, every place through its parents (the batch's
//! composed places, `placed.rs`), with `frost_core`'s matrices, so the list is the same bits on every
//! machine and in the browser.

use frost_core::{ComponentId, Entity, Place, Schema, Value, World, WorldError};
use frost_gfx::{Camera, Color, Gfx, GfxError, MeshData, MeshDraw, View3};

/// The 3D components a 3D game has: its `Camera` (declared with the 3D fields),
/// `Mesh`, `Light`, `Material` (a material's sixteen numbers) and `Sky`.
#[derive(Debug)]
pub(crate) struct Components {
    camera: ComponentId,
    pub(crate) mesh: ComponentId,
    pub(crate) light: ComponentId,
    material: ComponentId,
    pub(crate) sky: ComponentId,
    fog: ComponentId,
    pub(crate) ground: ComponentId,
    emission: ComponentId,
    outline: ComponentId,
    /// Whether the last list built had a thing with an `Outline`.
    outlining: std::cell::Cell<bool>,
    pub(crate) tints: ComponentId,
    /// `ViewModel`: what the camera holds, drawn over the world (`viewmodel.rs`).
    pub(crate) view_model: ComponentId,
    kept: std::cell::RefCell<kept::Kept>,
    inherited: std::cell::RefCell<crate::lineage::Cached>,
    /// The most cascades a sun's map is split into, 0 with `[render] shadows = false`.
    shadows: i32,
    /// How many point and spot lights a frame is lit by at most (`[render] lights`):
    /// [`frost_gfx::MOST_LIGHTS`] unless the game asks fewer.
    #[cfg(feature = "3d")]
    lights: usize,
    /// The game's baked light (`Renderer::set_baked`), read in place of the light that is
    /// everywhere.
    #[cfg(feature = "baked")]
    pub(crate) baked: Option<std::sync::Arc<frost_gfx::Baked>>,
    /// Held only by a program that draws 3D: without it none of this is made, and nothing
    /// reached only through it is in the program ([`frost_gfx::Three`]).
    _three: frost_gfx::Three,
}

/// The fields of `Material` that hold its numbers: the first eight handed to its functions
/// (`p`), the next eight read by `more()`.
const NUMBERS: [&str; 16] =
    ["p0", "p1", "p2", "p3", "p4", "p5", "p6", "p7", "p8", "p9", "p10", "p11", "p12", "p13", "p14", "p15"];

pub(crate) const DECLARED: &str = "meshes::Components declared this field with this type";

/// How a model's part is painted: its pictures, by the names they were given with
/// [`crate::Renderer::set_model_picture`], and the numbers they are read by.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// The base colour picture.
    pub base: Option<String>,
    /// The normal picture.
    pub normal: Option<String>,
    /// Roughness (green) and metal (blue).
    pub surface: Option<String>,
    /// Occlusion (red): the surface picture again when a model packs the three in one.
    pub occlusion: Option<String>,
    /// The glow picture.
    pub glow: Option<String>,
    /// Metal, roughness, the normal picture's strength, and the occlusion's.
    pub factors: [f32; 4],
    /// The glow's colour in linear light, and the alpha under which nothing is drawn.
    pub glow_factor: [f32; 4],
    /// The texture transform every picture is read through: offset x and y, rotation in
    /// radians, scale x and y.
    pub uv: [f32; 5],
    /// Its back faces are lit as its front ones.
    pub double_sided: bool,
    /// Base, normal, surface, glow and occlusion sampling, in that order.
    pub samplers: [frost_gfx::Sampler; 5],
    /// See-through by its alpha: drawn after every part that is not, the farthest first.
    pub blend: bool,
    /// The model's material it is painted with: its place among the file's materials and
    /// its name, which `Tints.list` names it by. None for a part with none.
    pub material: Option<(u32, String)>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            base: None,
            normal: None,
            surface: None,
            occlusion: None,
            glow: None,
            factors: [0.0, 1.0, 1.0, 0.0],
            glow_factor: [0.0; 4],
            uv: [0.0, 0.0, 0.0, 1.0, 1.0],
            double_sided: false,
            samplers: [frost_gfx::Sampler::default(); 5],
            blend: false,
            material: None,
        }
    }
}

/// A place a 3D game is looked at from in place of its `Camera`: what an editor that
/// looks around a game draws and picks through ([`crate::Renderer::look_from`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    /// Where it is, in the world.
    pub at: [f64; 3],
    /// How it is turned, a quaternion one long: it looks along its own -z, its up its +y.
    pub turn: [f64; 4],
    /// Degrees from the bottom of the picture to its top; None: the game camera's.
    pub fov: Option<f32>,
    /// The near plane's distance; None: the game camera's.
    pub near: Option<f32>,
    /// The far plane's, 0 for none; None: the game camera's.
    pub far: Option<f32>,
    /// With no perspective: how much of the world the picture shows from its bottom to
    /// its top, in world units, in place of `fov`. With no far plane it sees
    /// 10,000 units past its near one.
    pub ortho: Option<f32>,
}

use lens::flat_lens;

/// One picture layer of a ground, as [`crate::Renderer::set_ground`] takes it.
#[derive(Clone, Debug, PartialEq)]
pub struct GroundLayer {
    /// Metres its picture spans before it repeats.
    pub tile: f32,
    /// Whether its rule is by steepness (`1 - normal.y`) rather than height.
    pub by_slope: bool,
    /// Where it begins to cover, and where it covers all.
    pub from: f32,
    /// See `from`.
    pub to: f32,
    /// Its picture's size, and its levels: level 0 first, each after half the one before.
    pub width: u32,
    /// See `width`.
    pub height: u32,
    /// See `width`.
    pub levels: Vec<Vec<u8>>,
}

/// By a model's name: its first part among the meshes on the device and how many it has;
/// and the ground kept by that name, cut into tiles.
pub(crate) type Found<'a> =
    (&'a dyn Fn(&str) -> Option<(u32, u32)>, &'a dyn Fn(&str) -> Option<&'a crate::grounds::Tiled>);

/// A model's parts: each a mesh, and how it is painted.
pub type Parts = Vec<(MeshData, Look)>;

/// The 3D `Camera`: the 2D one's `zoom`, which the layers drawn over the meshes are
/// seen with, and the lens the meshes are seen with.
pub(crate) fn camera() -> Schema {
    Schema::new("Camera")
        .field("zoom", Value::F32(1.0))
        .field("fov", Value::F32(60.0))
        .field("near", Value::F32(0.1))
        .field("far", Value::F32(0.0))
}

impl Components {
    /// Declares `Mesh`, `Material`, `Light` and `Sky` on `world`, beside its 3D `camera`.
    pub(crate) fn declare(
        world: &mut World,
        camera: ComponentId,
        three: frost_gfx::Three,
    ) -> Result<Self, WorldError> {
        let mesh = world.declare(
            Schema::new("Mesh")
                .field("file", Value::Str(String::new()))
                .color("tint", 0xffffff)
                .field("material", Value::Str(String::new()))
                .field("p0", Value::F32(0.0))
                .field("p1", Value::F32(0.0))
                .field("p2", Value::F32(0.0))
                .field("p3", Value::F32(0.0))
                // false: left out of every shadow map, drawn and shaded as before.
                .field("cast", Value::Bool(true))
                // The thing's own look over its model's: roughness and metal from 0 to 1
                // (below 0: the model's own), and "blend" (see-through by its alpha),
                // "add" (its light added to what is behind it), "premultiplied" (see-through,
                // its colour already times its alpha), "opaque" (whole) or "" (as the model says).
                .field("roughness", Value::F32(-1.0))
                .field("metallic", Value::F32(-1.0))
                .field("blend", Value::Str(String::new()))
                // Metres from the eye past which it is not drawn (`lods.rs`); 0: the project's.
                .field("far", Value::F32(0.0))
                // "write": a see-through thing writes depth too, as a whole one does.
                .field("depth", Value::Str(String::new()))
                // Added to each corner's uv before its pictures are read: a face moved to
                // another cell of its sheet, a belt scrolled.
                .field("u", Value::F32(0.0))
                .field("v", Value::F32(0.0))
                .words("blend", &["", "blend", "add", "premultiplied", "opaque"])
                .words("depth", &["", "write"])
                .added("roughness")
                .added("metallic")
                .added("cast")
                .added("blend")
                .added("depth")
                .added("far")
                .added("u")
                .added("v"),
        )?;
        let numbers = NUMBERS.iter().enumerate().fold(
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
        );
        let material = world.declare(numbers)?;
        let light = world.declare(
            Schema::new("Light")
                .field("kind", Value::Str("point".to_owned()))
                .words("kind", &["point", "spot", "sun", "ambient"])
                .color("color", 0xffffff)
                .field("energy", Value::F32(1.0))
                .field("range", Value::F32(10.0))
                .field("inner", Value::F32(20.0))
                .field("outer", Value::F32(30.0))
                .field("shadows", Value::Bool(false))
                .field("night", Value::Bool(false))
                .field("cookie", Value::Str(String::new()))
                .added("cookie")
                .added("inner")
                .added("outer")
                .added("shadows")
                .added("night")
                .field("cascades", Value::I32(1))
                .added("cascades"),
        )?;
        let sky = world.declare(crate::sky::schema())?;
        let fog = world.declare(crate::fog::schema())?;
        let ground = world.declare(
            Schema::new("Ground").field("file", Value::Str(String::new())).color("color", 0x7c8a5c),
        )?;
        // Light of a thing's own, its colour times its strength: a flash, a lit sign.
        let emission = world
            .declare(Schema::new("Emission").color("color", 0xffffff).field("strength", Value::F32(0.0)))?;
        // A line round the thing and what is under it, in one colour, `width` units of
        // the frame wide (`frost_gfx`'s `outlines.rs`).
        let outline = world.declare(crate::declare::outline())?;
        // Each named material of the thing's model multiplied by a colour, as text
        // (`frost_core::tints`, `tinted.rs`).
        let tints = world.declare(Schema::new("Tints").field("list", Value::Str(String::new())))?;
        let view_model = world.declare(crate::viewmodel::schema())?;
        Ok(Self {
            _three: three,
            camera,
            mesh,
            light,
            material,
            sky,
            fog,
            ground,
            emission,
            outline,
            outlining: Default::default(),
            tints,
            view_model,
            kept: Default::default(),
            inherited: Default::default(),
            shadows: frost_gfx::CASCADES as i32,
            #[cfg(feature = "3d")]
            lights: frost_gfx::MOST_LIGHTS,
            #[cfg(feature = "baked")]
            baked: None,
        })
    }

    /// How often a `Mesh.file` or an `Emitter.model` was written: what changes when a model
    /// is newly named.
    pub(crate) fn files_version(&self, world: &World) -> u64 {
        let models = world.component(frost_core::EMITTER).and_then(|emitter| world.version(emitter, "model"));
        world.version(self.mesh, "file").expect(DECLARED).max(models.unwrap_or(0))
    }

    /// The file every `Mesh` names, in entity order, then every `Emitter`'s `model`.
    pub(crate) fn files<'a>(&self, world: &'a World) -> impl Iterator<Item = &'a str> {
        let models =
            world.component(frost_core::EMITTER).and_then(|emitter| world.column_str(emitter, "model"));
        let files = world.column_str(self.mesh, "file").expect(DECLARED);
        files.iter().chain(models.unwrap_or_default()).map(String::as_str)
    }

    /// Each thing that gives a material its numbers and the material it names, by slot.
    pub(crate) fn givers<'a>(&self, world: &'a World) -> impl Iterator<Item = (frost_core::Entity, &'a str)> {
        let ofs = world.column_str(self.material, "of").expect(DECLARED);
        world.entities(self.material).zip(ofs.iter().map(String::as_str))
    }

    /// Each thing that names a material with `Mesh.material`, and the name.
    pub(crate) fn drawn_with<'a>(
        &self,
        world: &'a World,
    ) -> impl Iterator<Item = (frost_core::Entity, &'a str)> {
        let names = world.column_str(self.mesh, "material").expect(DECLARED);
        world.entities(self.mesh).zip(names.iter().map(String::as_str))
    }

    /// Each thing's own far cut (`Mesh.far`), by its row, when any thing has one.
    pub(crate) fn far_of<'a>(&self, world: &'a World) -> Option<&'a [f32]> {
        let fars = world.column_f32(self.mesh, "far").expect(DECLARED);
        fars.iter().any(|far| *far > 0.0).then_some(fars)
    }

    /// Fills `draws` (by material, mesh, then entity slot, so a run of one mesh in one
    /// material is one instanced draw) and returns the view, for a frame `aspect` wide to
    /// one high and `tall` pixels high (0: none, and a ground's tiles are in full). `mesh_of` is a model's first part among the meshes on the device and how
    /// many it has; a model not handed over is not drawn. `place_of` is where a thing is (the
    /// renderer's one reading of a place, `placed.rs`). `materials` are the graph's, in its
    /// order: a Mesh's material is its place there plus one, and each material's numbers
    /// are the lowest slot's that names it. `eye`, when there is one, is looked from in
    /// place of the camera, with the camera's lens where it names none. A thing `posed` says
    /// is bent by joints is drawn with its skin (`posed.rs`). A mesh
    /// that `see_through` says is blended by its alpha is drawn after every other, the
    /// farthest from the eye first (by its thing's place), so what is behind it is there.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build(
        &self,
        world: &World,
        posed: &crate::posed::Posing,
        eye: Option<&Eye>,
        (aspect, tall): (f32, f64),
        (mesh_of, tiled): Found<'_>,
        picture_of: &dyn Fn(&str) -> Option<u32>,
        see_through: crate::lods::Blended<'_>,
        place_of: &(dyn Fn(Entity) -> Option<Place> + Sync),
        materials: &[String],
        tinted: &crate::tinted::Tinted,
        out: order::Out<'_>,
        levels: Option<crate::lods::Levels<'_>>,
        #[cfg(feature = "specks")] shown: &crate::specks::Shown<'_>,
    ) -> View3 {
        let geometry = frost_profile::span("render.geometry");
        let kept = &mut *self.kept.borrow_mut();
        let mut draws = std::mem::take(&mut kept.made);
        draws.clear();
        kept.begin(world, self.mesh, materials, posed);
        let number_of =
            |name: &str| materials.iter().position(|known| known == name).map_or(0, |at| at as u32 + 1);
        let files = world.column_str(self.mesh, "file").expect(DECLARED);
        let tints = world.column_i32(self.mesh, "tint").expect(DECLARED);
        let named = world.column_str(self.mesh, "material").expect(DECLARED);
        let owns = ["p0", "p1", "p2", "p3"].map(|field| world.column_f32(self.mesh, field).expect(DECLARED));
        let roughs = world.column_f32(self.mesh, "roughness").expect(DECLARED);
        let metals = world.column_f32(self.mesh, "metallic").expect(DECLARED);
        let blends = world.column_str(self.mesh, "blend").expect(DECLARED);
        let depths = world.column_str(self.mesh, "depth").expect(DECLARED);
        let shifts = ["u", "v"].map(|field| world.column_f32(self.mesh, field).expect(DECLARED));
        let texts = world.column_str(self.tints, "list").expect(DECLARED);
        // How much of a thing covers what is behind it: its `Opacity` (declared in every
        // game) times that of every thing it is under, as a 2D thing's is; and its colour,
        // `Mesh.tint` times its `Tint` and that of every thing it is under, as a 2D one's.
        let (opacity, tint) = (world.component("Opacity"), world.component("Tint"));
        let alphas = opacity.and_then(|opacity| world.column_f32(opacity, "alpha")).unwrap_or(&[]);
        let colours = tint.and_then(|tint| world.column_i32(tint, "color")).unwrap_or(&[]);
        let mut inherited = self.inherited.borrow_mut();
        if let (Some(opacity), Some(tint)) = (opacity, tint) {
            inherited.keep(world, opacity, tint);
        }
        let lineage = inherited.as_ref();
        let opacity_of = |entity: Entity| {
            let own =
                opacity.and_then(|opacity| world.row(entity, opacity)).map_or(1.0, |at| alphas[at].min(1.0));
            let above = lineage
                .as_ref()
                .and_then(|lineage| lineage.of_entity(entity))
                .map_or(1.0, |(above, _)| above);
            own * above
        };
        // Its `Emission` (colour times strength, in linear light) and every thing's it is
        // under, added; looked for only when some thing has one.
        let emitting = world.len(self.emission) > 0;
        let (glows, strengths) = (
            world.column_i32(self.emission, "color").expect(DECLARED),
            world.column_f32(self.emission, "strength").expect(DECLARED),
        );
        let emission_of = |entity: Entity| {
            let mut out = [0.0f32; 4];
            if !emitting {
                return out;
            }
            let (chain, _) = world.parents(entity);
            for one in std::iter::once(entity).chain(chain) {
                if let Some(at) = world.row(one, self.emission) {
                    let rgb = glows[at] as u32;
                    for (c, shift) in [16, 8, 0].into_iter().enumerate() {
                        out[c] +=
                            frost_core::linear_of(((rgb >> shift) & 0xff) as u8) * strengths[at].max(0.0);
                    }
                }
            }
            out
        };
        // Its `Outline`, or the nearest thing's it is under: its width and colour (sRGB, 0 to
        // 1). Looked for only when some thing has one.
        let outlining = world.len(self.outline) > 0;
        self.outlining.set(outlining);
        let (lines, widths) = (
            world.column_i32(self.outline, "color").expect(DECLARED),
            world.column_f32(self.outline, "width").expect(DECLARED),
        );
        let outline_of = |entity: Entity| {
            if !outlining {
                return MeshDraw::NO_OUTLINE;
            }
            let (chain, _) = world.parents(entity);
            let Some(at) = std::iter::once(entity).chain(chain).find_map(|one| world.row(one, self.outline))
            else {
                return MeshDraw::NO_OUTLINE;
            };
            let rgb = lines[at] as u32;
            let channel = |shift: u32| f32::from(((rgb >> shift) & 0xff) as u8) / 255.0;
            [widths[at].max(0.0), channel(16), channel(8), channel(0)]
        };
        let colour_of = |entity: Entity, mesh_tint: i32| {
            let own = tint.and_then(|tint| world.row(entity, tint)).map_or(0xff_ffff, |at| colours[at]);
            let above = lineage
                .as_ref()
                .and_then(|lineage| lineage.of_entity(entity))
                .map_or([1.0; 3], |(_, rgb)| rgb);
            let channel = |hex: i32, shift: u32| f32::from(((hex as u32 >> shift) & 0xff) as u8);
            let mixed = [16, 8, 0].into_iter().zip(above).fold(0u32, |out, (shift, by)| {
                let c = channel(mesh_tint, shift) * channel(own, shift) / 255.0 * by;
                out | (c.round().clamp(0.0, 255.0) as u32) << shift
            });
            Color::rgb(mixed)
        };
        kept.place(place_of);
        for at in 0..kept.pending.len() {
            let row = kept.pending[at];
            let entity = kept.entities[row];
            let (file, tint, name) = (&files[row], &tints[row], &named[row]);
            let skin = posed.of(entity.index()).map_or(0, |(skin, _)| skin);
            kept.start(&draws);
            let Some(rows) = kept.places[at] else { continue };
            if kept.placed(row, rows, skin) {
                continue;
            }
            let Some(mesh) = mesh_of(file) else { continue };
            let color = colour_of(entity, *tint);
            let material = number_of(name);
            let own = owns.map(|column| column[row]);
            let uv = shifts.map(|column| column[row]);
            let blend = match blends[row].as_str() {
                "blend" => MeshDraw::BLEND,
                "add" => MeshDraw::ADD,
                "premultiplied" => MeshDraw::PREMULTIPLIED,
                "opaque" => -1.0,
                _ => 0.0,
            };
            // A thing that covers nothing is not drawn: no depth of it hides what is behind.
            let opacity = opacity_of(entity);
            if opacity <= 0.0 {
                continue;
            }
            let writes = if depths[row] == "write" { MeshDraw::WRITES_DEPTH } else { 0.0 };
            let emission = emission_of(entity);
            let outline = outline_of(entity);
            let (first, count) = mesh;
            let tints = world.row(entity, self.tints).and_then(|at| tinted.of(file, &texts[at]));
            for mesh in first..first + count {
                // A part whose material `Tints.list` names is multiplied by its colour too.
                let by =
                    tints.and_then(|tints| tints.get((mesh - first) as usize)).copied().unwrap_or(0xff_ffff);
                let color =
                    if by == 0xff_ffff { color } else { colour_of(entity, crate::tinted::times(*tint, by)) };
                // How the part is blended, its model's say made its own: a see-through one
                // tests depth and writes none, unless the thing says it writes.
                let how = if blend == 0.0 && see_through(mesh) { MeshDraw::BLEND } else { blend };
                let how = if how > 0.5 { how + writes } else { how };
                let look = [roughs[row], metals[row], how, opacity];
                let draw = MeshDraw {
                    mesh,
                    rows,
                    color,
                    material,
                    own,
                    look,
                    emission,
                    tile: None,
                    skin,
                    dither: 0.0,
                    outline,
                    uv,
                };
                draws.push((material << 24 | mesh, entity.index(), draw));
            }
        }
        kept.finish(&mut draws);
        drop(geometry);
        let (view, place) = self.view(world, eye, aspect, picture_of, place_of, materials);
        let extras = frost_profile::span("render.extras");
        // The specks of the bursts emitters let go, after every mesh (`specks.rs`).
        #[cfg(feature = "specks")]
        crate::specks::speck_draws(world, shown, mesh_of, place.turn, (&mut kept.specks, &mut draws));
        // A Ground is drawn as the tiles of its heights in view, in its colour, with no
        // material, or in its picture layers.
        crate::grounds::ground_draws(
            world,
            self.ground,
            (mesh_of, tiled),
            place_of,
            (&view, tall),
            &mut draws,
        );
        drop(extras);
        let extras = !draws.is_empty();
        if extras {
            // After every mesh, in one list with them.
            draws.splice(0..0, kept.draws.iter().copied());
        }
        let mut changed = kept.rebuilt || kept.extras || extras || kept.levels != levels.is_some();
        let compatible = !extras && !kept.extras && kept.levels == levels.is_some();
        let stable = kept.stable && compatible;
        let reusable = !kept.rebuilt && compatible;
        kept.extras = extras;
        kept.levels = levels.is_some();
        let source = if extras { &draws[..] } else { &kept.draws[..] };
        let parts = if let Some((table, rule, cache)) = levels {
            let (lods_changed, parts) = crate::lods::apply(
                world,
                (self.mesh, self.far_of(world), (reusable, stable), [&kept.changes, &kept.appearance]),
                (table, rule, cache),
                (&view, see_through),
                source,
            );
            changed |= lods_changed;
            parts
        } else {
            if changed {
                kept.parts.clear();
                let records = source.iter().enumerate();
                kept.parts.extend(records.map(|(at, one)| crate::lods::Part::whole(at, one, see_through)));
            }
            &kept.parts
        };
        kept.output_changed = kept.order.apply((source, parts), place.at, changed, out);
        kept.made = draws;
        view
    }
}

/// What a 3D game's renderer keeps of its meshes and materials.
impl crate::Renderer {
    /// The mesh files the world's `Mesh` components name, each once, in entity order: in
    /// a 3D game; none in a 2D one.
    pub fn mesh_names<'a>(&self, world: &'a World) -> Vec<&'a str> {
        let mut names: Vec<&str> = Vec::new();
        for name in self.solid.iter().flat_map(|solid| solid.files(world)) {
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// The ground files the world's `Ground` parts name, each once, in entity order.
    pub fn ground_names<'a>(&self, world: &'a World) -> Vec<&'a str> {
        let mut names: Vec<&str> = Vec::new();
        let Some(solid) = &self.solid else { return names };
        for name in world.column_str(solid.ground, "file").expect(DECLARED).iter().map(String::as_str) {
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// The models handed over, by name, in the order they came.
    pub fn model_names(&self) -> Vec<String> {
        self.meshes.iter().map(|(name, _)| name.clone()).collect()
    }

    /// The frame graph's materials, in its order: their names, which `Mesh.material` and
    /// `Material.of` name, and the pictures of their own they read.
    pub fn set_materials(&mut self, materials: &[frost_gfx::graph::MaterialSpec]) {
        self.lods.cache = crate::lods::cache::Cache::default();
        self.materials = materials.iter().map(|material| material.name.clone()).collect();
        self.material_pictures = materials.iter().map(|material| material.pictures.clone()).collect();
    }

    /// Each material's own pictures as the frame's pictures' numbers (one more than their
    /// place; 0 for none, or one not loaded).
    fn own_pictures(&self) -> [[u32; frost_gfx::graph::PICTURES]; frost_gfx::graph::MATERIALS] {
        let mut out = [[0; frost_gfx::graph::PICTURES]; frost_gfx::graph::MATERIALS];
        for (at, names) in self.material_pictures.iter().enumerate().take(out.len()) {
            for (slot, name) in names.iter().enumerate().take(frost_gfx::graph::PICTURES) {
                out[at][slot] = self.named.get(name).map_or(0, |picture| picture + 1);
            }
        }
        out
    }

    /// What the game's raster asks of its lights: whether they cast shadows (`[render]
    /// shadows`), a sun how many cascades at most, and how many a frame is lit by at most
    /// (`[render] lights`).
    pub fn set_lighting(&mut self, raster: &frost_gfx::Raster) {
        if let Some(solid) = &mut self.solid {
            let most = if raster.cascades == 0 { frost_gfx::CASCADES } else { raster.cascades as usize };
            solid.shadows = if raster.shadows { most as i32 } else { 0 };
            #[cfg(feature = "3d")]
            {
                solid.lights = match raster.lights {
                    0 => frost_gfx::MOST_LIGHTS,
                    lights => (lights as usize).min(frost_gfx::MOST_LIGHTS),
                };
            }
        }
    }

    /// Whether the world holds more point and spot lights than the strongest a frame's own
    /// block lights ([`frost_gfx::LIGHTS`]) and the game draws more: a frame of it may be
    /// drawn by the many-lights twins, which the device then makes as the game loads.
    #[cfg(feature = "3d")]
    pub fn can_light_more(&self, world: &World) -> bool {
        let Some(solid) = self.solid.as_ref().filter(|solid| solid.lights > frost_gfx::LIGHTS) else {
            return false;
        };
        let kinds = world.column_str(solid.light, "kind").expect(DECLARED);
        kinds.iter().filter(|kind| *kind == "point" || *kind == "spot").nth(frost_gfx::LIGHTS).is_some()
    }

    /// Keeps a mesh as the one `Mesh` components call `name`: its corners, normals,
    /// colours and triangles, read from its file by the host.
    pub fn set_mesh(&mut self, name: &str, data: MeshData) {
        self.set_model(name, vec![(data, Look::default())]);
    }

    /// Keeps a model as the one `Mesh` components call `name`: its parts, each a mesh
    /// and how it is painted.
    pub fn set_model(&mut self, name: &str, parts: Parts) {
        match self.meshes.iter_mut().find(|(known, _)| known == name) {
            Some((_, kept)) => *kept = parts,
            None => self.meshes.push((name.to_owned(), parts)),
        }
        self.models_changed();
    }

    /// Lets go of every cache of the models and of their meshes on the device, after a
    /// model was kept anew or let go of.
    pub(crate) fn models_changed(&mut self) {
        if let Some(solid) = &self.solid {
            *solid.kept.borrow_mut() = kept::Kept::default();
        }
        self.tinted.clear();
        self.forget_balls();
        self.lods.table = None;
        self.lods.cache = crate::lods::cache::Cache::default();
        self.on_device.clear();
        self.held.rewritten.clear();
    }

    /// Whether a model's picture let its pixels go and is not on the device: after the
    /// device changed, until each is handed over again with [`Self::set_model_picture`].
    pub fn model_pictures_lost(&self) -> bool {
        self.pictures.iter().enumerate().any(|(at, picture)| {
            picture.model && picture.pixels.is_empty() && self.uploaded.get(at).is_none()
        })
    }

    /// The meshes not on `gfx` yet go there, after the speck models `world` wants painted
    /// (`specks.rs`), every part of every model in order, each painted with its pictures
    /// (which [`Self::upload`] put there first).
    pub(crate) fn upload_meshes(&mut self, world: &World, gfx: &mut Gfx) -> Result<(), GfxError> {
        let _span = frost_profile::span("render.meshes");
        // Meshes are a 3D world's: a program without 3D has none ([`frost_gfx::Three`]).
        if frost_gfx::Three::new().is_none() {
            return Ok(());
        }
        #[cfg(feature = "specks")]
        if self.solid.is_some() {
            self.make_speck_faces(world);
        }
        #[cfg(not(feature = "specks"))]
        let _ = world;
        let parts = self.meshes.iter().map(|(_, parts)| parts.len()).sum::<usize>();
        if self.on_device.len() == parts {
            return self.rewrite_meshes(gfx);
        }
        self.held.rewritten.clear();
        let mut made = Vec::with_capacity(parts);
        for (name, parts) in &self.meshes {
            // A ground goes as its tiles, its one part their box.
            let tiled = self.grounds.iter().find(|(known, _)| known == name).map(|(_, tiled)| tiled);
            for (data, look) in parts {
                made.push(match tiled {
                    Some(tiled) => {
                        let paint = frost_gfx::Paint { grid: tiled.grid, ..self.paint_of(look) };
                        gfx.tiled(&tiled.levels, &paint)?
                    }
                    None => gfx.mesh(data, &self.paint_of(look))?,
                });
            }
        }
        self.on_device = made;
        Ok(())
    }

    /// Puts on `gfx` the smoothed normals of each mesh this frame draws a thing outlined
    /// with, the first time: its outline's hull (`frost_gfx`'s `outlines.rs`). A game with no
    /// `Outline` looks at nothing here.
    pub(crate) fn hulls(&mut self, gfx: &mut Gfx) {
        if !self.solid.as_ref().is_some_and(|solid| solid.outlining.get()) {
            return;
        }
        let lacking = |draw: &&MeshDraw| {
            draw.outline[0] > 0.0
                && self.on_device.get(draw.mesh as usize).is_some_and(|mesh| !mesh.has_hull())
        };
        let mut wanted: Vec<u32> = self.draws.iter().filter(lacking).map(|draw| draw.mesh).collect();
        wanted.sort_unstable();
        wanted.dedup();
        for mesh in wanted {
            let mut parts = self
                .meshes
                .iter_mut()
                .flat_map(|(name, parts)| parts.iter_mut().map(|part| (name.as_str(), part)));
            let Some((name, (data, _))) = parts.nth(mesh as usize) else { continue };
            // A script's mesh has its seams worked out now, as its hull is first wanted.
            if self.held.names.iter().any(|(held, _)| held == name) {
                crate::built::seams(data);
            }
            if let Some(on) = self.on_device.get_mut(mesh as usize) {
                gfx.hull(on, data);
            }
        }
    }

    /// How a part `look`s, with its pictures as they are on the device.
    fn paint_of<'a>(&'a self, look: &'a Look) -> frost_gfx::Paint<'a> {
        let picture = |name: &Option<String>| {
            let at = name.as_deref().and_then(|name| self.named.get(name))?;
            self.uploaded.get(*at as usize)
        };
        frost_gfx::Paint {
            base: picture(&look.base),
            normal: picture(&look.normal),
            surface: picture(&look.surface),
            occlusion: picture(&look.occlusion),
            glow: picture(&look.glow),
            factors: look.factors,
            glow_factor: look.glow_factor,
            uv: look.uv,
            double_sided: look.double_sided,
            samplers: look.samplers,
            blend: look.blend,
            grid: [0.0; 4],
            // A flat mirror's parts are told by the model's material (`[render] mirror`).
            #[cfg(feature = "mirror")]
            material: look.material.as_ref().map(|(_, name)| name.as_str()),
            #[cfg(feature = "mirror")]
            mirror: false,
        }
    }

    /// In a 3D game, the matrix from the world to clip space the meshes of the last picture
    /// drawn were drawn with, its columns one after another: clip x and y span the whole
    /// picture, bars included, and depth is reversed. None in a 2D game, or before a draw.
    pub fn view_projection(&self) -> Option<[f32; 16]> {
        self.drawn_clip
    }

    /// Looks at a 3D game from `eye` in place of its `Camera`, in every picture and every
    /// question from now on, or from the camera again with None. While it does, what the
    /// layers draw is left out: that is the game's own view, placed in its frame. What
    /// [`Self::view_projection`] answered before is answered again after. Nothing in a 2D game.
    pub fn look_from(&mut self, eye: Option<Eye>) {
        if self.solid.is_none() {
            return;
        }
        if let Some((_, before)) = self.looking.take() {
            self.drawn_clip = before;
        }
        self.looking = eye.map(|eye| (eye, self.drawn_clip));
    }

    /// In a 3D game, the matrix a picture of the frame `camera` at its own shape draws its
    /// meshes of `world` with now, drawing nothing: what [`crate::Renderer::view_projection`]
    /// answers after such a picture. None in a 2D game.
    pub fn frame_view_projection(&mut self, world: &World, camera: Camera) -> Option<[f32; 16]> {
        self.solid.as_ref()?;
        self.batch(world, camera);
        Some(self.solid(world, camera, camera).clip)
    }

    /// The frame's view and lights without drawing, including both shadow volumes for
    /// deciding which animated meshes can cast into the picture.
    pub fn frame_lighting(&mut self, world: &World, camera: Camera) -> Option<View3> {
        let solid = self.solid.as_ref()?;
        self.places.keep(world, self.transform);
        let places = self.places.as_ref();
        let place_of = |entity| places.and_then(|p| p.place(entity)).or_else(|| world.own_place(entity));
        let aspect =
            (camera.right - camera.left).abs() / (camera.top - camera.bottom).abs().max(f32::MIN_POSITIVE);
        let (mut view, _) = solid.view(
            world,
            self.looking.as_ref().map(|(eye, _)| eye),
            aspect,
            &|name| self.named.get(name).copied(),
            &place_of,
            &self.materials,
        );
        view.clock = self.clock;
        view.pictures = self.own_pictures();
        self.physical_sky(world, &mut view);
        #[cfg(feature = "baked")]
        {
            view.baked = self.solid.as_ref().and_then(|solid| solid.baked.clone());
        }
        Some(view)
    }

    /// Fills the frame's placed meshes and returns the view, for the frame `frame` drawn
    /// into a target whose camera `fitted` shows more beside the frame when their shapes
    /// differ. Nothing in a 2D game.
    pub(crate) fn solid(&mut self, world: &World, frame: Camera, fitted: Camera) -> View3 {
        self.specks = 0;
        // A program without 3D draws no meshes ([`frost_gfx::Three`]).
        if frost_gfx::Three::new().is_none() {
            self.draws.clear();
            return View3::default();
        }
        if let Some((mesh, tints)) = self.solid.as_ref().map(|solid| (solid.mesh, solid.tints)) {
            self.tinted.keep(world, (mesh, tints), &self.meshes);
        }
        let _span = frost_profile::span("render.solid");
        if self.lods.table.is_none() {
            self.lods.table = Some(self.level_table());
        }
        let Some(solid) = &self.solid else {
            self.draws.clear();
            return View3::default();
        };
        let (wide, tall) = ((frame.right - frame.left).abs(), (frame.top - frame.bottom).abs());
        let aspect = if tall > 0.0 { wide / tall } else { 1.0 };
        // Each model's first part among the meshes on the device, and how many it has.
        let mut firsts = Vec::with_capacity(self.meshes.len());
        let mut count = 0;
        for (_, parts) in &self.meshes {
            firsts.push((count, parts.len() as u32));
            count += parts.len() as u32;
        }
        let names = &self.meshes;
        let mesh_of = |name: &str| names.iter().position(|(known, _)| known == name).map(|at| firsts[at]);
        let blended: Vec<bool> =
            names.iter().flat_map(|(_, parts)| parts.iter().map(|(_, look)| look.blend)).collect();
        let see_through = |mesh: u32| blended.get(mesh as usize).copied().unwrap_or(false);
        let places = self.places.as_ref();
        let place_of =
            |entity| places.and_then(|places| places.place(entity)).or_else(|| world.own_place(entity));
        let eye = self.looking.as_ref().map(|(eye, _)| eye);
        let grounds = &self.grounds;
        let tiled = |name: &str| grounds.iter().find(|(known, _)| known == name).map(|(_, tiled)| tiled);
        // The pixels the frame spans from top to bottom in the target drawn last.
        let up = tall / (fitted.top - fitted.bottom).abs().max(f32::MIN_POSITIVE);
        let pixels = f64::from(self.target_tall) * f64::from(up);
        let use_levels = self.has_lods() || solid.far_of(world).is_some();
        let rule = self.lods.rule();
        let levels = self
            .lods
            .table
            .as_deref()
            .filter(|_| use_levels)
            .map(|table| (table, rule, &mut self.lods.cache));
        let mut view = solid.build(
            world,
            &self.posing,
            eye,
            (aspect, pixels),
            (&mesh_of, &tiled),
            &|name| self.named.get(name).copied(),
            &see_through,
            &place_of,
            &self.materials,
            &self.tinted,
            (&mut self.placed, &mut self.casting.ids, &mut self.draws),
            levels,
            // What the specks show: their pictures' models were made as the meshes went up.
            #[cfg(feature = "specks")]
            &crate::specks::Shown {
                known: crate::specks::Known {
                    named: &self.named,
                    pictures: &self.pictures,
                    frames: &self.frames,
                    flipbooks: &self.looks.flipbooks,
                },
                painted: &self.looks.painted,
            },
        );
        let output_changed = solid.kept.borrow().output_changed;
        view.clock = self.clock;
        view.pictures = self.own_pictures();
        self.physical_sky(world, &mut view);
        #[cfg(feature = "baked")]
        {
            view.baked = self.solid.as_ref().and_then(|solid| solid.baked.clone());
        }
        // The specks were put last, under the one key no mesh has.
        self.specks = self.placed.iter().rev().take_while(|(key, _)| *key == u32::MAX).count() as u32;
        // Plain squares drawn by the runs of the painted ones beside them (`specks::ride`).
        #[cfg(feature = "specks")]
        {
            let painted = |mesh: u32| {
                let model = firsts.iter().position(|&(first, count)| (first..first + count).contains(&mesh));
                model.is_some_and(|at| self.looks.painted.iter().any(|(.., name)| *name == self.meshes[at].0))
            };
            let specks = self.draws.len() - (self.specks as usize).min(self.draws.len());
            crate::specks::ride(&mut self.draws[specks..], &painted);
        }
        // The device selects camera and shadow survivors from the bounds kept below.

        // The frame keeps its shape in a target of another: clip space spans the target,
        // so the picture is drawn into the frame's part of it.
        let across = wide / (fitted.right - fitted.left).abs().max(f32::MIN_POSITIVE);
        let up = tall / (fitted.top - fitted.bottom).abs().max(f32::MIN_POSITIVE);
        for clip in std::iter::once(&mut view.clip).chain(view.held.as_mut()) {
            for column in 0..4 {
                clip[column * 4] *= across;
                clip[column * 4 + 1] *= up;
            }
        }
        // One unit of the frame in clip space, across and up, and in the world one unit
        // ahead (the lens's height there is its row's length): what an outline is as wide
        // as. And how many of them tall the picture is, which the device makes pixels of.
        let up_pixel = 2.0 * up / tall.max(f32::MIN_POSITIVE);
        let row = (view.clip[1].powi(2) + view.clip[5].powi(2) + view.clip[9].powi(2)).sqrt();
        view.frame_pixel = [
            2.0 * across / wide.max(f32::MIN_POSITIVE),
            up_pixel,
            up_pixel / row.max(f32::MIN_POSITIVE),
            (fitted.top - fitted.bottom).abs(),
        ];
        // A frame fitted inside a phone's safe area is not in the target's middle: its
        // middle, in the target's clip space, is where the picture is moved to. Nowhere
        // else is it off the middle, and nothing is added there.
        let off_x =
            ((frame.left + frame.right) - (fitted.left + fitted.right)) / (fitted.right - fitted.left);
        let off_y =
            ((frame.bottom + frame.top) - (fitted.bottom + fitted.top)) / (fitted.top - fitted.bottom);
        if off_x.is_finite() && off_y.is_finite() && (off_x != 0.0 || off_y != 0.0) {
            for clip in std::iter::once(&mut view.clip).chain(view.held.as_mut()) {
                for column in 0..4 {
                    let w = clip[column * 4 + 3];
                    clip[column * 4] += off_x * w;
                    clip[column * 4 + 1] += off_y * w;
                }
            }
        }
        // The sky's ray through a pixel of the target, which spans more than the frame.
        if let Some(sky) = &mut view.sky {
            sky.right = sky.right.map(|n| n / across.max(f32::MIN_POSITIVE));
            sky.up = sky.up.map(|n| n / up.max(f32::MIN_POSITIVE));
        }
        // The view model's things, and their draws taken apart (`viewmodel.rs`).
        if let Some(solid) = &self.solid {
            self.view_model.mark(world, (solid.view_model, solid.mesh));
        }
        if view.held.is_none() {
            self.view_model.slots.clear();
        }
        let held_moved = self.view_model.take(&self.draws, &self.placed, self.specks as usize);
        if output_changed || held_moved {
            self.mesh_bounds(count as usize);
        }
        // Behind the eye, where no view of the world selects it.
        let ahead = [view.clip[3], view.clip[7], view.clip[11]];
        let length = ahead.iter().map(|n| n * n).sum::<f32>().sqrt().max(f32::MIN_POSITIVE);
        let behind = crate::viewmodel::behind(view.eye, ahead.map(|n| n / length));
        for &at in &self.view_model.at {
            if let Some(ball) = self.casting.bounds.packed.get_mut(at) {
                *ball = behind;
            }
        }
        self.keep_casters(world);
        view
    }
}

mod checks;
mod kept;
pub(crate) mod order;
#[cfg(test)]
mod tests;
mod view;

#[cfg(test)]
mod cache_tests;
mod lens;
