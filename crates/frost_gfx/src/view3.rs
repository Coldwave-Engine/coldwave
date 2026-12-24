//! How a frame's meshes are seen and lit: the view, its lights and their shadows, as plain
//! data, and the bytes the view's uniform block takes. Nothing here touches the graphics
//! backend.

use crate::stage::MATERIALS;

/// A light at a point, fading to nothing at its range: every way, or a spot's cone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointLight {
    /// Where it is.
    pub at: [f32; 3],
    /// How far it reaches.
    pub range: f32,
    /// Its colour times its energy.
    pub color: [f32; 3],
    /// A spot's cone: the way it shines (one long), and the cosines of the angles from
    /// that way within which it shines whole (inner) and out of which not at all (outer).
    /// None: every way.
    pub cone: Option<([f32; 3], f32, f32)>,
    /// How much light it gives the fog within its range, times what fog that thick sends on
    /// to the eye (`shaders/fog_light.wgsl`); 0: none. Drawn by a game whose graph says so
    /// ([`crate::Raster::fog_lights`]).
    pub fog: f32,
}

impl Default for PointLight {
    fn default() -> Self {
        Self { at: [0.0; 3], range: 0.0, color: [0.0; 3], cone: None, fog: 0.0 }
    }
}

impl PointLight {
    /// How far from a light that reaches `range` its shadow begins, drawn (`frost_render`'s
    /// `casting.rs`) and traced for the light it bounces (its `bake/`) alike: a hundredth of
    /// the range, so the bulb drawn round a lamp shuts in none of its light.
    pub fn shadow_from(range: f32) -> f64 {
        f64::from(range) / 100.0
    }
}

/// How many point and spot lights the meshes are lit by in the view's own block, the
/// strongest of a frame: the renderer picks them each frame from the world's, those that
/// give what the eye sees the most light. Shadows are cast by these alone.
pub const LIGHTS: usize = 16;

/// How many more a frame is lit by at most, past the [`LIGHTS`] strongest
/// ([`View3::more`]): unshadowed, each pixel adding those whose reach meets its cell of
/// the view (`grid.rs`).
pub const MORE_LIGHTS: usize = 128;

/// How many point and spot lights a frame is lit by at most: the strongest, and more.
pub const MOST_LIGHTS: usize = LIGHTS + MORE_LIGHTS;

/// How the meshes are seen and lit: the matrix from the world to clip space, the light
/// that is everywhere, the sun, and up to [`LIGHTS`] point and spot lights.
#[derive(Clone, Debug, PartialEq)]
pub struct View3 {
    /// The world to clip space, its columns one after another, depth reversed (1 near).
    pub clip: [f32; 16],
    /// The light that is everywhere.
    pub ambient: [f32; 3],
    /// The direction the sun shines in.
    pub sun: [f32; 3],
    /// The sun's colour times its energy.
    pub sun_color: [f32; 3],
    /// The point lights; the first `count` are lit.
    pub lights: [PointLight; LIGHTS],
    /// How many of `lights` are lit.
    pub count: u32,
    /// Which entity each of `lights` was made from, by its slot (`u32::MAX` for none):
    /// not drawn, for a tool that names the lights of a pixel.
    pub given_by: [u32; LIGHTS],
    /// The lights past the strongest [`LIGHTS`], in slot order, each with the slot of the
    /// entity it was made from: at most [`MORE_LIGHTS`], unshadowed. Empty in a frame with
    /// no more than [`LIGHTS`], which draws as if this were not. Only in a program that
    /// draws 3D (the `3d` feature): a 2D game's view holds none of it.
    #[cfg(feature = "3d")]
    pub more: Vec<(u32, PointLight)>,
    /// Each material's sixteen numbers, in the graph's order: the first eight its functions
    /// are handed (`p`), the next eight what they read by `more()`.
    pub materials: [[f32; 16]; MATERIALS],
    /// Where the eye is, in the world: what a surface's shine is seen from.
    pub eye: [f32; 3],
    /// How many pixels of the target a unit across spans at one unit ahead of the eye:
    /// what a ground's layers pick the level of their pictures by. Set as the frame is
    /// drawn, from the target's height; 0 before.
    pub pixels: f32,
    /// How much of clip space one unit of the frame spans (a pixel of it at its own
    /// size), across and up, and how much of the world it spans one unit ahead of the eye
    /// (anywhere, with no perspective): what an outline's width is measured in
    /// (`outlines.rs`). Last, how many of those units tall the picture is; as the frame is
    /// drawn that becomes how many pixels of the picture one of them is, from the height
    /// drawn into, so the line is hidden by what the picture's own pixels say.
    pub frame_pixel: [f32; 4],
    /// The seconds of the step drawn (its steps times the length of one), which a
    /// material reads by `clock()`: the step's, so a frame put back draws the same.
    pub clock: f32,
    /// The wind (`frost_core::Wind`): its mean velocity over x and z (metres a second) and
    /// how gusty it is, 0 to 1, which grass and a swaying scatter read
    /// (`shaders/view.wgsl`'s `wind_at`).
    pub wind: [f32; 3],
    /// The height of the flat mirror's plane a pass of meshes reads (`Graph::mirrored`),
    /// which the runner gives a frame whose graph has one: only what lies in it reads it.
    #[cfg(feature = "mirror")]
    pub mirror: Option<f32>,
    /// The sun's shadows, when it casts them: its one map, or the nearest of its
    /// `cascades`.
    pub shadow: Option<Shadow>,
    /// The sun's map split into cascades, nearest first, each in its square of the map
    /// ([`SHADOW_SIDE`] across): a point takes its shadow from the nearest that holds it,
    /// fading into the next over that one's edge, and into none past the last. All None:
    /// `shadow` is one map, the whole of it.
    pub cascades: [Option<ShadowFace>; CASCADES],
    /// One spot light's perspective shadow map, independent of the sun.
    pub spot_shadow: Option<SpotShadow>,
    /// The selected spot's cookie: index in the frame's pictures, or none.
    pub cookie: Option<u32>,
    /// Each material's own pictures (`MaterialSpec::pictures`), then past [`MATERIALS`] each
    /// of the game's own effects' (`EffectSpec::pictures`), as the frame's pictures'
    /// numbers, one more than their place (0: none, read as white).
    pub pictures: [[u32; crate::stage::PICTURES]; crate::stage::OWNERS],
    /// Each of `lights` that casts shadows from the shadow atlas: its first face there,
    /// how many (6 for a point, 1 for a spot) and how much of its shadow is drawn (1, but
    /// less as it nears the best one left out of the atlas). None for one that casts none.
    pub light_shadows: [Option<LightShadow>; LIGHTS],
    /// The shadow atlas's faces ([`ATLAS_SIDE`] square): each one perspective map of a
    /// light, drawn into its square of the atlas.
    pub faces: [Option<ShadowFace>; ATLAS_FACES],
    /// What a pass that draws the sky draws; None: nothing.
    pub sky: Option<SkyView>,
    /// Physical or pictured sky, absent for the legacy gradient.
    pub atmosphere: Option<std::sync::Arc<crate::SkyData>>,
    /// The game's baked light (`[render.baked]`), read in place of the light that is
    /// everywhere by a game whose pipelines were made for it; None: none.
    #[cfg(feature = "baked")]
    pub baked: Option<std::sync::Arc<crate::Baked>>,
    /// The haze: from how far from the eye the meshes fade into the sky's horizon, and
    /// how far they are all horizon; None: none.
    pub haze: Option<[f32; 2]>,
    /// Without a sky: sRGB fog colour and exponential-squared density per world unit.
    pub fog: Option<[f32; 4]>,
    /// What the frame is cleared to, sRGB from 0 to 1, set as it is drawn: what shows behind
    /// the light lamps give that fog where nothing is drawn (`fog_light.rs`).
    pub background: [f32; 3],
    /// With a sky: its ground fog, how thick it is at y = 0 (per world unit), the height
    /// over which it thins by e, and how far from the eye it starts (the haze's start).
    /// None: none (`Sky.fog` 0).
    pub ground_fog: Option<[f32; 3]>,
    /// A view model's clip ([`crate::Batch::held`]): the world to clip space through its
    /// own lens, its depth reversed over the whole range, drawn after a depth reset. None: none.
    pub held: Option<[f32; 16]>,
    /// The camera's lens: how many units ahead what is in focus is, and how wide the blur of
    /// what is very far is, a share of the picture's height (`focused.rs`). None: all is sharp.
    /// Drawn by a graph with its passes ([`crate::graph::Graph::lensed`]).
    pub lens: Option<[f32; 2]>,
    /// The frame `taa` kept, which the runner gives a frame whose graph has `taa`
    /// (`steady.rs`): what a distance pass finds each surface's motion from. None: none.
    pub before: Option<Before>,
}

/// The frame `taa` kept, as the meshes' view gives it (`shaders/view.wgsl`'s `before` and
/// `moved`): its world to clip space, not moved aside; how far this frame is moved aside in
/// clip space ([`crate::steady::jitter`]); and how many seconds before this frame's clock
/// that frame's read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Before {
    /// The world to clip space then, its columns one after another.
    pub clip: [f32; 16],
    /// How far this frame is moved aside, in clip space across and up.
    pub aside: [f32; 2],
    /// How many seconds before this frame's clock that frame's read.
    pub ago: f32,
    /// Whether `taa` holds a picture of that frame (not in the first frame after a cut), in
    /// which screen-space reflections are traced (`ssr.rs`).
    pub kept: bool,
    /// The clip its view model was seen through, not moved aside. None: it had none.
    pub held: Option<[f32; 16]>,
    /// Where what moved since then is written, in texels from the frame's first joint on
    /// (`run/moves.rs`).
    pub moves: u32,
}

/// The sky as a pass that draws it sees it: the ray through a pixel at clip `x, y` of the
/// target is `ahead + x * right + y * up`, and three colours and the sun's glow, as sRGB
/// from 0 to 1, are mixed along it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SkyView {
    /// Where the eye looks, one unit long.
    pub ahead: [f32; 3],
    /// Half the target across, and up, at one unit ahead.
    pub right: [f32; 3],
    /// See `right`.
    pub up: [f32; 3],
    /// The colour straight up.
    pub zenith: [f32; 3],
    /// The colour at the horizon.
    pub horizon: [f32; 3],
    /// The colour straight down, under the horizon.
    pub ground: [f32; 3],
    /// Towards the sun, one unit long.
    pub towards: [f32; 3],
    /// The sun's disc and halo: their colour times how strongly they show.
    pub glow: [f32; 3],
}

/// How shadows are cast: one depth map from a light, drawn before the lit pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// The world to the map's clip space, its columns one after another, depth reversed
    /// (1 nearest the light). Orthographic for the sun, perspective for a spot.
    pub clip: [f32; 16],
    /// How far a point is lifted off its surface, along its normal, before it is looked
    /// up in the map, in world units: so a surface does not shadow itself.
    pub lift: f32,
    /// How much nearer the sun than the map says a point may be and still be lit, in the
    /// map's depth.
    pub bias: f32,
}

/// The one spot whose shadow map is read by the lit pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpotShadow {
    /// Index in `View3::lights`, below [`LIGHTS`].
    pub light: u32,
    /// Perspective world-to-clip transform and receiver bias. Its `lift` is for each
    /// unit of distance along the cone, where a pixel of the map is that much wider.
    pub shadow: Shadow,
}

/// Pixels the spot shadow map is across and down.
pub const SPOT_SHADOW_SIDE: u32 = 1024;

/// Pixels the shadow atlas is across and down: on every device the same, the size
/// WebGL2 promises.
pub const ATLAS_SIDE: u32 = 2048;

/// How many faces the shadow atlas holds at most: a point light's six, a spot's one.
pub const ATLAS_FACES: usize = 16;

/// A light's shadow in the atlas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightShadow {
    /// Its first face among [`View3::faces`].
    pub first: u32,
    /// How many faces: 6 for a point light (+x, -x, +y, -y, +z, -z), 1 for a spot.
    pub faces: u32,
    /// How much of its shadow is drawn, 0 to 1.
    pub strength: f32,
}

/// One face of the shadow atlas: a perspective map from a light, in a square of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowFace {
    /// Its matrix, lift and bias, as a spot's map has them.
    pub shadow: Shadow,
    /// Its square's corner in the atlas, in pixels, x then y from the top.
    pub at: [u32; 2],
    /// Its square's side in pixels.
    pub side: u32,
}

impl ShadowFace {
    /// The face as `shaders/view.wgsl`'s `Face` reads it, in a map `side` pixels across.
    fn floats(&self, side: u32) -> [f32; 24] {
        let side = side as f32;
        let mut out = [0.0; 24];
        out[..16].copy_from_slice(&self.shadow.clip);
        out[16..].copy_from_slice(&[
            self.at[0] as f32 / side,
            self.at[1] as f32 / side,
            self.side as f32 / side,
            self.shadow.lift,
            self.shadow.bias,
            1.0 / side,
            0.0,
            0.0,
        ]);
        out
    }
}

/// Pixels the shadow map is across and down.
pub const SHADOW_SIDE: u32 = 2048;

/// How many cascades the sun's map is split into at most: four squares of half its side.
pub const CASCADES: usize = 4;

impl Default for View3 {
    fn default() -> Self {
        let mut clip = [0.0; 16];
        (clip[0], clip[5], clip[10], clip[15]) = (1.0, 1.0, 1.0, 1.0);
        Self {
            clip,
            ambient: [0.0; 3],
            sun: [0.0, -1.0, 0.0],
            sun_color: [0.0; 3],
            lights: [PointLight::default(); LIGHTS],
            count: 0,
            given_by: [u32::MAX; LIGHTS],
            #[cfg(feature = "3d")]
            more: Vec::new(),
            materials: [[0.0; 16]; MATERIALS],
            eye: [0.0; 3],
            pixels: 0.0,
            frame_pixel: [0.0; 4],
            clock: 0.0,
            wind: [0.0; 3],
            #[cfg(feature = "mirror")]
            mirror: None,
            sky: None,
            atmosphere: None,
            #[cfg(feature = "baked")]
            baked: None,
            haze: None,
            fog: None,
            background: [0.0; 3],
            ground_fog: None,
            shadow: None,
            cascades: [None; CASCADES],
            spot_shadow: None,
            cookie: None,
            pictures: [[0; crate::stage::PICTURES]; crate::stage::OWNERS],
            light_shadows: [None; LIGHTS],
            faces: [None; ATLAS_FACES],
            held: None,
            lens: None,
            before: None,
        }
    }
}

impl View3 {
    /// Every map the sun casts into: its one, or each of its cascades.
    pub fn sun_maps(&self) -> impl Iterator<Item = Shadow> + '_ {
        let split = self.cascades[0].is_some();
        let one = self.shadow.filter(|_| !split);
        one.into_iter().chain(self.cascades.iter().flatten().map(|cascade| cascade.shadow))
    }

    /// The view over a frame cleared to `clear`.
    pub(crate) fn over(&self, clear: crate::Color) -> Self {
        let background = [clear.r, clear.g, clear.b].map(|byte| f32::from(byte) / 255.0);
        Self { background, ..self.clone() }
    }

    /// Whether a lamp gives the fog light ([`PointLight::fog`]).
    pub(crate) fn lamps_light_fog(&self) -> bool {
        let mut strongest = self.lights.iter().take(self.count as usize);
        #[cfg(feature = "3d")]
        if self.more.iter().any(|(_, light)| light.fog > 0.0) {
            return true;
        }
        strongest.any(|light| light.fog > 0.0)
    }

    /// Whether a lamp lights a [`View3::fog`], which has no sky behind it.
    pub(crate) fn lights_fog(&self) -> bool {
        self.sky.is_none() && self.fog.is_some() && self.lamps_light_fog()
    }

    /// The view's uniform block as `shaders/view.wgsl` reads it.
    pub(crate) fn uniform(&self) -> Vec<u8> {
        self.block(false)
    }

    /// The block of a view model's view ([`View3::held`]): its clip in place of the
    /// world's, and `clock.y` 1, which reads no ambient occlusion and no physical sky's air
    /// (`occlusion.wgsl`'s `open`, `fog.wgsl`'s `sky_fog`). Its haze and fog are none, and
    /// so is the light lamps give the fog.
    pub(crate) fn held_uniform(&self, clip: [f32; 16]) -> Vec<u8> {
        let before = self.before.map(|before| {
            // Through its own lens in that frame; none then, and it is new in this one.
            Before { clip: before.held.unwrap_or(before.clip), ..before }
        });
        Self { clip, haze: None, fog: None, ground_fog: None, before, ..self.clone() }.block(true)
    }

    fn block(&self, held: bool) -> Vec<u8> {
        let mut floats: Vec<f32> = self.clip.to_vec();
        let three = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
        floats.extend(three(self.sun, 0.0));
        floats.extend(three(self.sun_color, 0.0));
        floats.extend(three(self.ambient, self.count.min(LIGHTS as u32) as f32));
        for light in &self.lights {
            floats.extend(light_floats(light));
        }
        floats.extend(self.materials.iter().flatten());
        floats.extend(three(self.eye, self.pixels));
        // The sky's vectors, the first with a w of 1 when there is a sky.
        let mut sky = self.sky.unwrap_or_default();
        let fog = self.fog.filter(|fog| self.sky.is_none() && fog[3].is_finite() && fog[3] > 0.0);
        if let Some([r, g, b, _]) = fog {
            sky.horizon = [r, g, b];
            // Behind the light lamps give the fog, in the zenith's place.
            if self.lights_fog() {
                sky.zenith = self.background;
            }
        }
        floats.extend(three(sky.ahead, if self.sky.is_some() { 1.0 } else { 0.0 }));
        // The ground fog rides in three of their spare `w`s: its start, thickness and height
        // (`fog.wgsl`'s `ground_fog`); zeros, which it reads as none, without one.
        let [thick, height, start] = self.ground_fog.filter(|_| self.sky.is_some()).unwrap_or([0.0; 3]);
        let spare = [0.0, 0.0, start, thick, height, 0.0, 0.0];
        for (vector, w) in [sky.right, sky.up, sky.zenith, sky.horizon, sky.ground, sky.towards, sky.glow]
            .into_iter()
            .zip(spare)
        {
            floats.extend(three(vector, w));
        }
        // With no shadows the map is never read: the matrix and its numbers are 0.
        match &self.shadow {
            Some(shadow) => {
                floats.extend(shadow.clip);
                floats.extend([1.0, shadow.lift, 1.0 / SHADOW_SIDE as f32, shadow.bias]);
            }
            None => floats.extend([0.0; 20]),
        }
        // Each cascade as an atlas face is, in the sun's map.
        for cascade in &self.cascades {
            floats.extend(cascade.map_or([0.0; 24], |face| face.floats(SHADOW_SIDE)));
        }
        // The haze: where it starts and is whole, and 1 when there is one.
        let [start, end] = self.haze.unwrap_or([0.0; 2]);
        let haze = match fog {
            Some(fog) => [fog[3], 0.0, 2.0],
            None => [start, end, if self.haze.is_some() { 1.0 } else { 0.0 }],
        };
        floats.extend([haze[0], haze[1], haze[2], if self.cookie.is_some() { 1.0 } else { 0.0 }]);
        match self.spot_shadow {
            Some(spot) => {
                floats.extend(spot.shadow.clip);
                floats.extend([
                    spot.light as f32 + 1.0,
                    spot.shadow.lift,
                    1.0 / SPOT_SHADOW_SIDE as f32,
                    spot.shadow.bias,
                ]);
            }
            None => floats.extend([0.0; 20]),
        }
        // How many lights cast into the atlas and the rows the physical sky's atlas takes
        // atop the frame's floats (`skin::sky_rows`), then 1 when a lamp gives the fog light;
        // and where what moved since the frame `taa` kept begins (`run/moves.rs`);
        // then each light's shadow in the atlas: its first face plus one (0: none), how many,
        // and how much of it is drawn.
        let casting = self.light_shadows.iter().filter(|shadow| shadow.is_some()).count();
        let sky_rows = crate::skin::sky_rows(self.atmosphere.as_deref());
        let foggy = f32::from(u8::from(!held && self.lamps_light_fog()));
        let moves = self.before.map_or(0, |before| before.moves);
        floats.extend([casting as f32, sky_rows as f32, foggy, moves as f32]);
        for shadow in &self.light_shadows {
            let shadow = shadow
                .map_or([0.0; 3], |shadow| [shadow.first as f32 + 1.0, shadow.faces as f32, shadow.strength]);
            floats.extend(three(shadow, 0.0));
        }
        // Each face: its matrix, then where its square is in the atlas (from 0 to 1) and how
        // wide, its lift, and its bias.
        for face in &self.faces {
            floats.extend(face.map_or([0.0; 24], |face| face.floats(ATLAS_SIDE)));
        }
        let data = self.atmosphere.as_deref();
        floats.extend([
            if data.is_some() { 1.0 } else { 0.0 },
            data.map_or(1.0, |d| d.distance),
            data.map_or(0.0, |d| d.haze_start),
            data.map_or(1.0, |d| d.blend),
        ]);
        for i in 0..9 {
            floats.extend(three(
                data.map_or([0.0; 3], |d| {
                    std::array::from_fn(|c| d.previous_sh[i][c] * (1.0 - d.blend) + d.sh[i][c] * d.blend)
                }),
                0.0,
            ));
        }
        floats.extend(three(
            data.map_or([0.0; 3], |d| d.moon),
            if data.is_some_and(|d| d.stars) { 1.0 } else { 0.0 },
        ));
        floats.extend(three(data.map_or([0.0; 3], |d| d.moon_color), 0.0));
        for row in data.map_or([[0.0; 4]; 8], |d| d.weather) {
            floats.extend(row);
        }
        floats.extend(self.frame_pixel);
        let before = self.before.unwrap_or_default();
        floats.extend(before.clip);
        floats.extend([before.aside[0], before.aside[1], before.ago, f32::from(u8::from(before.kept))]);
        // How many lights past the strongest there are: what the lit pipelines of a game that can
        // have them read first (`stage::specialize`).
        #[cfg(feature = "3d")]
        let more = self.more.len().min(MORE_LIGHTS) as f32;
        #[cfg(not(feature = "3d"))]
        let more = 0.0;
        floats.extend([self.wind[0], self.wind[1], self.wind[2], more]);
        #[cfg(not(feature = "mirror"))]
        floats.extend([self.clock, if held { 1.0 } else { 0.0 }, 0.0, 0.0]);
        // Then a flat mirror's plane: its height, and 1 where there is one (`mirror.wgsl`).
        #[cfg(feature = "mirror")]
        {
            let plane = self.mirror.map_or([0.0; 2], |y| [y, 1.0]);
            floats.extend([self.clock, if held { 1.0 } else { 0.0 }, plane[0], plane[1]]);
        }
        // The baked light's grids (`baked.wgsl`), in a program with baked light: every 3D
        // game's block has room for them (nothing for a game with none), so the lights past
        // the strongest (`many.wgsl`) are after them in every module that reads those.
        #[cfg(feature = "baked")]
        {
            let head = self.baked.as_ref().map_or([[0.0; 4]; crate::baked::HEAD], |baked| baked.head());
            head.iter().for_each(|row| floats.extend(row));
        }
        floats.iter().flat_map(|value| value.to_le_bytes()).collect()
    }
}

/// A light as the view's block holds it (`shaders/view.wgsl`'s `Light`): where it is and
/// how far it reaches, its colour and a spot's inner cosine, the way a spot shines and its
/// outer cosine.
pub(crate) fn light_floats(light: &PointLight) -> [f32; 12] {
    // A light that shines every way has an outer cosine of -2, which no angle has.
    let (aim, inner, outer) = light.cone.unwrap_or(([0.0, 0.0, -1.0], -2.0, -2.0));
    let [x, y, z] = light.at;
    let [r, g, b] = light.color;
    [x, y, z, light.range, r, g, b, inner, aim[0], aim[1], aim[2], outer]
}

/// Bytes the view's uniform block takes: a matrix, three vectors, [`LIGHTS`] lights of three,
/// eight materials' sixteen numbers, the eye, the sky's eight vectors (`sky.wgsl`) and the sun's
/// shadow's matrix and numbers, its cascades, the haze, the spot's map, each light's shadow in the atlas
/// and the atlas's faces, then the physical sky's numbers, a pixel of the frame, the frame
/// `taa` kept, the wind, the clock and the baked light's grids, two vectors each.
pub(crate) const VIEW_BYTES: u64 = (16
    + 3 * 4
    + LIGHTS as u64 * 3 * 4
    + MATERIALS as u64 * 16
    + 4
    + 8 * 4
    + 16
    + 4
    + CASCADES as u64 * 24
    + 4
    + 20
    + 4
    + LIGHTS as u64 * 4
    + ATLAS_FACES as u64 * 24
    + 20 * 4
    + 4
    + 20
    + 4
    + 4
    + BAKED_HEAD)
    * 4;

/// The floats of the baked light's grids at the end of the view's block, in a program with
/// baked light (`baked.wgsl`), and none in one without.
#[cfg(feature = "baked")]
pub(crate) const BAKED_HEAD: u64 = crate::baked::HEAD as u64 * 4;
#[cfg(not(feature = "baked"))]
pub(crate) const BAKED_HEAD: u64 = 0;
