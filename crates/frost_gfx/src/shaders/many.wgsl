// Owns the lights past the strongest; only in the lit pipelines of a game that can have more
// than those (`Mode::many`, `stage::specialize`), which puts `lamps: Lamps` last in `View` and
// a call to `more_lights` after the strongest's loop in `lit`, in a frame that has any
// (`view.wind.w`). Every other game's modules have none of this.

// Adds to `sum` what each light past the strongest gives the surface at `world`, in slot
// order: those in the masks of the point's tile and slice, which hold every one that reaches
// it; one in them but out of its reach gives nothing, as in the strongest's loop. None casts
// a shadow.
fn more_lights(sum: ptr<function, vec3<f32>>, world: vec3<f32>, n: vec3<f32>, seen: vec3<f32>, base: vec3<f32>, metal: f32, rough: f32) {
    let depth = dot(view.lamps.plane.xyz, world) + view.lamps.plane.w;
    let slice = u32(clamp(floor((depth - view.lamps.grid.x) * view.lamps.grid.y), 0.0, 31.0));
    let cell = lamps_in_tile(world) & view.lamps.slices[slice];
    // Bit by bit: WebGL2's shading language has no instruction that finds the lowest one.
    for (var word = 0u; word < 4u; word++) {
        var bits = cell[word];
        var at_bit = word * 32u;
        while bits != 0u {
            if (bits & 1u) != 0u {
                let lamp = view.lamps.lights[at_bit];
                let towards = lamp.at.xyz - world;
                let distance = length(towards);
                let fade = max(1.0 - distance / lamp.at.w, 0.0);
                if fade > 0.0 {
                    var radiance = lamp.color.rgb * fade * fade;
                    let from_lamp = towards / max(distance, 0.0001);
                    if lamp.aim.w > -1.5 {
                        radiance *= smoothstep(lamp.aim.w, lamp.color.w, dot(-from_lamp, lamp.aim.xyz));
                    }
                    if LIGHT {
                        *sum += light(n, seen, from_lamp, radiance, 1.0, base, numbers());
                    } else {
                        *sum += reflected(n, seen, from_lamp, radiance, base, metal, rough);
                    }
                }
            }
            bits = bits >> 1u;
            at_bit += 1u;
        }
    }
}
