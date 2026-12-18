// Owns lights; reads shared View/paint as needed. No clock or history.
// Whether a physical sky lights the pass: the backends replace this line (`Mode::physical`),
// and a frame with no such sky draws with a module that has none of its terms.
const PHYSICAL: bool = false;
// A surface of `base` colour (linear), shaded by `shade`, at `world` with the normal `n`,
// lit by the view's lights (the sun as much as `sun_reaches` when it casts shadows), with
// `glow` added: linear radiance in HDR, otherwise clamped and encoded as sRGB.
//
// What one light gives the surface is the engine's own (`reflected`, brdf.wgsl) or, in a
// material's module that has one (`const LIGHT`, set by `stage::module`), the material's
// `light`: handed the light as it arrives with nothing in its way and, apart, how much of
// it gets past what casts shadows, so a toon bands the two together. With none the calls
// and their order are the ones this function always made.
fn lit(world: vec3<f32>, n: vec3<f32>, base: vec3<f32>, shade: f32, rough: f32, metal: f32, glow: vec3<f32>, sun_reaches: f32, spot_reaches: f32) -> vec4<f32> {
    let seen = normalize(view.eye.xyz - world);
    var sum = view.ambient.rgb * base * shade;
    if PHYSICAL && view.atmosphere.x > 0.5 {
        sum += sky_ambient(n) * base * shade * (1.0-metal);
    }
    var sun = view.sun_color.rgb;
    if PHYSICAL && view.atmosphere.x > 0.5 { sun *= cloud_shadow(world); }
    if LIGHT {
        let reach = select(1.0, sun_reaches, view.shadowed.x > 0.5);
        sum += light(n, seen, -view.sun.xyz, sun, reach, base, numbers());
    } else {
        if view.shadowed.x > 0.5 {
            sun *= sun_reaches;
        }
        sum += reflected(n, seen, -view.sun.xyz, sun, base, metal, rough);
    }
    let count = u32(view.ambient.w);
    // How much of each light the shadow atlas lets through, read first in a loop of its
    // own: a comparison sample must be in uniform control flow, which the loop below,
    // passing over a light out of reach, is not.
    var shadowed: array<f32, 16>;
    let atlas = view.atlas.x > 0.5;
    if atlas {
        for (var i = 0u; i < count; i++) {
            shadowed[i] = atlaslit(world, n, i, view.lights[i].at.xyz);
        }
    }
    for (var i = 0u; i < count; i++) {
        let lamp = view.lights[i];
        let towards = lamp.at.xyz - world;
        let distance = length(towards);
        let fade = max(1.0 - distance / lamp.at.w, 0.0);
        // Out of its reach it gives nothing: what it would add is 0, so it is not worked out.
        if fade <= 0.0 { continue; }
        var radiance = lamp.color.rgb * fade * fade;
        let from_lamp = towards / max(distance, 0.0001);
        if lamp.aim.w > -1.5 {
            radiance *= smoothstep(lamp.aim.w, lamp.color.w, dot(-from_lamp, lamp.aim.xyz));
        }
        // A cookie is the light's own pattern: part of what arrives, not of what is hidden.
        var arrives = radiance;
        var reach = 1.0;
        if view.spot_shadowed.x == f32(i + 1u) {
            radiance *= spot_reaches;
            reach *= spot_reaches;
            if view.haze.w > 0.5 {
                let through = cookie(world);
                radiance *= through;
                arrives *= through;
            }
        }
        if atlas {
            radiance *= shadowed[i];
            reach *= shadowed[i];
        }
        if LIGHT {
            sum += light(n, seen, from_lamp, arrives, reach, base, numbers());
        } else {
            sum += reflected(n, seen, from_lamp, radiance, base, metal, rough);
        }
    }
    if PHYSICAL && view.atmosphere.x > 0.5 {
        if LIGHT {
            sum += light(n, seen, view.moon.xyz, view.moon_color.rgb, 1.0, base, numbers());
        } else {
            sum += reflected(n, seen, view.moon.xyz, view.moon_color.rgb, base, metal, rough);
        }
        sum += sky_reflection(reflect(-seen,n),rough) * env_brdf(base,metal,rough,dot(n,seen)) * shade;
    }
    // Under a sky, a metal mirrors it in its own colour: the way it reflects, blurred
    // towards the way it faces as it is rougher. Nothing else, and nothing without a sky.
    if (!PHYSICAL || view.atmosphere.x < 0.5) && view.sky[0].w > 0.5 && metal > 0.0 {
        let mirrored = mix(sky_seen(reflect(-seen, n)), sky_seen(n), rough);
        sum += mirrored * base * metal * shade;
    }
    sum += glow;
    if PHYSICAL && view.atmosphere.x > 0.5 {
        let fogged = sky_fog(sum,world);
        if HDR { return vec4<f32>(fogged,1.0); }
        return vec4<f32>(encoded(min(fogged,vec3<f32>(1.0))),1.0);
    }
    if HDR { return vec4<f32>(hazed(sum, world), 1.0); }
    return vec4<f32>(hazed(encoded(min(sum, vec3<f32>(1.0))), world), 1.0);
}

