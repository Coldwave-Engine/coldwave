// The light that comes through it from all round, and the beam's, handed to `light` once.
var<private> through: vec3<f32>;

// A flake: a soft white disc, thinner the more it is out of focus or under a pixel wide.
// In the great lamp's cone it shines, most of all when it is between the eye and the lamp.
fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let far = distance(world, p[0].xyz);
    let drawn = width_of(0.5, far);
    let true_ = thing.w;
    let thin = min(true_ * true_ / (drawn * drawn), 1.0);
    let r = length(uv * 2.0 - 1.0);
    let sharp = pow(max(1.0 - r * r, 0.0), 1.6);
    let soft = pow(max(1.0 - r * r, 0.0), 1.15);
    let near = smoothstep(3.2, 1.4, far);
    let cover = mix(sharp, soft, near) * mix(0.95, 0.55, near) * thin;
    lit_normal = normalize(vec3<f32>(0.0, 0.75, 0.0) + normalize(p[0].xyz - world) * 0.6);
    let to = world - vec3<f32>(TRACK, RAIL + 3.60, p[1].w + 0.16);
    let d = length(to);
    let c = dot(to, vec3<f32>(0.0, -0.035977, 0.999353)) / max(d, 0.001);
    let ahead = dot(to / max(d, 0.001), normalize(p[0].xyz - world));
    let on = 0.51 / pow(1.49 - 1.4 * ahead, 1.5);
    // The same cone as in air.wgsl (`beam`).
    let nears = pow(clamp(1.0 - (-p[1].w - 9.0) / 72.0, 0.0, 1.0), 3.0);
    let cone = 0.12 * smoothstep(0.900, 0.995, c) + 0.88 * smoothstep(mix(0.9935, 0.980, nears), mix(0.9990, 0.9960, nears), c);
    let beam = vec3<f32>(1.0, 0.84, 0.62) * more()[0].x * cone * (0.16 + 0.085 * on) / (1.0 + 0.045 * d) * mix(1.0, 0.45, near);
    through = vec3<f32>(0.045, 0.072, 0.114) * mix(0.85, 0.60, near) + beam;
    lit_rough = 1.0;
    lit_metal = 0.0;
    return vec4<f32>(vec3<f32>(0.90, 0.95, 1.0), clamp(cover, 0.0, 0.97));
}
