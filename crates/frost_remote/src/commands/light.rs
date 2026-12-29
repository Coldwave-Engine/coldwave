//! How much of a 3D pixel's light each light gives, and why: `frame.at`'s `drawn.light`.
//! The surface at the point met is read as the lit pass has it (its corners' normals and
//! colours mixed by where the point is, the thing's tint, its part's factors), the sun's
//! shadow map is read where the pass reads it, and `frost_gfx::lit` works the light out term
//! by term as `shaders/lights.wgsl` does. Each term is put to the entity that gives it.

use frost_core::{Entity, World};
use frost_gfx::lit::{self, LitPoint, Reach, Terms};
use frost_gfx::View3;
use serde_json::{json, Value};

use crate::error::RemoteError;
use crate::session::Session;

/// What `drawn` says of the point met, for its light to be worked out.
pub(crate) struct Met {
    pub(crate) entity: Entity,
    /// The model it is drawn with (its file's, or a pose of it), and the part met.
    pub(crate) drawn: String,
    pub(crate) part: usize,
    pub(crate) corners: [u32; 3],
    pub(crate) weights: [f64; 3],
    /// The thing's matrix to the world, its rows.
    pub(crate) rows: [[f32; 4]; 3],
    pub(crate) point: [f64; 3],
}

/// How bright a colour in linear light looks, for a share of it.
fn brightness(c: [f32; 3]) -> f64 {
    0.2126 * f64::from(c[0]) + 0.7152 * f64::from(c[1]) + 0.0722 * f64::from(c[2])
}

fn places(number: f64) -> f64 {
    (number * 1000.0).round() / 1000.0
}

/// `drawn`'s `light`, `color` and `unread` for the point `met`, or None in a 2D game.
pub(crate) fn light(session: &mut Session, met: &Met) -> Result<Option<Value>, RemoteError> {
    // Where the light is kept live, the picture's own: what the card traced, not the bake.
    let traced = session.live_light()?;
    let game = &mut session.game;
    let Some(mut view) = game.painter.frame_view(&game.world) else { return Ok(None) };
    if traced.is_some() {
        view.baked = traced;
    }
    let Some(instance) = game.painter.drawn_instance(met.entity, met.part) else { return Ok(None) };
    let Some((data, look)) = game.painter.drawn_part(&met.drawn, met.part) else { return Ok(None) };
    let world = &game.world;
    let mix = |values: &dyn Fn(usize) -> Option<[f32; 4]>, otherwise: [f32; 4]| {
        let mut out = [0.0f64; 4];
        for (corner, weight) in met.corners.iter().zip(met.weights) {
            let value = values(*corner as usize).unwrap_or(otherwise);
            (0..4).for_each(|c| out[c] += f64::from(value[c]) * weight);
        }
        out.map(|n| n as f32)
    };
    let normal = mix(&|at| data.normals.get(at).map(|n| [n[0], n[1], n[2], 0.0]), [0.0, 1.0, 0.0, 0.0]);
    let color = mix(&|at| data.colors.get(at).map(|c| c.map(|b| f32::from(b) / 255.0)), [1.0; 4]);
    let tangent = mix(&|at| data.tangents.get(at).copied(), [0.0; 4]);
    // The corner's normal turned into the world as the vertex shader turns it.
    let rows = met.rows.map(|row| [row[0], row[1], row[2]]);
    let turned = frost_gfx::lit::turned_normal(rows, [normal[0], normal[1], normal[2]]);
    let long = turned.iter().map(|n| n * n).sum::<f32>().sqrt();
    let flat = turned.map(|n| n / long);
    // Preserve the old interpolation path when the instance has no additional tint.
    let mesh = world.component("Mesh");
    let tint = mesh
        .and_then(|mesh| world.get(met.entity, mesh, "tint").ok())
        .and_then(|tint| match tint {
            frost_core::Value::I32(rgb) => Some(rgb as u32),
            _ => None,
        })
        .unwrap_or(0xff_ffff);
    let byte = |shift: u32| ((tint >> shift) & 0xff) as f32 / 255.0;
    let mesh_tint = [byte(16), byte(8), byte(0)];
    let tint = [instance.color.r, instance.color.g, instance.color.b].map(|c| f32::from(c) / 255.0);
    let painted = if tint == mesh_tint {
        [0, 1, 2].map(|c| color[c] * tint[c])
    } else {
        // mesh_vertex multiplies each corner by the rounded instance tint BEFORE
        // interpolation; mesh_fragment decodes the interpolated sRGB just once.
        let tinted = mix(
            &|at| {
                let color = data.colors.get(at).copied().unwrap_or([255; 4]);
                Some([0, 1, 2, 3].map(|c| f32::from(color[c]) / 255.0 * tint.get(c).copied().unwrap_or(1.0)))
            },
            [1.0; 4],
        );
        [tinted[0], tinted[1], tinted[2]]
    };
    // What the point's pictures would give, which is not read: each is taken as the one
    // a part with none samples (white; the normal flat).
    let mut unread: Vec<String> = Vec::new();
    if game
        .painter
        .drawing
        .compiled
        .steps
        .iter()
        .any(|step| matches!(&step.work, frost_gfx::graph::Work::Effect { name, .. } if name == "aces"))
    {
        unread.push("ACES presentation is not evaluated: linear fog, float blending and exposure precede the tone map; color is the legacy surface estimate".to_owned());
    }
    if game.painter.drawing.compiled.steps.iter().any(|step| step.work == frost_gfx::graph::Work::Distance) {
        unread.push("ambient occlusion (`[render] ao`) is not read; the ambient light and the sky a metal mirrors are evaluated as open, so a corner is drawn darker than this colour".to_owned());
    }
    // A flat mirror's part (`[render] mirror`): what the mirror shows it is the GPU's alone.
    let mirrors = |step: &frost_gfx::graph::Step| match &step.work {
        frost_gfx::graph::Work::Mirror { materials, .. } => {
            look.material.as_ref().is_some_and(|(_, name)| materials.contains(name))
        }
        _ => false,
    };
    if game.painter.drawing.compiled.steps.iter().any(mirrors) {
        unread.push(
            "the flat mirror (`[render] mirror`) it is a part of is not read; it reflects only the sky here"
                .to_owned(),
        );
    }
    #[cfg(feature = "baked")]
    if view.baked.as_ref().is_some_and(|baked| !baked.reflections.is_empty()) {
        unread.push("the reflection probes (`[render.baked] reflections`) are not read; the bake's glossy part stands for what they show".to_owned());
    }
    if view.spot_shadow.is_some() {
        unread.push("the spot shadow map is not read; its light is evaluated as unoccluded".to_owned());
    }
    if view.light_shadows.iter().any(Option::is_some) {
        unread.push("the shadow atlas of the other point and spot lights is not read; their light is evaluated as unoccluded".to_owned());
    }
    if view.cookie.is_some() {
        unread.push("the spot cookie picture is not sampled; white is used".to_owned());
    }
    // Added specks use the same unlit paint. Neither path runs the lighting this twin follows.
    if look.glow_factor[3] < 0.0 {
        unread.push("its unlit paint (including added specks)".to_owned());
    }
    for (picture, missing) in [
        (&look.base, "base picture's sampled RGB and alpha; white is used"),
        (&look.surface, "surface picture's sampled roughness and metal where not overridden; white is used"),
        (&look.glow, "glow picture's sampled RGB; white is used before the model's glow factor"),
        (&look.occlusion, "occlusion picture's sampled red channel; no occlusion is used"),
    ] {
        if picture.is_some() {
            unread.push(format!("its {missing}"));
        }
    }
    if look.normal.is_some() && tangent[3] != 0.0 {
        unread.push(
            "its normal picture's sampled direction; the interpolated corner normal is used".to_owned(),
        );
    }
    if look.glow_factor[3] > 0.0 {
        unread.push(
            "its alpha mask: discarded fragments and the surfaces they reveal are not followed".to_owned(),
        );
    }
    let material =
        mesh.and_then(|mesh| world.get(met.entity, mesh, "material").ok()).and_then(|name| match name {
            frost_core::Value::Str(name) if !name.is_empty() => Some(name),
            _ => None,
        });
    if let Some(material) = &material {
        unread.push(format!("material {material}'s vertex, fragment and light functions are not evaluated"));
    }
    // The instance is the renderer's own prepared value, including parent inheritance.
    let factor = |own: f32, model: f32| {
        if own >= 0.0 {
            own.min(1.0)
        } else {
            model.clamp(0.0, 1.0)
        }
    };
    let rough = factor(instance.look[0], look.factors[1]);
    let metal = factor(instance.look[1], look.factors[0]);
    if look.double_sided {
        unread.push("its double-sided lighting: back-face normal reversal is not followed".to_owned());
    }
    let blend = instance.look[2] > 0.5 || (look.blend && instance.look[2] > -0.5);
    let cover = if blend { color[3] } else { 1.0 } * instance.look[3];
    if cover < 1.0 {
        unread.push("the colour behind this surface is not read; color is only its premultiplied sRGB contribution, and light shares describe only this surface".to_owned());
    }
    let point = LitPoint {
        at: met.point.map(|n| n as f32),
        flat,
        normal: flat,
        base: painted.map(lit::linear),
        metal,
        rough,
        shade: 1.0,
        glow: [0, 1, 2].map(|c| look.glow_factor[c] + instance.emission[c]),
    };
    // Each look's share of the sun, what its block of the map lets through; the share no
    // map looks at, whole.
    let looks = lit::shadow_looks(&view, point.at, flat);
    let mut sunlit = 1.0 - looks.iter().map(|look| look.share).sum::<f32>();
    let clips: Vec<[f32; 16]> =
        view.shadow.iter().chain(view.cascades.iter().flatten().map(|c| &c.shadow)).map(|s| s.clip).collect();
    for look in &looks {
        match session.shadow_texels(lit::shadow_block(look.texel), &clips)? {
            Some(depths) => sunlit += look.share * lit::sunlit(look, |column, row| depths[row * 4 + column]),
            None => sunlit += look.share,
        }
    }
    let (terms, reaches, sun_facing) = lit::light(&view, &point, sunlit);
    let world = session.world();
    let mut named = sources(world, &view, &point, &terms, &reaches, (sun_facing, sunlit));
    let mut whole = brightness(terms.sum());
    let mut aerial = None;
    // The Sky's ground fog lets this much of the light through (1 with none).
    let through = lit::ground_fog(&view, [0, 1, 2].map(|c| point.at[c] - view.eye[c]));
    if let Some(data) = &view.atmosphere {
        let off = [0, 1, 2].map(|c| point.at[c] - view.eye[c]);
        let transmission = data.transmission(off).map(|t| t * through);
        let length = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt().max(0.000001);
        // The air's own light, under the clouds' shade, as the device composes it: no disc,
        // star or cloud behind the surface is in it.
        let shade = if data.weather[0][3] > 0.5 { data.weather[4][3] } else { 1.0 };
        let sky = data.air(off.map(|v| v / length)).map(|c| c * shade);
        let air = [0, 1, 2].map(|c| sky[c] * (1.0 - transmission[c]));
        for (_, _, term, _) in &mut named {
            for c in 0..3 {
                term[c] *= transmission[c];
            }
        }
        whole = brightness([0, 1, 2].map(|c| terms.sum()[c] * transmission[c]));
        aerial = Some(brightness(air) / (whole + brightness(air)).max(1e-12));
    }
    // The haze fades what the lights give into the sky's horizon: theirs is what it leaves.
    let haze_only = f64::from(lit::haze(&view, point.at));
    let hazed = aerial.unwrap_or(1.0 - (1.0 - haze_only) * f64::from(through));
    let name_of = |entity: Entity| world.name_of(entity).map_or(crate::commands::id(entity), str::to_owned);
    // A lamp that gives this pixel nothing because it is off, not among those drawn or
    // too far away is counted by why, not listed: a lamp-lit level listed every lamp it
    // has at every pixel. One that faces away or whose cone misses is listed.
    let reasons = [("off", "off:"), ("not_drawn", "not drawn:"), ("out_of_reach", "out of its reach:")];
    let unlisted = |(_, kind, _, why): &Source| {
        let lamp = matches!(*kind, "point" | "spot");
        reasons.iter().find(|(_, start)| lamp && why.starts_with(start)).map(|(reason, _)| *reason)
    };
    let mut left_out = serde_json::Map::new();
    for (reason, _) in reasons {
        let count = named.iter().filter(|source| unlisted(source) == Some(reason)).count();
        left_out.insert(reason.to_owned(), json!(count));
    }
    named.retain(|source| unlisted(source).is_none());
    let mut light: Vec<Value> = named
        .into_iter()
        .map(|(entity, kind, term, why)| {
            let share = if whole > 0.0 { brightness(term) / whole * (1.0 - hazed) } else { 0.0 };
            json!({"name": entity.map(name_of), "kind": kind, "share": places(share), "why": why})
        })
        .collect();
    if let Some(share) = aerial {
        light.push(json!({"name": "Sky", "kind": "aerial", "share": places(share),
            "why": "sky light scattered along the view ray; RGB atmospheric transmission attenuates the surface"}));
    }
    if let Some([start, end]) = view.haze.filter(|_| aerial.is_none()) {
        let sky =
            world.component("Sky").and_then(|sky| world.entities(sky).min_by_key(|entity| entity.index()));
        let off = [0, 1, 2].map(|k| f64::from(point.at[k] - view.eye[k]));
        let far = places(off.iter().map(|n| n * n).sum::<f64>().sqrt());
        let why = if haze_only <= 0.0 {
            format!("{far} away, nearer than the haze begins ({start})")
        } else if haze_only >= 1.0 {
            format!("{far} away, past where the haze is whole ({end}): all horizon")
        } else {
            format!(
                "{far} away: {} of the way into the horizon (the haze is from {start} to {end})",
                places(haze_only)
            )
        };
        light.push(json!({"name": sky.map(name_of), "kind": "haze", "share": places(haze_only), "why": why}));
    }
    // Past the haze, what the ground fog takes of what is left: in the physical sky's air
    // it is part of the aerial share, which says so.
    if let Some([thick, height, start]) = view.ground_fog.filter(|_| through < 1.0) {
        let sky =
            world.component("Sky").and_then(|sky| world.entities(sky).min_by_key(|entity| entity.index()));
        let what =
            format!("ground fog {thick} thick at y = 0, thinning by e each {height} up, from {start} away");
        match aerial {
            Some(_) => {
                let air = light.iter_mut().find(|entry| entry["kind"] == "aerial").expect("pushed above");
                air["why"] = json!(format!(
                    "{}; {what} lets {} through",
                    air["why"].as_str().unwrap_or(""),
                    places(f64::from(through))
                ));
            }
            None => {
                let share = (1.0 - haze_only) * (1.0 - f64::from(through));
                let why = format!("{what}: {} of the way into the horizon", places(1.0 - f64::from(through)));
                light.push(json!({"name": sky.map(name_of), "kind": "ground_fog", "share": places(share), "why": why}));
            }
        }
    }
    if let Some(fog) = view.fog {
        let entity = world.component("Fog").and_then(|fog| world.entities(fog).min_by_key(|e| e.index()));
        let why = format!("exponential-squared fog, density {}: {} fog colour", fog[3], places(hazed));
        light.push(json!({"name": entity.map(name_of), "kind": "fog", "share": places(hazed), "why": why}));
    }
    // The light lamps give the fog before the point is over all of that, each lamp's its own.
    let fogged = lit::fog_lights(&view, point.at);
    let given: f64 = fogged.iter().map(|lit| brightness(lit.light)).sum();
    if given > 0.0 {
        let whole = brightness(lit::fogged_light(&view, &terms, point.at)) + given;
        // What the rows above say in all: less than 1 where the point itself is unlit.
        let said: f64 = light.iter().filter_map(|entry| entry["share"].as_f64()).sum();
        for entry in &mut light {
            let share = entry["share"].as_f64().unwrap_or(0.0) / said.max(f64::MIN_POSITIVE);
            entry["share"] = json!(places(share * (whole - given) / whole));
        }
        // Lamps that each give less than a share shows are one row, with what they give in all.
        let (seen, faint): (Vec<&lit::FogLit>, Vec<&lit::FogLit>) =
            fogged.iter().partition(|lit| places(brightness(lit.light) / whole) > 0.0);
        light.extend(seen.iter().map(|lit| {
            let (slot, lamp) = match lit.lamp.checked_sub(frost_gfx::LIGHTS) {
                None => (view.given_by[lit.lamp], view.lights[lit.lamp]),
                Some(past) => view.more[past],
            };
            let why = format!(
                "the fog before this point, which it lights by its `fog` of {}: most of it {} from the eye",
                lamp.fog,
                places(f64::from(lit.away))
            );
            json!({"name": world.entity_at(slot).map(name_of), "kind": "fog_light",
                "share": places(brightness(lit.light) / whole), "why": why})
        }));
        if !faint.is_empty() {
            let share = places(faint.iter().map(|lit| brightness(lit.light)).sum::<f64>() / whole);
            let why =
                format!("the fog before this point, lit by {} more, each less than 0.0005", faint.len());
            light.push(json!({"name": null, "kind": "fog_light", "share": share, "why": why}));
        }
    }
    let color = lit::covered_pixel(&view, &terms, point.at, cover);
    let mut answer = json!({"light": light, "lights_left_out": left_out, "color": color, "unread": unread});
    if cover < 1.0 {
        answer["cover"] = json!(cover);
    }
    Ok(Some(answer))
}

/// One term of the light at a point: who gives it (none for a glow), what kind of light,
/// how much, and the words for why.
type Source = (Option<Entity>, &'static str, [f32; 3], String);

/// Every light of the game, each with the term it gives the point: the view's terms put
/// to the entities that made them, by the rules the view is made by (the renderer's
/// `solid`): every ambient light adds to what is everywhere, the last sun in the world's
/// order is the sun unless a Sky gives one, and the point and spot lights the view drew
/// are those it names (`View3::given_by`, then `View3::more`: the ones that give what the
/// eye sees the most).
fn sources(
    world: &World,
    view: &View3,
    point: &LitPoint,
    terms: &Terms,
    reaches: &[Reach; frost_gfx::MOST_LIGHTS],
    (sun_facing, sunlit): (f32, f32),
) -> Vec<Source> {
    let mut out: Vec<Source> = Vec::new();
    let sky = world.component("Sky").and_then(|sky| world.entities(sky).min_by_key(|entity| entity.index()));
    let Some(light) = world.component("Light") else { return out };
    let (Some(kinds), Some(colors), Some(energies)) = (
        world.column_str(light, "kind"),
        world.column_i32(light, "color"),
        world.column_f32(light, "energy"),
    ) else {
        return out;
    };
    // In a game with baked light, the light that is everywhere and the sky's reach the point
    // as much as the grid says it sees of them.
    let baked = view.baked.is_some();
    let share = view.baked.as_ref().map_or(1.0, |baked| baked.light(point.at, point.normal).1);
    let ambient_of = |c: [f32; 3]| [0, 1, 2].map(|k| c[k] * share * point.base[k] * point.shade);
    let mut everywhere = [0.0f32; 3];
    let mut suns: Vec<Entity> = Vec::new();
    let mut lamps: Vec<(Entity, &'static str, bool)> = Vec::new();
    for (row, entity) in world.entities(light).enumerate() {
        let rgb = colors.at(row) as u32;
        let channel = |shift: u32| frost_core::linear_of(((rgb >> shift) & 0xff) as u8) * energies.at(row);
        let color = [channel(16), channel(8), channel(0)];
        match kinds[row].as_str() {
            "ambient" => {
                (0..3).for_each(|c| everywhere[c] += color[c]);
                out.push((
                    Some(entity),
                    "ambient",
                    ambient_of(color),
                    if baked {
                        format!("everywhere, as much as walls let in: {} of it", places(f64::from(share)))
                    } else {
                        "everywhere, the same on every side".to_owned()
                    },
                ));
            }
            "sun" => suns.push(entity),
            kind if world.place(entity).is_some() => {
                lamps.push((entity, if kind == "spot" { "spot" } else { "point" }, color == [0.0; 3]))
            }
            _ => {}
        }
    }
    if baked {
        out.push((
            None,
            "baked",
            terms.baked,
            "baked light (`[render.baked]`): the sun's, the lights', the sky's and glowing surfaces' light given back by what stands still".to_owned(),
        ));
    }
    // What is everywhere besides the ambient lights is the Sky's.
    if let Some(sky) = sky {
        if view.atmosphere.is_some() {
            out.push((
                Some(sky),
                "sky",
                terms.sky_light,
                "sky light: cosine-convolved spherical harmonics".to_owned(),
            ));
            out.push((
                Some(sky),
                "moonlight",
                terms.moon,
                "moonlight: phase-lit directional light through the atmosphere".to_owned(),
            ));
        } else {
            let rest = [0, 1, 2].map(|c| (view.ambient[c] - everywhere[c]).max(0.0));
            out.push((Some(sky), "sky", ambient_of(rest), "the sky's light, everywhere".to_owned()));
        }
    }
    let sun_words = || -> String {
        if sun_facing <= 0.0 {
            "faces away from the sun".to_owned()
        } else if view.shadow.is_some() && sunlit <= 0.0 {
            "in shadow".to_owned()
        } else if view.shadow.is_some() && sunlit < 1.0 {
            format!("at a shadow's edge: {} of the sun reaches it", places(f64::from(sunlit)))
        } else {
            format!(
                "lit, facing it at {} degrees",
                places(frost_core::math::acos(f64::from(sun_facing.clamp(-1.0, 1.0))).to_degrees())
            )
        }
    };
    match sky {
        Some(sky) => {
            // Over a coverage of 1 the clouds close over the sun itself.
            let left = 1.0 - view.atmosphere.as_ref().map_or(0.0, |data| data.closed);
            let mut why = format!("{}; cloud shadow transmits {}", sun_words(), terms.cloud_shadow);
            if terms.land_shadow < 1.0 {
                why +=
                    &format!("; the land towards it lets {} through", places(f64::from(terms.land_shadow)));
            }
            if left <= 0.0 {
                why =
                    "the clouds are closed over it (`cloud_coverage` 2): the light is the sky's alone".into();
            } else if left < 1.0 {
                why += &format!("; the closing clouds leave {} of it", places(f64::from(left)));
            }
            out.push((Some(sky), "sun", terms.sun, format!("the sky's sun: {why}")));
            for sun in suns {
                out.push((Some(sun), "sun", [0.0; 3], "a Sky's sun shines in its place".to_owned()));
            }
        }
        None => {
            let last = suns.len().saturating_sub(1);
            for (at, sun) in suns.into_iter().enumerate() {
                let (term, why) = match at == last {
                    true => (terms.sun, sun_words()),
                    false => (
                        [0.0; 3],
                        "another sun shines in its place: the last in the world's order".to_owned(),
                    ),
                };
                out.push((Some(sun), "sun", term, why));
            }
        }
    }
    lamps.sort_by_key(|(entity, _, _)| entity.index());
    // Each drawn light's slot and itself, at its place among the terms: the strongest
    // (none past `count`), then those past them.
    let count = (view.count as usize).min(frost_gfx::LIGHTS);
    let mut drawn: Vec<(u32, frost_gfx::PointLight)> = (0..frost_gfx::LIGHTS)
        .map(|i| (if i < count { view.given_by[i] } else { u32::MAX }, view.lights[i]))
        .collect();
    drawn.extend(view.more.iter().take(frost_gfx::MORE_LIGHTS).copied());
    for (entity, kind, off) in lamps {
        let Some(at) = drawn.iter().position(|(slot, _)| *slot == entity.index()) else {
            let why = match off {
                true => "off: it gives no light, so it takes no place among those drawn".to_owned(),
                false => format!(
                    "not drawn: a picture lights the {} point and spot lights that give what the eye sees the most light (fewer when the game caps them), and this one gives none now (a `night` lamp by day), lights nothing in view, or gives less",
                    frost_gfx::MOST_LIGHTS
                ),
            };
            out.push((Some(entity), kind, [0.0; 3], why));
            continue;
        };
        let (term, reach) = (&terms.lights[at], &reaches[at]);
        let away = places(f64::from(reach.distance));
        let why = if reach.fade <= 0.0 {
            format!("out of its reach: {away} away, it reaches {}", places(f64::from(drawn[at].1.range)))
        } else if reach.facing <= 0.0 {
            format!("faces away from it, {away} away")
        } else if reach.cone <= 0.0 {
            format!("outside its cone, {away} away")
        } else if reach.cone < 1.0 {
            format!(
                "at its cone's edge ({} of it), {away} away, {} of its light left there",
                places(f64::from(reach.cone)),
                places(f64::from(reach.fade))
            )
        } else {
            format!("{away} away, {} of its light left there", places(f64::from(reach.fade)))
        };
        // Past the strongest a light is drawn with no shadow (`View3::more`).
        let why = match at < frost_gfx::LIGHTS {
            true => why,
            false => format!("{why}; past the {} strongest, so it casts no shadow", frost_gfx::LIGHTS),
        };
        out.push((Some(entity), kind, *term, why));
    }
    if sky.is_some() && (point.metal > 0.0 || view.atmosphere.is_some()) {
        out.push((
            sky,
            "reflection",
            terms.sky,
            if view.atmosphere.is_some() {
                "prefiltered sky reflection, including clouds and roughness".to_owned()
            } else {
                "the sky mirrored in metal, blurred by roughness".to_owned()
            },
        ));
    }
    if terms.glow.iter().any(|c| *c > 0.0) {
        out.push((None, "glow", terms.glow, "the surface's own glow".to_owned()));
    }
    out
}
