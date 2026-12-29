// Owns main; reads shared View/paint as needed. No clock or history.
// Whether the pass's alpha goes to coverage (four samples): the backends replace this line.
const COVERAGE: bool = false;
// Whether the pass draws masked parts by their cutoff (`Mode::mask`): `stage::specialize`
// sets it. A part with no mask is drawn by a module that never discards: a graphics card
// may shade a fragment function that can discard by another road, and Apple's then gives
// a picture's level between neighbours of two triangles differently from frame to frame.
const MASK: bool = false;
// The texture transform (KHR_texture_transform: scaled, turned, then moved); none is the
// corner's own uv, exactly.
fn paint_uv(corner: vec2<f32>) -> vec2<f32> {
    let c = cos(paint.look.x);
    let s = sin(paint.look.x);
    let scaled = corner * paint.uv.xy;
    return vec2<f32>(c * scaled.x + s * scaled.y, c * scaled.y - s * scaled.x) + paint.uv.zw;
}

// Light at `world` as the pass writes it (linear in HDR, else encoded), faded into haze or the
// air: what `lit` does to a surface's.
fn aired(light: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    if PHYSICAL && view.atmosphere.x > 0.5 {
        let fogged = sky_fog(light, world);
        return select(encoded(min(fogged, vec3<f32>(1.0))), fogged, HDR);
    }
    if HDR { return hazed(light, world); }
    return hazed(encoded(min(light, vec3<f32>(1.0))), world);
}

@fragment
fn mesh_fragment(corner: Corner, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // Levels of detail (shaders/screen.wgsl): in a DITHER module, only the door's pixels.
    if DITHER && !kept(corner.position.xy, corner.emission.w) {
        discard;
    }
    thing = corner.own;
    uv2 = corner.uv2;
    origin = corner.origin.xyz;
    pixel = corner.position.xy;
    // At an edge `msaa` smooths, a pixel's middle may lie outside the triangle, and what its
    // corners say is carried on past them there: a colour is held to what a colour may be.
    let color = saturate(corner.color);
    let uv = paint_uv(corner.uv);
    // Every picture sampled first, where the flow is the same for every pixel: a sample
    // under a branch that differs between pixels is not allowed.
    let picture = textureSample(base_picture, paint_sampler, uv);
    let normal_texel = textureSample(normal_picture, normal_sampler, uv).xyz;
    let orm = textureSample(surface_picture, surface_sampler, uv);
    let glow = textureSample(glow_picture, glow_sampler, uv).rgb;
    let occlusion = textureSample(occlusion_picture, occlusion_sampler, uv).r;
    // The sun's map too (a pixel of nothing when no shadows are cast, and not used).
    let sun_reaches = sunlit(corner.world + normalize(corner.normal) * view.shadowed.y, corner.world, normalize(corner.normal));
    let spot_reaches = spotlit(corner.world, normalize(corner.normal));
    let alpha = color.a * picture.a;
    let coverage_width = max(fwidth(alpha), 0.0001);
    if MASK && !COVERAGE && paint.glow.w > 0.0 && alpha < paint.glow.w {
        discard;
    }
    // The normal, bent by the normal picture where the corner has a tangent; a double-sided
    // part's back face turned round, so it is lit as its front is (a mirror image's front is
    // what the card calls its back).
    let flat_normal = select(1.0, -1.0, paint.look.y > 0.5 && front != (corner.origin.w > 0.0)) * normalize(corner.normal);
    let t = normalize(corner.tangent.xyz - flat_normal * dot(flat_normal, corner.tangent.xyz) + vec3<f32>(1e-6, 0.0, 0.0));
    let b = cross(flat_normal, t) * corner.tangent.w;
    let bent_texel = normal_texel * 2.0 - 1.0;
    let bent = vec3<f32>(bent_texel.xy * paint.surface.z, bent_texel.z);
    let n = select(normalize(t * bent.x + b * bent.y + flat_normal * bent.z), flat_normal, corner.tangent.w == 0.0);
    let painted = vec4<f32>(linear(color.rgb) * linear(picture.rgb), alpha);
    // The engine's unlit paint (a glow factor's alpha below 0): its colour alone, a speck,
    // premultiplied as the pass blends: its alpha how much it covers what is behind it (0
    // adds its light), and all of it faded by its opacity.
    if paint.glow.w < 0.0 {
        let left = corner.look.w;
        if HDR { return vec4<f32>(painted.rgb, painted.a) * left; }
        return vec4<f32>(encoded(min(painted.rgb, vec3<f32>(1.0))), painted.a) * left;
    }
    // The thing's own roughness and metal, where it gives them, over the model's.
    lit_rough = select(clamp(orm.g * paint.surface.y, 0.0, 1.0), min(corner.look.x, 1.0), corner.look.x >= 0.0);
    lit_metal = select(clamp(orm.b * paint.surface.x, 0.0, 1.0), min(corner.look.y, 1.0), corner.look.y >= 0.0);
    lit_normal = n;
    face_normal = flat_normal;
    corner_color = color;
    // The material's say: the surface's colour before it is lit, and (its alpha) how much of
    // a see-through thing covers what is behind it; and, where it writes them, what the light
    // reads of the surface. With no material all are the paint's.
    let made = fragment(corner.world, n, corner.uv, painted, numbers());
    let base = made.rgb;
    var shade = mix(1.0, occlusion, paint.surface.w);
    // Its model's glow, and the thing's own `Emission` (with its parents').
    let own_light = linear(glow) * paint.glow.rgb + corner.emission.rgb;
    // How the thing is blended (`MeshDraw::look`): added light fades into haze, not to its colour.
    let how = blended(corner.look);
    added = how > 1.5 && how < 2.5;
    // See-through by its alpha: written premultiplied, as the pass blends; else whole.
    // The thing's own say first: see-through (1), whole (-1), else as its model's paint;
    // then how much of the thing covers what is behind it, its opacity.
    let left = corner.look.w;
    let cover = select(1.0, made.a, how > 0.5 || (paint.look.z > 0.5 && how > -0.5)) * left;
    if AO {
        // What the distance pass leaves out (`distance_of`) is not shaded by what is behind it.
        let found = opened(corner.position, corner.world);
        shade *= select(found.x, mix(1.0, found.x, found.y), cover < 0.999 || added);
    }
    let shown = lit(corner.world, lit_normal, base, shade, lit_rough, lit_metal, own_light, sun_reaches, spot_reaches);
    if COVERAGE {
        return vec4<f32>(shown.rgb, clamp((alpha - paint.glow.w) / coverage_width + 0.5, 0.0, 1.0) * corner.look.w);
    }
    // Added: its light times its cover over what is behind, which stays whole.
    if added {
        return vec4<f32>(shown.rgb * cover, 0.0);
    }
    // Premultiplied: its colour is already times its alpha, so only its opacity fades it.
    if how > 2.5 {
        return vec4<f32>(shown.rgb * left, cover);
    }
    return vec4<f32>(shown.rgb * cover, cover);
}

