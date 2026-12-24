//! Camera and lighting queries do not build, expand or sort the scene's geometry.
use super::{flat_lens, Components, Eye, DECLARED, NUMBERS};
use frost_core::{Entity, Eyes, Mat4, Place, World};
use frost_gfx::graph::MATERIALS;
use frost_gfx::{
    Camera, PointLight, Shadow, ShadowFace, SkyView, SpotShadow, View3, CASCADES, LIGHTS, SHADOW_SIDE,
    SPOT_SHADOW_SIDE,
};

/// A spot's cone, as `Components::view` works it out: it shines along its own -z, as the sun
/// does, whole within `inner` degrees of that way, fading to nothing at `outer`. None for a
/// light of another kind.
#[cfg(feature = "baked")]
fn cone_of(kind: &str, place: &Place, inner: f32, outer: f32) -> Option<([f32; 3], f32, f32)> {
    (kind == "spot").then(|| {
        let aim = frost_core::quat::rotate(place.turn, [0.0, 0.0, -1.0]).map(|n| n as f32);
        let outer = outer.clamp(0.0, 179.0);
        let inner = inner.clamp(0.0, outer);
        // The cosine by frost_core's own turn (libm), the same bits in a browser:
        // a turn by d about x holds cos(d/2) and sin(d/2).
        let cosine = |degrees: f32| {
            let [x, _, _, w] = frost_core::quat::turn(0.0, f64::from(degrees), 0.0);
            (w * w - x * x) as f32
        };
        // Equal angles would divide by nothing in the fade: the edge is kept hard.
        let (inner, outer) = (cosine(inner), cosine(outer));
        (aim, inner.max(outer + 1e-5), outer)
    })
}

/// A 3D camera's `place` turned by its `Shake`: its `x` degrees about its own up and its
/// `y` about its own right, so the picture shakes and the camera's `Transform`, what
/// follows it and what a script reads of it do not. With no `Shake`, `place` as it is.
fn shaken(world: &World, camera: Entity, place: Place) -> Place {
    let Some(shake) = world.component(frost_core::SHAKE).filter(|shake| world.has(camera, *shake)) else {
        return place;
    };
    let degrees = |field| match world.get(camera, shake, field) {
        Ok(frost_core::Value::F32(n)) => f64::from(n).to_radians() / 2.0,
        _ => 0.0,
    };
    let (yaw, pitch) = (degrees("x"), degrees("y"));
    if yaw == 0.0 && pitch == 0.0 {
        return place;
    }
    let (sin, cos) = (frost_core::math::sin, frost_core::math::cos);
    let about_up = [0.0, sin(yaw), 0.0, cos(yaw)];
    let about_right = [sin(pitch), 0.0, 0.0, cos(pitch)];
    Place { turn: frost_core::quat::mul(frost_core::quat::mul(place.turn, about_up), about_right), ..place }
}

impl Components {
    /// Every point and spot light of the world as the lit pass would have it, none left
    /// out for being far from the eye: what a bake is lit by.
    #[cfg(feature = "baked")]
    pub(crate) fn every_light(
        &self,
        eyes: &Eyes,
        place_of: &dyn Fn(Entity) -> Option<Place>,
    ) -> Vec<PointLight> {
        let world = eyes.world();
        let kinds = world.column_str(self.light, "kind").expect(DECLARED);
        let colors = world.column_i32(self.light, "color").expect(DECLARED);
        let energies = world.column_f32(self.light, "energy").expect(DECLARED);
        let ranges = world.column_f32(self.light, "range").expect(DECLARED);
        let inners = world.column_f32(self.light, "inner").expect(DECLARED);
        let outers = world.column_f32(self.light, "outer").expect(DECLARED);
        let nights = world.column_bool(self.light, "night").expect(DECLARED);
        let dark = self.dark(eyes);
        let mut lights = Vec::new();
        for (own, entity) in world.entities(self.light).enumerate() {
            let kind = kinds[own].as_str();
            let Some(place) = place_of(entity).filter(|_| kind != "ambient" && kind != "sun") else {
                continue;
            };
            let rgb = colors.at(own) as u32;
            let lit = if nights.at(own) { dark } else { 1.0 };
            let channel =
                |shift: u32| frost_core::linear_of(((rgb >> shift) & 0xff) as u8) * energies.at(own) * lit;
            lights.push(PointLight {
                at: place.at.map(|n| n as f32),
                range: ranges.at(own).max(0.001),
                color: [channel(16), channel(8), channel(0)],
                cone: cone_of(kind, &place, inners.at(own), outers.at(own)),
                // What is baked is what reaches surfaces.
                fog: 0.0,
            });
        }
        lights
    }

    pub(super) fn view(
        &self,
        eyes: &Eyes,
        eye: Option<&Eye>,
        aspect: f32,
        picture_of: &dyn Fn(&str) -> Option<u32>,
        place_of: &dyn Fn(Entity) -> Option<Place>,
        materials: &[String],
    ) -> (View3, Place) {
        let _span = frost_profile::span("render.lighting");
        let world = eyes.world();
        let number = |field| world.column_f32(self.camera, field).expect(DECLARED);
        let (fovs, nears, fars) = (number("fov"), number("near"), number("far"));
        let camera = eyes.camera();
        let lens = camera.and_then(|eye| Some((eye, place_of(eye)?, world.row(eye, self.camera)?)));
        let seen = lens.is_some();
        let camera = lens.as_ref().map(|(_, _, row)| *row);
        let (mut place, mut lens) = match lens {
            Some((entity, place, row)) => {
                (shaken(world, entity, place), (fovs.at(row), nears.at(row), fars.at(row)))
            }
            None => (Place::ORIGIN, (60.0, 0.1, 0.0)),
        };
        if let Some(eye) = eye {
            place = Place { at: eye.at, turn: eye.turn, scale: [1.0; 3] };
            lens = (eye.fov.unwrap_or(lens.0), eye.near.unwrap_or(lens.1), eye.far.unwrap_or(lens.2));
        }
        let (aspect, near, far) = (f64::from(aspect), f64::from(lens.1), f64::from(lens.2));
        let lens = match eye.and_then(|eye| eye.ortho) {
            Some(tall) => flat_lens(f64::from(tall), aspect, near, far),
            None => Mat4::lens(f64::from(lens.0), aspect, near, far),
        };
        let at = place.at.map(|n| n as f32);
        let mut view = View3 { clip: Mat4::seen(&place, lens).0, eye: at, ..View3::default() };
        if let Some(shift) = eye.map(|eye| eye.shift).filter(|shift| *shift != [0.0; 2]) {
            frost_gfx::steady::moved(&mut view.clip, shift);
        }
        // Its lens has a focus, which an eye looked from has not.
        if let Some(row) = camera.filter(|_| eye.is_none()) {
            let on = world.column_str(self.camera, "focus_on").expect(DECLARED)[row].as_str();
            let on = Some(on).filter(|on| !on.is_empty()).and_then(|on| place_of(world.named(on)?));
            view.lens = super::lens::in_focus(
                number("blur").at(row),
                number("focus").at(row),
                on.map(|on| on.at),
                &place,
            );
        }
        // The view model's own lens, from the camera (an eye looked from draws it in the world).
        let held = eyes.one(self.view_model).and_then(|held| world.row(held, self.view_model));
        if let Some(row) = held.filter(|_| seen && eye.is_none()) {
            let fov = world.column_f32(self.view_model, "fov").expect(DECLARED).at(row);
            view.held = Some(Mat4::seen(&place, crate::viewmodel::lens(f64::from(fov), aspect)).0);
        }
        let numbers = NUMBERS.map(|field| world.column_f32(self.material, field).expect(DECLARED));
        for (at, name) in materials.iter().enumerate().take(MATERIALS) {
            // The lowest slot gives the numbers (entities come in slot order).
            if let Some(row) = self.givers(world).position(|(_, of)| of == name) {
                view.materials[at] = numbers.map(|column| column.at(row));
            }
        }

        let kinds = world.column_str(self.light, "kind").expect(DECLARED);
        let colors = world.column_i32(self.light, "color").expect(DECLARED);
        let energies = world.column_f32(self.light, "energy").expect(DECLARED);
        let ranges = world.column_f32(self.light, "range").expect(DECLARED);
        let inners = world.column_f32(self.light, "inner").expect(DECLARED);
        let outers = world.column_f32(self.light, "outer").expect(DECLARED);
        // No light casts a shadow in a game drawn without them (`[render] shadows = false`).
        let casts = world.column_bool(self.light, "shadows").expect(DECLARED);
        let casts = |row: usize| self.shadows > 0 && casts.at(row);
        let fogs = world.column_f32(self.light, "fog").expect(DECLARED);
        let nights = world.column_bool(self.light, "night").expect(DECLARED);
        // How much a lamp that says `night` shines: all once the Sky's sun is down, none while
        // it is up (1 with no Sky). Of the picture only: its `energy` stays as written.
        let dark = self.dark(eyes);
        // Where the eye is, the way it looks and what it sees: what the sun's shadows are
        // cast around.
        let (eye_at, ahead) = (place.at, frost_core::quat::rotate(place.turn, [0.0, 0.0, -1.0]));
        let sight = Sight { at: eye_at, ahead, lens, near, far };
        let splits = world.column_i32(self.light, "cascades").expect(DECLARED);
        let mut lights: Vec<(u32, PointLight, Option<Shadow>, usize, Place)> = Vec::new();
        for (own, entity) in world.entities(self.light).enumerate().filter(|(_, light)| eyes.see(*light)) {
            let rgb = colors.at(own) as u32;
            // In linear light, as the lit body adds it.
            let lit =
                if nights.at(own) && kinds[own] != "ambient" && kinds[own] != "sun" { dark } else { 1.0 };
            let channel =
                |shift: u32| frost_core::linear_of(((rgb >> shift) & 0xff) as u8) * energies.at(own) * lit;
            let color = [channel(16), channel(8), channel(0)];
            match kinds[own].as_str() {
                "ambient" => (0..3).for_each(|c| view.ambient[c] += color[c]),
                "sun" => {
                    // A sun shines along its own -z: with no turn, away from the viewer.
                    let turn = place_of(entity).map_or(Place::ORIGIN.turn, |place| place.turn);
                    let shines = frost_core::quat::rotate(turn, [0.0, 0.0, -1.0]);
                    view.sun = shines.map(|n| n as f32);
                    view.sun_color = color;
                    view.shadow = None;
                    view.cascades = [None; CASCADES];
                    if casts(own) {
                        sun_shadows(
                            turn,
                            &sight,
                            ranges.at(own),
                            splits.at(own).min(self.shadows),
                            &mut view,
                        );
                    }
                }
                kind => {
                    let Some(place) = place_of(entity) else { continue };
                    let at = place.at.map(|n| n as f32);
                    // A spot shines along its own -z, as the sun does, in a cone: whole
                    // within `inner` degrees of that way, fading to nothing at `outer`.
                    let cone = (kind == "spot").then(|| {
                        let aim = frost_core::quat::rotate(place.turn, [0.0, 0.0, -1.0]).map(|n| n as f32);
                        let outer = outers.at(own).clamp(0.0, 179.0);
                        let inner = inners.at(own).clamp(0.0, outer);
                        // The cosine by frost_core's own turn (libm), the same bits in a browser:
                        // a turn by d about x holds cos(d/2) and sin(d/2).
                        let cosine = |degrees: f32| {
                            let [x, _, _, w] = frost_core::quat::turn(0.0, f64::from(degrees), 0.0);
                            (w * w - x * x) as f32
                        };
                        // Equal angles would divide by nothing in the fade: the edge is kept hard.
                        let (inner, outer) = (cosine(inner), cosine(outer));
                        (aim, inner.max(outer + 1e-5), outer)
                    });
                    let range = ranges.at(own).max(0.001);
                    let shadow = (kind == "spot" && casts(own))
                        .then(|| spot_shadow(&place, outers.at(own), range))
                        .flatten();
                    let fog = crate::lamps::in_fog(fogs.at(own));
                    let light = PointLight { at, range, color, cone, fog };
                    lights.push((entity.index(), light, shadow, own, place));
                }
            }
        }
        // Of the point and spot lights, those that give what the eye sees the most light,
        // the last of them dimmed as they near the best one left out (`lamps.rs`): the
        // strongest in the view's block, the rest past them, each in slot order.
        let given: Vec<(u32, PointLight)> = lights.iter().map(|(slot, light, ..)| (*slot, *light)).collect();
        #[cfg(feature = "3d")]
        let most = self.lights;
        #[cfg(not(feature = "3d"))]
        let most = LIGHTS;
        let drawn = crate::lamps::chosen(&given, &view.clip, eye_at, most);
        #[cfg(feature = "3d")]
        let drawn = {
            let mut drawn = drawn;
            let more = drawn.split_off(drawn.len().min(LIGHTS));
            view.more = more
                .iter()
                .map(|&(at, whole, _)| {
                    let (slot, light, ..) = &lights[at];
                    (*slot, PointLight { color: light.color.map(|c| c * whole), ..*light })
                })
                .collect();
            drawn
        };
        for (i, &(at, whole, _)) in drawn.iter().enumerate() {
            let (slot, light, shadow, row, _) = &lights[at];
            if view.spot_shadow.is_none() {
                view.spot_shadow = shadow.map(|shadow| SpotShadow { light: i as u32, shadow });
                if shadow.is_some() {
                    let cookies = world.column_str(self.light, "cookie").expect(DECLARED);
                    view.cookie = picture_of(&cookies[*row]);
                }
            }
            view.lights[i] = PointLight { color: light.color.map(|c| c * whole), ..*light };
            view.given_by[i] = *slot;
        }
        view.count = drawn.len() as u32;
        // The other drawn lights that cast shadows, in the atlas (`casting.rs`).
        let mut wants = Vec::new();
        for (i, &(at, _, rank)) in drawn.iter().enumerate() {
            let (slot, light, _, row, place) = &lights[at];
            let own_map = view.spot_shadow.is_some_and(|spot| spot.light == i as u32);
            if !casts(*row) || own_map {
                continue;
            }
            let point = kinds[*row] != "spot";
            let outer = outers.at(*row);
            let want = crate::casting::Want {
                index: i,
                slot: *slot,
                rank,
                point,
                place: *place,
                outer,
                range: light.range,
            };
            wants.push(want);
        }
        crate::casting::fill(&mut wants, &mut view);
        self.sky(eyes, &place, &sight, &mut view);
        if view.sky.is_none() {
            view.fog = crate::fog::read(eyes, self.fog);
        }
        let wind = crate::sky::wind(eyes);
        view.wind = [wind.x, wind.z, wind.gusts];
        (view, place)
    }

    /// The row of the `Sky` that `eyes` see, when there is one.
    pub(crate) fn sky_row(&self, eyes: &Eyes) -> Option<usize> {
        eyes.one(self.sky).and_then(|sky| eyes.world().row(sky, self.sky))
    }

    /// How dark that Sky makes it, from 0 by day to 1 by night: what a lamp that says
    /// `night` shines by. 1 with no Sky.
    fn dark(&self, eyes: &Eyes) -> f32 {
        let world = eyes.world();
        let times = world.column_f32(self.sky, "time").expect(DECLARED);
        let turns = world.column_f32(self.sky, "turn").expect(DECLARED);
        self.sky_row(eyes).map_or(1.0, |row| crate::sky::dark(times.at(row), turns.at(row)))
    }

    /// The `Sky` that `eyes` see, when there is one: its sun is the view's (in place of a
    /// `Light` of kind "sun"), its light is added to what is everywhere, and the sky pass
    /// draws it as the eye at `place` with `sight`'s lens sees it.
    /// When it says `shadows`, its sun casts them as a sun `Light`'s do, around what the
    /// eye at `place` sees (`sight`); when not, none are cast (a sun `Light` is not used).
    fn sky(&self, eyes: &Eyes, place: &Place, sight: &Sight, view: &mut View3) {
        let world = eyes.world();
        let lens = &sight.lens;
        let times = world.column_f32(self.sky, "time").expect(DECLARED);
        let turns = world.column_f32(self.sky, "turn").expect(DECLARED);
        let casts = world.column_bool(self.sky, "shadows").expect(DECLARED);
        let casts = |row: usize| self.shadows > 0 && casts.at(row);
        let (hazes, fars) = (
            world.column_f32(self.sky, "haze").expect(DECLARED),
            world.column_f32(self.sky, "haze_far").expect(DECLARED),
        );
        let (fogs, fog_heights) = (
            world.column_f32(self.sky, "fog").expect(DECLARED),
            world.column_f32(self.sky, "fog_height").expect(DECLARED),
        );
        let reaches = world.column_f32(self.sky, "reach").expect(DECLARED);
        let splits = world.column_i32(self.sky, "cascades").expect(DECLARED);
        let Some(row) = self.sky_row(eyes) else { return };
        let day = crate::sky::day(times.at(row), turns.at(row));
        // The sun's turn: the one whose -z is the way it shines (a light looks along its -z).
        let [x, y, z] = day.shines;
        let turn = frost_core::quat::look(-x, -y, -z);
        view.shadow = None;
        view.cascades = [None; CASCADES];
        if casts(row) {
            sun_shadows(turn, sight, reaches.at(row), splits.at(row).min(self.shadows), view);
        }
        view.haze = (fars.at(row) > hazes.at(row)).then_some([hazes.at(row), fars.at(row)]);
        // Its ground fog, met past the haze's start: none at 0 (or a number that is not one).
        let (fog, fog_height) = (fogs.at(row), fog_heights.at(row));
        view.ground_fog = (fog.is_finite() && fog > 0.0 && fog_height.is_finite()).then_some([
            fog,
            fog_height.max(0.01),
            hazes.at(row).max(0.0),
        ]);
        view.sun = day.shines.map(|n| n as f32);
        view.sun_color = day.light;
        (0..3).for_each(|c| view.ambient[c] += day.ambient[c]);
        let along = |v: [f64; 3], by: f64| frost_core::quat::rotate(place.turn, v).map(|n| (n * by) as f32);
        let reach = |n: f64| if n != 0.0 { 1.0 / n.abs() } else { 1.0 };
        view.sky = Some(SkyView {
            ahead: along([0.0, 0.0, -1.0], 1.0),
            right: along([1.0, 0.0, 0.0], reach(lens[0])),
            up: along([0.0, 1.0, 0.0], reach(lens[5])),
            zenith: day.zenith,
            horizon: day.horizon,
            ground: day.ground,
            towards: day.towards.map(|n| n as f32),
            glow: day.glow,
        });
    }
}

// A square perspective map encloses the circular cone. A hemisphere or wider cannot
// fit one perspective map; leave such spots unshadowed rather than clip their light.
pub(super) fn spot_shadow(place: &Place, outer: f32, range: f32) -> Option<Shadow> {
    crate::casting::perspective(place, outer, range, SPOT_SHADOW_SIDE)
}

/// What the eye sees, which the sun's shadows are cast around: where it is, the way it
/// looks (one long), its lens and the distances of its near and far planes (0: none).
pub(super) struct Sight {
    pub(super) at: [f64; 3],
    pub(super) ahead: [f64; 3],
    pub(super) lens: [f64; 16],
    pub(super) near: f64,
    pub(super) far: f64,
}

/// How a sun turned by `turn` casts its shadows around what `sight` sees, `reach` long,
/// into `view`. One map (`cascades` 1, or an eye with no perspective): of the ball `reach`
/// units round the point `reach` ahead of the eye, all of the map's pixels. More: the
/// same `2 × reach` ahead (no further than the far plane) split into that many cascades
/// (at most [`CASCADES`]), each reaching three times as far as the one before, each a
/// square of half the map round the ball that holds its slice of what the eye sees. A
/// ball's size is the same whichever way the eye turns, and its middle is moved to a
/// whole pixel of its square, so a shadow's edge does not crawl as the eye moves or turns.
pub(super) fn sun_shadows(turn: [f64; 4], sight: &Sight, reach: f32, cascades: i32, view: &mut View3) {
    let reach = f64::from(reach.max(0.01));
    let shines = frost_core::quat::rotate(turn, [0.0, 0.0, -1.0]);
    let perspective = sight.lens[11] != 0.0;
    let count = cascades.clamp(1, CASCADES as i32) as usize;
    if count == 1 || !perspective {
        let middle: [f64; 3] = std::array::from_fn(|axis| sight.at[axis] + sight.ahead[axis] * reach);
        view.shadow = Some(sun_map(turn, shines, middle, reach, (2.0 * reach, 4.0 * reach), SHADOW_SIDE));
        return;
    }
    // How far from the middle of the picture its corner is, for each unit ahead.
    let slant = (1.0 / (sight.lens[0] * sight.lens[0]) + 1.0 / (sight.lens[5] * sight.lens[5])).sqrt();
    let end = if sight.far > sight.near { (2.0 * reach).min(sight.far) } else { 2.0 * reach };
    let ends: Vec<f64> = (0..count).map(|k| end / 3f64.powi((count - 1 - k) as i32)).collect();
    // The ball round the slice from `a` to `b` ahead: its middle `along` ahead, as near the
    // nearer corners as the farther ones, or at the farther corners' middle when that is nearer.
    let ball = |a: f64, b: f64| {
        let along = ((a + b) * (1.0 + slant * slant) / 2.0).min(b);
        let radius = ((b - along) * (b - along) + b * b * slant * slant).sqrt();
        (along, radius)
    };
    let last = ball(ends[count - 2], ends[count - 1]).1;
    let side = SHADOW_SIDE / 2;
    let (right, up) =
        (frost_core::quat::rotate(turn, [1.0, 0.0, 0.0]), frost_core::quat::rotate(turn, [0.0, 1.0, 0.0]));
    for k in 0..count {
        let start = if k == 0 { sight.near.max(0.0) } else { ends[k - 1] };
        let (along, radius) = ball(start, ends[k]);
        let mut middle: [f64; 3] = std::array::from_fn(|axis| sight.at[axis] + sight.ahead[axis] * along);
        // To a whole pixel across and up the square.
        let pixel = 2.0 * radius / f64::from(side);
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let snap = |n: f64| (n / pixel).round() * pixel - n;
        let (x, y) = (snap(dot(middle, right)), snap(dot(middle, up)));
        middle = std::array::from_fn(|axis| middle[axis] + right[axis] * x + up[axis] * y);
        // Every cascade sees as far towards the sun as the last one does, so a tall thing
        // beyond a near cascade's ball still casts into it.
        let shadow = sun_map(turn, shines, middle, radius, (last + radius, last + 3.0 * radius), side);
        let at = [(k as u32 % 2) * side, (k as u32 / 2) * side];
        view.cascades[k] = Some(ShadowFace { shadow, at, side });
    }
    view.shadow = view.cascades[0].map(|cascade| cascade.shadow);
}

/// A sun's map, `side` pixels square, of the ball `radius` round `middle`, seen with no
/// perspective along `shines` from `before` the middle, `deep` units deep.
fn sun_map(
    turn: [f64; 4],
    shines: [f64; 3],
    middle: [f64; 3],
    radius: f64,
    (before, deep): (f64, f64),
    side: u32,
) -> Shadow {
    let from: [f64; 3] = std::array::from_fn(|axis| middle[axis] - shines[axis] * before);
    let lens = flat_lens(2.0 * radius, 1.0, 0.0, deep);
    let clip = Mat4::seen(&Place { at: from, turn, scale: [1.0; 3] }, lens).0;
    // A pixel of the map, in world units: a point is lifted a pixel and a half off its
    // surface, and may be half a pixel's depth nearer the sun than the map and lit.
    let pixel = 2.0 * radius / f64::from(side);
    Shadow { clip, lift: (1.5 * pixel) as f32, bias: (0.5 * pixel / deep) as f32 }
}

impl crate::Renderer {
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
}

#[cfg(test)]
mod shake_tests {
    use super::*;

    #[test]
    fn a_shaken_camera_turns_its_picture_by_its_shake_in_degrees_and_nothing_else() {
        let mut world = World::new();
        let shake = world.declare(frost_core::shake_schema()).unwrap();
        let (still, camera) = (world.spawn(), world.spawn());
        let place = Place { at: [1.0, 2.0, 3.0], ..Place::ORIGIN };
        assert_eq!(shaken(&world, still, place).turn, place.turn, "no Shake: as it is");
        world.insert(camera, shake).unwrap();
        assert_eq!(shaken(&world, camera, place).turn, place.turn, "no trauma: as it is");
        world.set(camera, shake, "x", frost_core::Value::F32(2.0)).unwrap();
        let turned = shaken(&world, camera, place);
        assert_eq!(turned.at, place.at, "it turns, never moves");
        let ahead = frost_core::quat::rotate(turned.turn, [0.0, 0.0, -1.0]);
        let yaw = frost_core::math::atan2(-ahead[0], -ahead[2]).to_degrees();
        assert!((yaw - 2.0).abs() < 1e-9 && ahead[1].abs() < 1e-12, "two degrees left: {ahead:?}");
    }
}
