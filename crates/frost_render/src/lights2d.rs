//! 2D lights: `Light` in a 2D game (the `lights2d` feature), declared only in a game whose
//! scenes give a thing one, so a game with none has the world, the checksum and the player
//! it had. A point, a spot (its cone along its thing's `Rotation`) or an ambient light
//! lights the layers `from` to `to` (every layer when left as they are). A layer any light
//! names is lit, whether that light is in view or not, so a light that walks off the frame
//! never turns its layers back to unlit; a lit layer shows only the light that reaches it.
//!
//! Each picture, the lights that reach the view are ranked as `lamps.rs` ranks 3D ones (how
//! bright, how near the view's middle for their reach; the lower slot on a tie) and the
//! first [`LIGHTS2D`] drawn, the last faded toward the best left out, so none pops. Each
//! quad of a lit layer gets a word: a bit for each drawn light that names its layer and
//! whose reach meets its box. Nothing is kept from one picture to the next.
//!
//! Shadows (`Occluder`, a light's `shadows`; `shadows.rs`) are the `shadows2d` feature, which
//! `frost export` gives a game whose scenes give a thing an `Occluder`: in a game with none,
//! `Occluder` is never declared and nothing can cast one, so its player has none of it.
//! Normal maps (a picture's `_n` picture; `normals.rs`) are the `normals2d` feature, which
//! `frost export` gives a lit game that loads one; a light's `height` is what they read.

#[cfg(feature = "normals2d")]
pub(crate) mod normals;
#[cfg(feature = "shadows2d")]
mod outline;
#[cfg(feature = "shadows2d")]
pub(crate) mod shadows;

use frost_core::{ComponentId, Entity, Eyes, Schema, Value, World};
use frost_gfx::lit2d::{cone, Kind, Light2d, LIGHTS2D};
use frost_gfx::Quad;

/// The 2D schema of `Light`: the 3D one's fields that mean something on a plane, and its
/// height above the plane and the layers it lights.
pub(crate) fn schema() -> Schema {
    Schema::new("Light")
        .field("kind", Value::Str("point".to_owned()))
        .words("kind", &["point", "spot", "ambient"])
        .color("color", 0xffffff)
        .field("energy", Value::F32(1.0))
        .field("range", Value::F32(160.0))
        .field("inner", Value::F32(20.0))
        .field("outer", Value::F32(30.0))
        .field("shadows", Value::Bool(false))
        .field("height", Value::F32(32.0))
        .field("from", Value::I32(i32::MIN))
        .field("to", Value::I32(i32::MAX))
}

/// What the renderer keeps of the lights: the component, and the last picture's lights
/// with what each reaches (made again each picture, kept for its memory).
#[derive(Debug, Default)]
pub(crate) struct Lit {
    pub(crate) light: Option<ComponentId>,
    /// The renderer's `Transform` and `Rotation`, by which a light is placed and turned.
    transform: Option<ComponentId>,
    rotation: Option<ComponentId>,
    /// The picture's lights, at most [`LIGHTS2D`], in slot order.
    pub(crate) list: Vec<Light2d>,
    /// Each drawn light's layers and the box its reach covers in the frame's units (an
    /// ambient light's every box).
    reach: Vec<((i32, i32), [f32; 4])>,
    /// The layers of every light, drawn or not.
    named: Vec<(i32, i32)>,
    /// Each light that reaches the view, ranked, with its slot.
    ranked: Vec<Ranked>,
    /// Each drawn light's place and reach in the world's units.
    #[cfg(feature = "shadows2d")]
    worlds: Vec<[f32; 3]>,
    /// What casts shadows, and the picture's maps.
    #[cfg(feature = "shadows2d")]
    pub(crate) shadows: shadows::Shadows,
    /// The pictures' normal maps.
    #[cfg(feature = "normals2d")]
    pub(crate) normals: normals::Normals,
}

/// A light that reaches the view: its rank, its slot, the light (its `shadow` 1 when it
/// asks for shadows), its layers, the box its reach covers in the frame's units and its
/// place and reach in the world's.
type Ranked = (f64, u32, Light2d, (i32, i32), [f32; 4], [f32; 3]);

/// One light as the world holds it, read for a picture.
struct Read {
    kind: Kind,
    color: [f32; 3],
    range: f32,
    inner: f32,
    outer: f32,
    layers: (i32, i32),
    shadows: bool,
    #[cfg(feature = "normals2d")]
    height: f32,
}

impl Lit {
    /// Declares `Light` in a 2D world, once: the renderer then draws its lights.
    pub(crate) fn declare(&mut self, world: &mut World) -> Result<(), frost_core::WorldError> {
        (self.transform, self.rotation) = (world.component("Transform"), world.component("Rotation"));
        if self.light.is_none() {
            self.light = Some(world.declare(schema())?);
        }
        Ok(())
    }

    /// Reads the lights `eyes` see for a picture and gives them back: a thing's place is in
    /// `xs` and `ys` by its row of `Transform`, its turn the one its parents compose
    /// (`turned`) or its own `Rotation`; the camera sees `eye` at the frame's `middle`, `zoom`
    /// frame units a world unit, and the frame is `view`.
    pub(crate) fn at(
        &mut self,
        eyes: &Eyes,
        (xs, ys): (crate::placed::Coords<'_>, crate::placed::Coords<'_>),
        turned: &dyn Fn(Entity) -> Option<(f32, f32, f32)>,
        (eye, middle, zoom, view): ((f32, f32), (f32, f32), f32, frost_gfx::Camera),
    ) {
        let world = eyes.world();
        let (transform, rotation) = (self.transform, self.rotation);
        let angles = rotation.and_then(|c| world.column_f32(c, "angle")).unwrap_or_default();
        let placed = |entity: Entity| {
            let row = world.row(entity, transform?)?;
            let own = || rotation.and_then(|c| world.row(entity, c)).map_or(0.0, |at| angles.at(at));
            Some((xs.at(row), ys.at(row), turned(entity).map_or_else(own, |(angle, _, _)| angle)))
        };
        let framed = |x: f32, y: f32| ((x - eye.0) * zoom + middle.0, (y - eye.1) * zoom + middle.1);
        let (low, high) = (
            (view.left.min(view.right), view.bottom.min(view.top)),
            (view.left.max(view.right), view.bottom.max(view.top)),
        );
        self.gather(eyes, &placed, &framed, zoom, [low.0, low.1, high.0, high.1]);
        #[cfg(feature = "shadows2d")]
        self.place(eyes, (xs, ys), turned);
    }

    /// Gives each quad of the batch its lights' word ([`Self::on`]), `sorted` being what each
    /// was made from (its layer and its thing's slot) and `places` where each went, once the
    /// picture's shadows are cast (`shadows.rs`, the outlines of `pictures`).
    #[allow(clippy::type_complexity)]
    pub(crate) fn mark(
        &mut self,
        world: &World,
        (screen, pictures): (ComponentId, &[crate::pictures::Picture]),
        (sorted, places): (&[(i32, f32, u32, u32, Quad, u32)], &[u32]),
        quads: &mut [Quad],
    ) {
        #[cfg(feature = "shadows2d")]
        self.shadows.cast((&mut self.list, &self.worlds), pictures);
        #[cfg(not(feature = "shadows2d"))]
        let _ = pictures;
        if self.named.is_empty() {
            return;
        }
        for (quad, place) in quads.iter_mut().zip(places) {
            let (layer, _, slot, ..) = sorted[*place as usize];
            let on_screen = world.entity_at(slot).and_then(|entity| world.row(entity, screen)).is_some();
            quad.lights = self.on(layer, quad, on_screen);
            #[cfg(feature = "normals2d")]
            if quad.lights.is_some() {
                quad.normal = self.normals.word(quad, pictures);
            }
        }
    }

    /// The picture's lights and, with 2D shadows, the shadowed ones' maps, as a batch takes
    /// them ([`frost_gfx::Batch::lights`]).
    pub(crate) fn lights(&self) -> (&[Light2d], &[frost_gfx::lit2d::shadows::Map]) {
        #[cfg(feature = "shadows2d")]
        return (&self.list, &self.shadows.maps);
        #[cfg(not(feature = "shadows2d"))]
        (&self.list, &[])
    }

    /// The lights' word for a quad of `layer`: none for a quad on the frame (`Screen`), a
    /// shape, a box or a thing added (`Blend`: light itself, never lit), else [`Self::word`].
    pub(crate) fn on(&self, layer: i32, quad: &Quad, on_screen: bool) -> Option<u32> {
        if on_screen || quad.shape.is_some() || quad.add > 0.0 {
            return None;
        }
        self.word(layer, quad)
    }

    fn gather(
        &mut self,
        eyes: &Eyes,
        placed: &dyn Fn(Entity) -> Option<(f32, f32, f32)>,
        framed: &dyn Fn(f32, f32) -> (f32, f32),
        zoom: f32,
        view: [f32; 4],
    ) {
        self.list.clear();
        self.reach.clear();
        self.named.clear();
        self.ranked.clear();
        #[cfg(feature = "shadows2d")]
        self.worlds.clear();
        let Some(light) = self.light else { return };
        let world = eyes.world();
        const DECLARED: &str = "Lit::declare declared this field with this type";
        let number = |field| world.column_f32(light, field).expect(DECLARED);
        let (energies, ranges, inners, outers) =
            (number("energy"), number("range"), number("inner"), number("outer"));
        let kinds = world.column_str(light, "kind").expect(DECLARED);
        let colors = world.column_i32(light, "color").expect(DECLARED);
        let froms = world.column_i32(light, "from").expect(DECLARED);
        let tos = world.column_i32(light, "to").expect(DECLARED);
        let shadowed = world.column_bool(light, "shadows").expect(DECLARED);
        #[cfg(feature = "normals2d")]
        let heights = number("height");
        let middle = [(view[0] + view[2]) / 2.0, (view[1] + view[3]) / 2.0];
        for (row, entity) in world.entities(light).enumerate().filter(|(_, light)| eyes.see(*light)) {
            let layers = (froms.at(row), tos.at(row));
            self.named.push(layers);
            let kind = match kinds[row].as_str() {
                "spot" => Kind::Spot,
                "ambient" => Kind::Ambient,
                "point" => Kind::Point,
                // `sun` and anything else: refused as the scene loads (`frost check`).
                _ => continue,
            };
            let rgb = colors.at(row) as u32;
            let channel = |shift: u32| f32::from(((rgb >> shift) & 0xff) as u8) / 255.0;
            let energy = energies.at(row).clamp(0.0, 4.0);
            let read = Read {
                kind,
                color: [16, 8, 0].map(|shift| channel(shift) * energy),
                range: ranges.at(row),
                inner: inners.at(row),
                outer: outers.at(row),
                layers,
                shadows: cfg!(feature = "shadows2d") && shadowed.at(row),
                #[cfg(feature = "normals2d")]
                height: heights.at(row),
            };
            if let Some(ranked) = ranked(&read, entity, placed, framed, (zoom, view, middle)) {
                self.ranked.push(ranked);
            }
        }
        // The brightest and nearest first, the lower slot on a tie; the first LIGHTS2D drawn
        // in slot order, the last faded toward the best left out (`lamps::whole`).
        self.ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let left_out = self.ranked.get(LIGHTS2D).map(|ranked| ranked.0);
        frost_profile::count("lights2d.used", self.ranked.len().min(LIGHTS2D) as u64);
        frost_profile::count("lights2d.left_out", self.ranked.len().saturating_sub(LIGHTS2D) as u64);
        self.ranked.truncate(LIGHTS2D);
        #[cfg(feature = "shadows2d")]
        shadows::ration(&mut self.ranked);
        self.ranked.sort_by_key(|ranked| ranked.1);
        for (rank, _, light, layers, reach, _at) in &self.ranked {
            #[cfg(feature = "shadows2d")]
            self.worlds.push(*_at);
            let whole = crate::lamps::whole(*rank, left_out);
            let faded = |c: i32| (f64::from(c) * whole).round() as i32;
            self.list.push(Light2d { color: light.color.map(faded), ..*light });
            self.reach.push((*layers, *reach));
        }
    }

    /// The word of a quad on `layer`: None when no light names the layer, else a bit for
    /// each drawn light that names it and reaches the quad's box (in the frame's units).
    pub(crate) fn word(&self, layer: i32, quad: &Quad) -> Option<u32> {
        if !self.named.iter().any(|&(from, to)| (from..=to).contains(&layer)) {
            return None;
        }
        // The box round the quad, turned or not.
        let (c, s) = (quad.rotation.cos().abs(), quad.rotation.sin().abs());
        let (w, h) = (quad.w.abs(), quad.h.abs());
        let half = [(w * c + h * s) / 2.0, (w * s + h * c) / 2.0];
        let boxed = [quad.x - half[0], quad.y - half[1], quad.x + half[0], quad.y + half[1]];
        let mut word = 0;
        for (at, ((from, to), reach)) in self.reach.iter().enumerate() {
            let meets =
                reach[0] <= boxed[2] && boxed[0] <= reach[2] && reach[1] <= boxed[3] && boxed[1] <= reach[3];
            if (*from..=*to).contains(&layer) && meets {
                word |= 1 << at;
            }
        }
        Some(word)
    }
}

/// A light ready to draw and its rank, slot, layers and the box its reach covers; None
/// when it gives no light or none in view.
fn ranked(
    read: &Read,
    entity: Entity,
    placed: &dyn Fn(Entity) -> Option<(f32, f32, f32)>,
    framed: &dyn Fn(f32, f32) -> (f32, f32),
    (zoom, view, middle): (f32, [f32; 4], [f32; 2]),
) -> Option<Ranked> {
    let whole = |c: f32| (f64::from(c) * 4096.0).round() as i32;
    let color = read.color.map(whole);
    let bright = 0.2126 * f64::from(read.color[0])
        + 0.7152 * f64::from(read.color[1])
        + 0.0722 * f64::from(read.color[2]);
    // Not more than 0, a NaN too, gives nothing.
    if bright.is_nan() || bright <= 0.0 {
        return None;
    }
    let slot = entity.index();
    if read.kind == Kind::Ambient {
        let everywhere = [f32::NEG_INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::INFINITY];
        let light = Light2d {
            at: [0.0; 2],
            reach: 0.0,
            kind: Kind::Ambient,
            color,
            cone: [0; 4],
            shadow: 0,
            #[cfg(feature = "normals2d")]
            height: 0,
        };
        // Above any lamp: an ambient light is in every picture it is in.
        return Some((f64::MAX, slot, light, read.layers, everywhere, [0.0; 3]));
    }
    let (x, y, turn) = placed(entity)?;
    let at = [x, y, read.range];
    let (x, y) = framed(x, y);
    let reach = read.range * zoom;
    if reach.is_nan() || reach <= 0.0 {
        return None;
    }
    let covers = [x - reach, y - reach, x + reach, y + reach];
    if covers[2] < view[0] || covers[0] > view[2] || covers[3] < view[1] || covers[1] > view[3] {
        return None;
    }
    let cone = match read.kind {
        Kind::Spot => {
            let turn = f64::from(turn).to_radians();
            let edge =
                |degrees: f32| frost_core::math::cos(f64::from(degrees.clamp(0.0, 180.0)).to_radians());
            let axis = [frost_core::math::cos(turn), frost_core::math::sin(turn)];
            cone(axis, edge(read.inner), edge(read.outer.max(read.inner)))
        }
        _ => [0; 4],
    };
    let away =
        (f64::from(x - middle[0]).powi(2) + f64::from(y - middle[1]).powi(2)) / f64::from(reach).powi(2);
    let light = Light2d {
        at: [x, y],
        reach,
        kind: read.kind,
        color,
        cone,
        shadow: u8::from(read.shadows),
        // Its height in 1024ths of its reach, which a normal map is lit by: up to four reaches.
        #[cfg(feature = "normals2d")]
        height: (f64::from(read.height) / f64::from(read.range) * 1024.0).round().clamp(0.0, 4096.0) as i32,
    };
    Some((bright / (1.0 + away), slot, light, read.layers, covers, at))
}

impl crate::Renderer {
    /// Declares `Light` in this 2D world, for a game whose scenes give a thing one (the
    /// `lights2d` feature); a game that never asks has no `Light`, and draws as it did.
    pub fn declare_lights(&mut self, world: &mut World) -> Result<(), frost_core::WorldError> {
        self.lit.declare(world)
    }
}
