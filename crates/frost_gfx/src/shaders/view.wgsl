// Owns view; reads shared View/paint as needed. No clock or history.
const PI: f32 = 3.14159265;

struct Light {
    // Where it is, and how far it reaches.
    at: vec4<f32>,
    // Its colour times its energy, in linear light; `w` is a spot's inner cosine.
    color: vec4<f32>,
    // The way a spot shines; `w` is its outer cosine, -2 for a light that shines every way.
    aim: vec4<f32>,
}

struct View {
    // The world to clip space: the camera's lens after its view.
    clip: mat4x4<f32>,
    // The direction the sun shines in, and its colour times its energy.
    sun: vec4<f32>,
    sun_color: vec4<f32>,
    // The light that is everywhere; `w` is how many point lights there are.
    ambient: vec4<f32>,
    lights: array<Light, 16>,
    // Each material's sixteen numbers, four vectors a material: two handed to its
    // functions (`numbers()`), two read by `more()`.
    materials: array<vec4<f32>, 32>,
    // Where the eye is, in the world.
    eye: vec4<f32>,
    // The sky's eight vectors (`sky.wgsl`'s ahead, right, up, zenith, horizon, ground,
    // towards, glow), of which a metal reads `[0].w` (1: there is a sky) and the colours.
    sky: array<vec4<f32>, 8>,
    // The world to the shadow map (depth reversed, no perspective); `x` 1 when the sun
    // casts shadows, `y` how far a point is lifted off its surface first, `z` one pixel
    // of the map, `w` how much nearer the sun a point may be and still be lit.
    shadow: mat4x4<f32>,
    shadowed: vec4<f32>,
    // The sun's map split into cascades, nearest first, each a square of it as an atlas
    // face is (`shadow.wgsl`'s `sunlit`); the first's side 0 when the map is one.
    cascades: array<Face, 4>,
    // Haze: start/end, z=1. Fog: density in x, z=2. w enables the spot cookie.
    haze: vec4<f32>,
    // Perspective spot map; x is the selected light index plus one (0: off).
    spot_shadow: mat4x4<f32>,
    spot_shadowed: vec4<f32>,
    // `x`: how many lights cast shadows into the atlas (0: it is never read); `y`: how many
    // rows of `frame_floats` the physical sky's atlas takes, above the joints; `z`: 1
    // when a lamp lights the fog (`fog_light.wgsl`).
    atlas: vec4<f32>,
    // Each light's shadow in the atlas: its first face plus one (0: none), how many faces
    // (6 for a point, 1 for a spot), how much of its shadow is drawn.
    light_shadows: array<vec4<f32>, 16>,
    faces: array<Face, 16>,
    atmosphere: vec4<f32>,
    sh: array<vec4<f32>, 9>,
    moon: vec4<f32>,
    moon_color: vec4<f32>,
    weather: array<vec4<f32>, 8>,
    // How much of clip space one unit of the frame spans, across and up, and of the world
    // one unit ahead of the eye; and how many pixels of the picture one is (`outline.wgsl`).
    frame_pixel: vec4<f32>,
    // The frame `taa` kept (`steady.rs`), which a distance pass finds each surface's motion
    // from (`motion.wgsl`): the world to clip space then, not moved aside; and how far this
    // frame is moved aside in clip space (xy) and how many seconds before this step's that
    // frame's clock read (z), and 1 where `taa` holds that frame's picture, which
    // screen-space reflections are traced in (w, `ssr.wgsl`). Zeros in a frame without `taa`.
    before: mat4x4<f32>,
    moved: vec4<f32>,
    // The wind (`frost_core::Wind`): its mean velocity over x and z, metres a second, and
    // how gusty it is (`wind_at`); and how many lights there are past the strongest.
    wind: vec4<f32>,
    // `x`: the seconds of the step drawn (`clock()`); `y`: 1 for a view model's draws,
    // which read no ambient occlusion and no physical sky's air.
    clock: vec4<f32>,
}

// The wind's velocity over x and z at `at` (the world's x and z) at `t` seconds:
// `frost_core::Wind::at`, the one formula, here in single precision. Its mean times one less
// its gustiness plus its gustiness times two waves' roll, one along it as fast as it blows
// (at least a metre a second), one slant across it faster.
fn wind_at(at: vec2<f32>, t: f32) -> vec2<f32> {
    let w = view.wind.xy;
    let strength = length(w);
    if strength <= 0.0 {
        return vec2<f32>(0.0);
    }
    let way = w / strength;
    let u = dot(at, way);
    let v = at.y * way.x - at.x * way.y;
    let c = max(strength, 1.0);
    let a1 = 6.283185307179586 / 37.0 * (u - c * t);
    let a2 = 6.283185307179586 / 13.0 * (0.8 * u + 0.6 * v - 1.3 * c * t);
    let roll = 1.0 + 0.6 * sin(a1) + 0.4 * sin(a2);
    return w * (1.0 - view.wind.z + view.wind.z * roll);
}

// One face of the shadow atlas: a light's perspective map in a square of it. `tile` is
// the square's corner and side (0 to 1 across the atlas) and the face's lift; `numbers`
// its bias and one pixel of the atlas.
struct Face {
    clip: mat4x4<f32>,
    tile: vec4<f32>,
    numbers: vec4<f32>,
}

@group(0) @binding(0) var<uniform> view: View;
// What the sun sees, and how it is compared: a pixel of 1 x 1 when nothing casts shadows.
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;
@group(0) @binding(3) var spot_shadow_map: texture_depth_2d;
// The shadow atlas of the point and spot lights that cast shadows besides the one spot
// above: a pixel of 1 x 1 when none does.
@group(0) @binding(5) var atlas_map: texture_depth_2d;
// How open each pixel of the frame is (`effects/ao.wgsl`): a white pixel when `AO` is false.
@group(0) @binding(4) var occlusion_map: texture_2d<f32>;
// The frame's floats, read by whole texels (`skin.rs`): the physical sky's atlas in the
// first `view.atlas.y` rows (none without one), then the joints (`skin.wgsl`).
@group(0) @binding(6) var frame_floats: texture_2d<f32>;

// A part's factors: metal, roughness, the normal picture's strength and the occlusion's;
// its glow's colour, and the alpha under which a corner of it is not drawn (0: none); the
// texture transform its pictures are read through (scale, then offset), and how it is
// drawn: the transform's turn in radians, double sided (1), see-through by its alpha (1).
struct Paint {
    surface: vec4<f32>,
    glow: vec4<f32>,
    uv: vec4<f32>,
    look: vec4<f32>,
    // A tiled ground's distance between corners and half size along x and z.
    grid: vec4<f32>,
}

@group(2) @binding(0) var cookie_picture: texture_2d<f32>;
@group(2) @binding(1) var cookie_sampler: sampler;
// A part's paint: white, flat, plain and dark pictures for what it has not.
@group(1) @binding(0) var base_picture: texture_2d<f32>;
@group(1) @binding(1) var normal_picture: texture_2d<f32>;
@group(1) @binding(2) var surface_picture: texture_2d<f32>;
@group(1) @binding(3) var glow_picture: texture_2d<f32>;
@group(1) @binding(4) var paint_sampler: sampler;
@group(1) @binding(7) var normal_sampler: sampler;
@group(1) @binding(8) var surface_sampler: sampler;
@group(1) @binding(9) var glow_sampler: sampler;
@group(1) @binding(10) var occlusion_sampler: sampler;
@group(1) @binding(5) var<uniform> paint: Paint;
// Occlusion in red: the surface picture again when a model packs them, white for none.
@group(1) @binding(6) var occlusion_picture: texture_2d<f32>;

