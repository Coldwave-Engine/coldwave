//! Hand-computable cases of the mesh shader, without a graphics adapter.
use frost_gfx::{
    lit::{light, LitPoint},
    SkyView, View3,
};

fn point() -> LitPoint {
    LitPoint {
        at: [0.0; 3],
        flat: [0.0, 0.0, 1.0],
        normal: [0.0, 0.0, 1.0],
        base: [0.5; 3],
        metal: 0.5,
        rough: 0.25,
        shade: 0.5,
        glow: [0.0; 3],
    }
}

fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[test]
fn metal_reflects_the_sky_in_linear_light_after_its_srgb_gradient() {
    let sky = SkyView {
        zenith: [0.8, 0.6, 0.4],
        horizon: [0.4, 0.3, 0.2],
        ground: [0.2, 0.1, 0.05],
        ..SkyView::default()
    };
    // Seen = (0,+/-.8,.6), n = +Z. Reflection is (0,-/+.8,.6).
    // Below: ground. Above: 1-(1-.8)^3 = .992 of zenith in sRGB, THEN linear.
    for (eye, reflected) in [
        ([0.0, 4.0, 3.0], sky.ground),
        ([0.0, -4.0, 3.0], [0, 1, 2].map(|c| sky.horizon[c] * (1.0 - 0.992) + sky.zenith[c] * 0.992)),
    ] {
        let view = View3 { eye, sky: Some(sky), ..View3::default() };
        for rough in [0.0, 0.25, 1.0] {
            let p = LitPoint { rough, ..point() };
            let terms = light(&view, &p, 1.0).0;
            let expected = [0, 1, 2].map(|c| {
                (linear(reflected[c]) * (1.0 - rough) + linear(sky.horizon[c]) * rough) * 0.5 * 0.5 * 0.5
            });
            for (got, expected) in terms.sum().into_iter().zip(expected) {
                assert!((got - expected).abs() < 1e-7, "{got} != {expected}");
            }
        }
    }
}

#[test]
fn nonmetal_and_no_sky_keep_the_old_sum_bits() {
    let p = LitPoint { metal: 0.0, glow: [0.01, 0.02, 0.03], ..point() };
    let view = View3 { eye: [0.0, 0.0, 1.0], ambient: [0.4, 0.8, 1.2], ..View3::default() };
    let expected = [0.11f32, 0.22, 0.33].map(f32::to_bits);
    assert_eq!(light(&view, &p, 1.0).0.sum().map(f32::to_bits), expected);
    assert_eq!(
        light(&View3 { sky: Some(SkyView::default()), ..view }, &p, 1.0).0.sum().map(f32::to_bits),
        expected
    );
}

#[test]
fn coverage_is_applied_after_haze_and_before_byte_rounding() {
    let view = View3 {
        eye: [0.0, 0.0, 1.0],
        haze: Some([0.0, 2.0]),
        sky: Some(SkyView { horizon: [0.8; 3], ..SkyView::default() }),
        ..View3::default()
    };
    let terms = frost_gfx::lit::Terms { ambient: [0.25; 3], ..Default::default() };
    // Distance 1: smoothstep(0,2,1)=.5. encoded(.25)=.5370987; mix with .8,
    // then cover .25, then *255 -> 42.619... -> 43. No intermediate byte rounding.
    assert_eq!(frost_gfx::lit::covered_pixel(&view, &terms, [0.0; 3], 0.25), [43; 3]);
    assert_eq!(frost_gfx::lit::covered_pixel(&view, &terms, [0.0; 3], 0.0), [0; 3]);
}

#[test]
fn sky_is_added_after_lights_and_before_emission() {
    let terms =
        frost_gfx::lit::Terms { ambient: [1.0; 3], sky: [3e-7; 3], glow: [1.0; 3], ..Default::default() };
    assert_eq!(terms.sum().map(f32::to_bits), [(1.0f32 + 3e-7 + 1.0).to_bits(); 3]);
    assert_ne!((1.0f32 + 3e-7 + 1.0).to_bits(), (1.0f32 + 1.0 + 3e-7).to_bits());
}

#[test]
fn torch_shadow_attenuates_only_its_light_and_no_opt_in_changes_nothing() {
    use frost_gfx::{PointLight, Shadow, SpotShadow};
    let lamp = PointLight {
        at: [0.0, 0.0, 2.0],
        color: [1.0; 3],
        range: 20.0,
        cone: Some(([0.0, 0.0, -1.0], 0.9, 0.8)),
        fog: 0.0,
    };
    let mut view = View3 {
        eye: [0.0, 0.0, 3.0],
        ambient: [0.1; 3],
        count: 2,
        lights: [lamp; frost_gfx::LIGHTS],
        ..View3::default()
    };
    let full = light(&view, &point(), 1.0).0;
    assert_eq!(full, frost_gfx::lit::light_with_spot(&view, &point(), 1.0, 0.0).0);
    view.spot_shadow =
        Some(SpotShadow { light: 1, shadow: Shadow { clip: view.clip, lift: 0.01, bias: 0.0001 } });
    let dark = frost_gfx::lit::light_with_spot(&view, &point(), 1.0, 0.0).0;
    assert_eq!(dark.lights[0], full.lights[0]);
    assert_eq!(dark.ambient, full.ambient);
    assert_eq!(dark.lights[1], [0.0; 3]);
    let half = frost_gfx::lit::light_with_spot(&view, &point(), 1.0, 0.5).0;
    assert_eq!(half.lights[1], full.lights[1].map(|c| c * 0.5));
}

#[test]
fn torch_cone_is_whole_inside_inner_soft_between_and_dark_outside() {
    use frost_gfx::PointLight;
    let lamp = PointLight {
        at: [0.0; 3],
        range: 20.0,
        color: [1.0; 3],
        cone: Some(([0.0, 0.0, -1.0], 0.9, 0.8)),
        fog: 0.0,
    };
    let view =
        View3 { eye: [0.0, 0.0, 1.0], lights: [lamp; frost_gfx::LIGHTS], count: 1, ..View3::default() };
    for (cosine, expected) in [(1.0_f32, 1.0), (0.95, 1.0), (0.85, 0.5), (0.7, 0.0)] {
        let p = LitPoint { at: [(1.0 - cosine * cosine).sqrt(), 0.0, -cosine], ..point() };
        let reach = light(&view, &p, 1.0).1[0];
        assert!((reach.cone - expected).abs() < 1e-5, "{reach:?}");
    }
    let p = LitPoint { at: [0.0, 0.0, -20.0], ..point() };
    assert_eq!(light(&view, &p, 1.0).0.lights[0], [0.0; 3]);
}

#[test]
fn interior_fog_is_exponential_squared_in_its_own_colour_without_a_sky() {
    use frost_gfx::lit::{covered_pixel, haze, Terms};
    let view = View3 { fog: Some([0.2, 0.4, 0.6, 0.058]), ..View3::default() };
    let terms = Terms { ambient: [0.25; 3], ..Terms::default() };
    let mut previous = 0.0;
    for distance in [0.0_f32, 1.0, 10.0, 20.0, 34.0, 100.0] {
        let at = [0.0, 0.0, distance];
        let expected = 1.0 - (-f64::from(0.058_f32 * distance).powi(2)).exp();
        let weight = haze(&view, at);
        assert!((f64::from(weight) - expected).abs() < 1e-6);
        assert!(weight >= previous);
        previous = weight;
        let rgb =
            [0.2, 0.4, 0.6].map(|c| ((0.5370987 * (1.0 - weight) + c * weight) * 255.0_f32).round() as u8);
        assert_eq!(covered_pixel(&view, &terms, at, 1.0), rgb);
        assert_eq!(covered_pixel(&view, &terms, at, 0.0), [0; 3]);
    }
    assert_eq!(covered_pixel(&view, &terms, [0.0, 0.0, 100.0], 1.0), [51, 102, 153]);
}

#[test]
fn fog_off_and_a_sky_preserve_the_previous_fog_and_pixel_bits() {
    use frost_gfx::lit::{haze, hazed_pixel, Terms};
    let terms = Terms { ambient: [0.25; 3], ..Terms::default() };
    let at = [0.0, 0.0, 10.0];
    for density in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let off = View3 { fog: Some([1.0, 0.0, 1.0, density]), ..View3::default() };
        assert_eq!(haze(&off, at).to_bits(), 0.0_f32.to_bits());
        assert_eq!(hazed_pixel(&off, &terms, at), terms.pixel());
    }
    for haze_range in [None, Some([0.0, 20.0])] {
        let sky = View3 {
            sky: Some(SkyView { horizon: [0.4; 3], ..SkyView::default() }),
            haze: haze_range,
            ..View3::default()
        };
        let fog = View3 { fog: Some([1.0, 0.0, 1.0, 10.0]), ..sky.clone() };
        assert_eq!(haze(&fog, at).to_bits(), haze(&sky, at).to_bits());
        assert_eq!(hazed_pixel(&fog, &terms, at), hazed_pixel(&sky, &terms, at));
    }
}

/// Ambient occlusion multiplies a point's `shade` and nothing else (`open` in mesh.wgsl):
/// the light that is everywhere and the sky a metal mirrors go down by it, to the bit, and
/// the sun's light, every lamp's and the glow are the very same numbers.
#[test]
fn occlusion_shades_the_ambient_light_and_the_mirrored_sky_and_no_direct_light() {
    let sky = SkyView { zenith: [0.8, 0.6, 0.4], horizon: [0.4, 0.3, 0.2], ..SkyView::default() };
    let mut view = View3 {
        ambient: [0.3, 0.4, 0.5],
        sun: [0.2, -0.3, -0.9],
        sun_color: [1.0, 0.9, 0.8],
        eye: [0.5, 1.0, 3.0],
        sky: Some(sky),
        count: 2,
        ..View3::default()
    };
    view.lights[0] = frost_gfx::PointLight {
        at: [1.0, 1.0, 2.0],
        range: 6.0,
        color: [0.9, 0.2, 0.1],
        cone: None,
        fog: 0.0,
    };
    view.lights[1] = frost_gfx::PointLight {
        at: [-1.0, 0.5, 1.5],
        range: 5.0,
        color: [0.1, 0.8, 0.3],
        cone: Some(([0.5, -0.25, -0.75], 0.9, 0.5)),
        fog: 0.0,
    };
    let open = LitPoint { shade: 1.0, glow: [0.25, 0.5, 0.75], ..point() };
    let closed = LitPoint { shade: 0.25, ..open };
    let (lit, ..) = light(&view, &open, 1.0);
    let (shaded, ..) = light(&view, &closed, 1.0);
    assert!(lit.sun.iter().chain(lit.lights[0].iter()).chain(lit.lights[1].iter()).all(|c| *c > 0.0));
    assert_eq!((shaded.sun, shaded.lights, shaded.glow), (lit.sun, lit.lights, lit.glow));
    assert!(lit.ambient.iter().chain(lit.sky.iter()).all(|c| *c > 0.0));
    assert_eq!(shaded.ambient, lit.ambient.map(|c| c * 0.25));
    assert_eq!(shaded.sky, lit.sky.map(|c| c * 0.25));
}

/// A normal is turned by the placement where it scales every way alike (the same sums as
/// before, to the bit) and by its inverse transpose where it does not, so it still stands
/// on the surface; a mirrored thing's normals still point out.
#[test]
fn a_normal_is_turned_by_the_inverse_transpose_where_a_thing_is_scaled_unevenly() {
    use frost_gfx::lit::turned_normal;
    let unit = |v: [f32; 3]| {
        let long = v.iter().map(|c| c * c).sum::<f32>().sqrt();
        v.map(|c| c / long)
    };
    // A turn of 36.87 degrees about y (a 3, 4, 5 triangle), twice as large: every way alike.
    let turn = [[1.6, 0.0, 1.2], [0.0, 2.0, 0.0], [-1.2, 0.0, 1.6]];
    let n = [0.6, 0.0, 0.8];
    let plain = turn.map(|r| r[0] * n[0] + r[1] * n[1] + r[2] * n[2]);
    assert_eq!(turned_normal(turn, n), plain, "alike every way: the matrix times the normal, to the bit");
    // A ball three times as tall: the normal of a point 45 degrees up its side leans out,
    // (1/a, 1/b) of its place and not (a, b) of it.
    let tall = [[1.0, 0.0, 0.0], [0.0, 3.0, 0.0], [0.0, 0.0, 1.0]];
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let got = unit(turned_normal(tall, [half, half, 0.0]));
    let want = unit([1.0, 1.0 / 3.0, 0.0]);
    assert!((got[0] - want[0]).abs() < 1e-6 && (got[1] - want[1]).abs() < 1e-6, "{got:?} for {want:?}");
    let wrong = unit([1.0, 3.0, 0.0]);
    assert!((got[1] - wrong[1]).abs() > 0.5, "not the matrix times the normal: {got:?}");
    // Mirrored in y (a reflection under a floor): the normal is mirrored with it.
    let mirrored = [[1.0, 0.0, 0.0], [0.0, -3.0, 0.0], [0.0, 0.0, 1.0]];
    let got = unit(turned_normal(mirrored, [half, half, 0.0]));
    assert!(got[0] > 0.9 && got[1] < -0.3, "still pointing out of the mirrored thing: {got:?}");
}

/// A light past the strongest (`View3::more`) gives the point what it would give as one of
/// them, at its place after them, and the sum adds it after them; one out of its reach
/// gives nothing.
#[test]
fn a_light_past_the_strongest_gives_what_it_would_as_one_of_them() {
    use frost_gfx::{PointLight, LIGHTS};
    let near = PointLight { at: [1.0, 1.0, 2.0], range: 6.0, color: [0.9, 0.2, 0.1], cone: None, fog: 0.0 };
    let other = PointLight {
        at: [-1.0, 0.5, 1.5],
        range: 5.0,
        color: [0.1, 0.8, 0.3],
        cone: Some(([0.5, -0.25, -0.75], 0.9, 0.5)),
        fog: 0.0,
    };
    let far = PointLight { at: [40.0, 0.0, 0.0], range: 3.0, color: [1.0; 3], cone: None, fog: 0.0 };
    let base = View3 { eye: [0.5, 1.0, 3.0], count: 2, ..View3::default() };
    let mut both = base.clone();
    (both.lights[0], both.lights[1]) = (near, other);
    let mut split = View3 { count: 1, more: vec![(7, other), (9, far)], ..base };
    split.lights[0] = near;
    let (whole, reached, _) = light(&both, &point(), 1.0);
    let (parted, reached_too, _) = light(&split, &point(), 1.0);
    assert_eq!(parted.lights[0], whole.lights[0]);
    assert_eq!(parted.lights[LIGHTS], whole.lights[1]);
    assert!(whole.lights[1].iter().all(|c| *c > 0.0), "{:?}", whole.lights[1]);
    assert_eq!(reached_too[LIGHTS], reached[1]);
    assert_eq!(parted.lights[LIGHTS + 1], [0.0; 3], "out of its reach");
    assert_eq!(reached_too[LIGHTS + 1].fade, 0.0);
    assert_eq!(parted.sum(), whole.sum(), "the same terms in the same order");
}

/// The white furnace of baked light's glossy part: under baked light the same every way, a
/// surface gives back its colour times that light, metal or not, at any angle. A plaster's
/// diffuse part gives what its reflection (the environment fit, `env_brdf`) does not, so a
/// white one gives the light back whole; a metal has no diffuse part, and its reflection is
/// its colour (F0) times the light seen face on, whole when white and smooth. A rough metal gives `1 - 0.28 r` of
/// it, the fit's own loss at roughness `r`. The device's lit pass is held to this twin by
/// `frost_remote`'s `tests/light.rs`.
#[test]
fn under_baked_light_the_same_every_way_a_white_surface_gives_that_light_back() {
    let light = 0.625f32; // a half float exactly, as the probes keep it
    let probe = frost_gfx::Probe { sh: [[light, 0.0, 0.0, 0.0]; 3], sky: [1.0; 8], open: true };
    let grid = frost_gfx::Grid {
        origin: [-2.0; 3],
        spacing: 1.0,
        counts: [5; 3],
        probes: std::sync::Arc::new(vec![probe; 125]),
        faces: Vec::new(),
    };
    let baked = frost_gfx::Baked::new(vec![grid]).map(std::sync::Arc::new);
    let view = View3 { eye: [0.0, 0.0, 3.0], baked, ..View3::default() };
    for (normal, at) in
        [([0.0, 0.0, 1.0], [0.0; 3]), ([0.6, 0.0, 0.8], [0.1, 0.0, 0.0]), ([0.0, 0.96, 0.28], [0.0; 3])]
    {
        for rough in [0.0f32, 0.3, 1.0] {
            for (metal, base) in [(0.0, [1.0; 3]), (1.0, [1.0; 3]), (1.0, [0.9, 0.6, 0.3])] {
                // A coloured metal at an angle reflects more than its F0 (Fresnel): face on.
                if base[2] < 1.0 && normal[2] < 1.0 {
                    continue;
                }
                let p = LitPoint { at, flat: normal, normal, base, metal, rough, shade: 1.0, glow: [0.0; 3] };
                let sum = light_of(&view, &p);
                let kept = if metal > 0.0 { 1.0 - 0.28 * rough } else { 1.0 };
                for c in 0..3 {
                    let expected = light * base[c] * kept;
                    assert!(
                        (sum[c] - expected).abs() < 1e-6,
                        "metal {metal}, rough {rough}, facing {normal:?}: {sum:?}, not {expected}"
                    );
                }
            }
        }
    }
}

fn light_of(view: &View3, p: &LitPoint) -> [f32; 3] {
    light(view, p, 1.0).0.sum()
}

/// A Sky's ground fog: none at all without one (to the bit), none nearer than its start,
/// thicker low than high, and the closed form is the ray's integral of a fog thinning by e
/// each `height` up (summed here in ten thousand small steps).
#[test]
fn ground_fog_is_the_integral_of_an_exponential_air_and_none_without_one() {
    use frost_gfx::lit::{ground_fog, hazed_pixel, Terms};
    let sky = SkyView { horizon: [0.4; 3], ..SkyView::default() };
    let clear = View3 { sky: Some(sky), eye: [0.0, 2.0, 0.0], ..View3::default() };
    let foggy = View3 { ground_fog: Some([0.05, 4.0, 10.0]), ..clear.clone() };
    let terms = Terms { ambient: [0.25; 3], ..Terms::default() };
    for off in [[0.0, -1.0, 30.0], [3.0, 0.0, -80.0], [0.0, 40.0, 50.0]] {
        assert_eq!(ground_fog(&clear, off).to_bits(), 1.0_f32.to_bits());
        let at = [off[0], off[1] + 2.0, off[2]];
        assert_eq!(hazed_pixel(&clear, &terms, at), terms.pixel());
    }
    assert_eq!(ground_fog(&foggy, [0.0, -1.0, 9.0]), 1.0, "nearer than its start");
    let no_sky = View3 { sky: None, ..foggy.clone() };
    assert_eq!(ground_fog(&no_sky, [0.0, -1.0, 90.0]), 1.0, "only with a sky");
    for off in [[0.0, -1.5, 60.0], [0.0, 0.0, 200.0], [20.0, 30.0, 90.0], [0.0, 6.0, 0.5]] {
        let far = off.iter().map(|n| f64::from(*n) * f64::from(*n)).sum::<f64>().sqrt();
        let (start, steps) = (10.0_f64, 10_000);
        let mut depth = 0.0;
        if far > start {
            let step = (far - start) / f64::from(steps);
            for i in 0..steps {
                let t = start + (f64::from(i) + 0.5) * step;
                let y = 2.0 + f64::from(off[1]) / far * t;
                depth += 0.05 * (-y / 4.0).exp() * step;
            }
        }
        let through = f64::from(ground_fog(&foggy, off));
        assert!((through - (-depth).exp()).abs() < 1e-4, "{off:?}: {through} against {}", (-depth).exp());
    }
    // Seen from high up, straight down: the air from 85 m to the ground, e^-1 at a fog of
    // 1 thinning by e a metre, however little of it is near the eye.
    let above = View3 { eye: [0.0, 85.0, 0.0], ground_fog: Some([1.0, 1.0, 0.0]), ..clear.clone() };
    let down = ground_fog(&above, [0.0, -85.0, 0.0]);
    assert!((down - (-1.0f32).exp()).abs() < 1e-3, "{down}");
    let low = ground_fog(&foggy, [0.0, -1.9, 120.0]);
    let high = ground_fog(&foggy, [0.0, 30.0, 120.0]);
    assert!(low < 0.2 && high > low + 0.3, "low {low}, high {high}");
    let pixel = hazed_pixel(&foggy, &terms, [0.0, 0.1, 120.0]);
    assert!(pixel.iter().all(|&c| c.abs_diff(102) <= 6), "deep in it the pixel is the horizon's: {pixel:?}");
}
