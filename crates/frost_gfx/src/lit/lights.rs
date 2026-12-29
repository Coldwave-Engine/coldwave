//! Twin of shaders/lights.wgsl: terms from direct and environment lighting.
use super::ambient::sky_seen;
use super::{ambient, dot, normalize, reflected, LitPoint, Terms, View3, LIGHTS, MOST_LIGHTS};
/// What a light of the view does at a point, besides its share: for words.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reach {
    /// The cosine between the normal and the way to the light (0 or less: it faces away).
    pub facing: f32,
    /// How far the light is.
    pub distance: f32,
    /// How much of it is left there: 1 - distance / range, squared.
    pub fade: f32,
    /// How much of a spot's cone the point is in, 0 to 1; 1 for a light that shines every way.
    pub cone: f32,
}

/// The light at `point`, term by term, `sunlit` of the sun reaching it (1 when the view
/// casts no shadows): `mesh_fragment`'s sum before it is cut to 1. With how each of the
/// view's point and spot lights reaches it, and how the sun faces it.
pub fn light(view: &View3, point: &LitPoint, sunlit: f32) -> (Terms, [Reach; MOST_LIGHTS], f32) {
    light_with_spot(view, point, sunlit, 1.0)
}

/// The same sum with the selected spot's map visibility supplied too. [`light`] assumes
/// that visibility is 1; a caller that cannot read the map must name it as unread.
pub fn light_with_spot(
    view: &View3,
    point: &LitPoint,
    sunlit: f32,
    spotlit: f32,
) -> (Terms, [Reach; MOST_LIGHTS], f32) {
    let (n, base) = (point.normal, point.base);
    let seen = normalize([0, 1, 2].map(|k| view.eye[k] - point.at[k]));
    let mut terms =
        Terms { ambient: [0, 1, 2].map(|c| view.ambient[c] * base[c] * point.shade), ..Terms::default() };
    let mut sun = match view.shadow {
        Some(_) => view.sun_color.map(|c| c * sunlit),
        None => view.sun_color,
    };
    // Baked light: what the scene gives back and glows, and the share of the light that is
    // everywhere and the sky's the point sees (1 with no bake).
    #[cfg_attr(not(feature = "baked"), allow(unused_mut))]
    let mut open_sky = 1.0;
    #[cfg(feature = "baked")]
    if let Some(baked) = &view.baked {
        // WGSL reflect(-seen, n) = -seen + 2 * dot(n, seen) * n.
        let along = dot(n, seen);
        let way = [0, 1, 2].map(|c| -seen[c] + 2.0 * along * n[c]);
        let (light, share, toward) = baked.light_toward(point.at, n, way);
        open_sky = share;
        terms.ambient = [0, 1, 2].map(|c| view.ambient[c] * open_sky * base[c] * point.shade);
        // Its diffuse part less what the surface reflects, and its glossy part.
        let shine = ambient::env_brdf(base, point.metal, point.rough, along);
        let blur = point.rough * point.rough;
        terms.baked = [0, 1, 2].map(|c| {
            let glossy = (toward[c] + (light[c] - toward[c]) * blur) * shine[c] * point.shade;
            light[c] * (1.0 - point.metal) * (1.0 - shine[c]) * base[c] * point.shade + glossy
        });
    }
    (terms.cloud_shadow, terms.land_shadow) = (1.0, 1.0);
    if let Some(data) = &view.atmosphere {
        (terms.cloud_shadow, terms.land_shadow) = (data.cloud_shadow(point.at), data.land_shadow(point.at));
        let through = data.sunlit(point.at);
        sun = sun.map(|v| v * through);
        let ambient = data.ambient(n);
        terms.sky_light =
            [0, 1, 2].map(|c| ambient[c] * open_sky * base[c] * point.shade * (1.0 - point.metal));
        terms.moon = reflected(n, seen, data.moon, data.moon_color, base, point.metal, point.rough);
        let direction = [0, 1, 2].map(|c| -seen[c] + 2.0 * dot(n, seen) * n[c]);
        let mirrored = data.reflection(direction, point.rough);
        let brdf = ambient::env_brdf(base, point.metal, point.rough, dot(n, seen));
        terms.sky = [0, 1, 2].map(|c| mirrored[c] * brdf[c] * point.shade * open_sky);
    }
    let towards_sun = view.sun.map(|n| -n);
    terms.sun = reflected(n, seen, towards_sun, sun, base, point.metal, point.rough);
    let mut reaches = [Reach::default(); MOST_LIGHTS];
    // The strongest, then those past them (`View3::more`, the loop of `shaders/many.wgsl`): a pixel adds every one, the second loop only those whose cell
    // it is in, which are all that reach it, so the sum is this one.
    let strongest = view.lights.iter().take(view.count.min(LIGHTS as u32) as usize).enumerate();
    #[cfg(feature = "3d")]
    let more =
        view.more.iter().take(MOST_LIGHTS - LIGHTS).enumerate().map(|(j, (_, lamp))| (LIGHTS + j, lamp));
    #[cfg(not(feature = "3d"))]
    let more = std::iter::empty();
    for (i, lamp) in strongest.chain(more) {
        let towards = [0, 1, 2].map(|k| lamp.at[k] - point.at[k]);
        let distance = dot(towards, towards).sqrt();
        let fade = (1.0 - distance / lamp.range).max(0.0);
        let mut radiance = lamp.color.map(|c| c * fade * fade);
        let from_lamp = towards.map(|n| n / distance.max(0.0001));
        let mut cone = 1.0;
        if let Some((aim, inner, outer)) = lamp.cone {
            let x = dot(from_lamp.map(|n| -n), aim);
            let t = ((x - outer) / (inner - outer)).clamp(0.0, 1.0);
            cone = t * t * (3.0 - 2.0 * t);
            radiance = radiance.map(|c| c * cone);
        }
        if view.spot_shadow.is_some_and(|spot| spot.light as usize == i) {
            radiance = radiance.map(|c| c * spotlit);
        }
        terms.lights[i] = reflected(n, seen, from_lamp, radiance, base, point.metal, point.rough);
        reaches[i] = Reach { facing: dot(n, from_lamp), distance, fade: fade * fade, cone };
    }
    if let Some(sky) = view.sky.filter(|_| view.atmosphere.is_none() && point.metal > 0.0) {
        // WGSL reflect(-seen, n) = -seen - 2 * dot(n, -seen) * n.
        let incident = seen.map(|v| -v);
        let along = dot(n, incident);
        let reflected = sky_seen(&sky, [0, 1, 2].map(|c| incident[c] - 2.0 * along * n[c]));
        let facing = sky_seen(&sky, n);
        terms.sky = [0, 1, 2].map(|c| {
            let mirrored = reflected[c] * (1.0 - point.rough) + facing[c] * point.rough;
            mirrored * base[c] * point.metal * point.shade * open_sky
        });
    }
    terms.glow = point.glow;
    (terms, reaches, dot(n, towards_sun))
}
