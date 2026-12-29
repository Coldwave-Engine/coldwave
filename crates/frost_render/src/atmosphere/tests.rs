use super::*;
use frost_core::{Space, Value};
use frost_gfx::Camera;
fn params() -> Params {
    let mut world = World::new();
    let id = world.declare(crate::sky::schema()).unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    world.set(e, id, "model", Value::Str("physical".into())).unwrap();
    Params::read(&world, id, 0, [0.0, 1.7, 0.0]).unwrap()
}
fn checksum(values: impl Iterator<Item = f64>) -> u64 {
    values
        .flat_map(|v| v.to_bits().to_le_bytes())
        .fold(0xcbf29ce484222325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3))
}
#[test]
fn transmission_conserves_energy_and_is_symmetric_about_vertical() {
    let p = params();
    let t = Tables::new(&p);
    assert!(t.trans.iter().flatten().all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
    assert!(t.multi.iter().flatten().all(|v| v.is_finite() && *v >= 0.0 && *v < 10.0));
    let at = [0.0, R + 0.0017, 0.0];
    let a = tables::transmission(at, [0.6, 0.8, 0.0], 20.0, p.turbidity);
    let b = tables::transmission(at, [-0.6, 0.8, 0.0], 20.0, p.turbidity);
    assert_eq!(a, b);
    let horizon = t.sun(at, [1.0, 0.0, 0.0]);
    let zenith = t.sun(at, [0.0, 1.0, 0.0]);
    assert!(zenith[2] > horizon[2] * 2.0, "zenith {zenith:?}, horizon {horizon:?}");
    assert!(horizon[0] > horizon[2], "blue scatters out before red");
    assert_eq!(tables::transmission(at, [0.0, 1.0, 0.0], 0.0, p.turbidity), [1.0; 3]);
}
#[test]
fn tables_are_repeatable_and_have_a_known_checksum() {
    let p = params();
    let a = Tables::new(&p);
    let b = Tables::new(&p);
    assert_eq!(a.trans, b.trans);
    assert_eq!(a.multi, b.multi);
    let hash = checksum(a.trans.iter().chain(&a.multi).flatten().copied());
    println!("sky tables checksum {hash:016x}");
    assert_eq!(hash, 0xddd6a678bbe33d3f);
}
#[test]
fn sun_moon_and_stars_follow_time_and_seed_not_a_wall_clock() {
    let mut p = params();
    p.time = 0.0;
    let sun = crate::sky::day(p.time, p.turn).towards;
    assert!(sun[1] < 0.0 && night::moon(&p)[1] > 0.0);
    p.phase = 0.0;
    assert!(night::moon(&p)[1] < 0.0);
    p.phase = 0.5;
    let mut a = SkyData::default();
    let mut b = SkyData::default();
    night::stars(&mut a, &p, sun, 42);
    night::stars(&mut b, &p, sun, 42);
    assert_eq!(a.texels, b.texels);
    let sum: f32 = a.texels.iter().map(|c| c[3].abs()).sum();
    assert!(sum > 5.0);
    let mut other = SkyData::default();
    night::stars(&mut other, &p, sun, 43);
    assert_ne!(a.texels, other.texels);
    p.seed += 1;
    let mut other = SkyData::default();
    night::stars(&mut other, &p, sun, 42);
    assert_ne!(a.texels, other.texels);
}
#[test]
fn sky_cache_holds_a_step_and_restoring_one_restores_the_texels() {
    let mut world = World::new();
    let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    let camera = Camera::pixels(80.0, 60.0);
    assert!(renderer.frame_lighting(&world, camera).unwrap().atmosphere.is_none());
    world.set(e, id, "model", Value::Str("physical".into())).unwrap();
    let first = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    let held = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    assert!(Arc::ptr_eq(&first, &held));
    let snapshot = world.clone();
    world.advance_change_tick();
    let next = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    assert!(first.same_texture(&next));
    assert_ne!(first.weather, next.weather);
    world = snapshot;
    let restored = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    assert_eq!(first, restored);
}
#[test]
fn a_constant_sky_gives_constant_diffuse_and_prefiltered_light() {
    let mut data = SkyData::default();
    for y in 0..64 {
        for x in 0..64 {
            lighting::write(&mut data, [0, 64, 64, 64], x, y, [0.2, 0.4, 0.6]);
        }
    }
    lighting::derive(&mut data);
    for n in [[0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]] {
        let ambient = data.ambient(n);
        let reflected = data.reflection(n, 0.7);
        for (i, expected) in [0.2, 0.4, 0.6].iter().enumerate() {
            assert!((ambient[i] - expected).abs() < 0.002);
            assert!((reflected[i] - expected).abs() < 0.00001);
        }
    }
}
#[test]
#[ignore = "native timing and CPU-only visual diagnostic, run by hand"]
fn atmosphere_cost() {
    let begin = std::time::Instant::now();
    let tables = Tables::new(&params());
    println!(
        "transmittance + multiple scattering: {:?}; {} values",
        begin.elapsed(),
        tables.trans.len() + tables.multi.len()
    );
    let mut world = World::new();
    let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    world.set(e, id, "model", Value::Str("physical".into())).unwrap();
    let camera = Camera::pixels(640.0, 360.0);
    for (label, advance) in [("cold", false), ("held", false), ("weather step", true)] {
        if advance {
            world.advance_change_tick();
        }
        let begin = std::time::Instant::now();
        let view = renderer.frame_lighting(&world, camera).unwrap();
        println!(
            "{label}: {:?}; atlas {} bytes",
            begin.elapsed(),
            view.atmosphere.as_ref().unwrap().texels.len() * 16
        );
    }
    for (label, time, move_sun) in
        [("weather", 12.0, false), ("time changes", 12.0, true), ("night weather", 0.0, false)]
    {
        world.set(e, id, "time", Value::F32(time)).unwrap();
        std::hint::black_box(renderer.frame_lighting(&world, camera).unwrap());
        let mut samples = Vec::new();
        for i in 0..31 {
            world.advance_change_tick();
            if move_sun {
                world.set(e, id, "time", Value::F32(12.0 + i as f32 * 0.01)).unwrap();
            }
            let begin = std::time::Instant::now();
            let view = renderer.frame_lighting(&world, camera).unwrap();
            samples.push(begin.elapsed());
            std::hint::black_box(view);
        }
        samples.sort();
        println!("{label}: 31 samples, median {:?}, max {:?}", samples[15], samples[30]);
    }
}

#[test]
#[ignore = "CPU-only sky diagnostic, not a kept GPU shot"]
fn sky_diagnostic() {
    let mut world = World::new();
    let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    world.set(e, id, "look", Value::Str("desert".into())).unwrap();
    for (name, time) in [("night", 0.0), ("noon", 12.0), ("sunset", 17.75)] {
        world.set(e, id, "time", Value::F32(time)).unwrap();
        let data = renderer.frame_lighting(&world, Camera::pixels(640.0, 360.0)).unwrap().atmosphere.unwrap();
        let mut ppm = b"P6\n640 360\n255\n".to_vec();
        for y in 0..360 {
            for x in 0..640 {
                let ray = tables::unit([
                    (f64::from(x) - 319.5) / 320.0,
                    0.4 + (179.5 - f64::from(y)) / 320.0,
                    -1.0,
                ]);
                let rgb = data.radiance(ray.map(|v| v as f32));
                ppm.extend(rgb.map(frost_core::srgb_byte));
            }
        }
        std::fs::write(format!("/tmp/sky-{name}.ppm"), ppm).unwrap();
    }
}

#[test]
fn a_painted_sky_drives_lighting_and_a_replaced_picture_invalidates_the_cache() {
    let mut world = World::new();
    let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let sky = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, sky).unwrap();
    world.set(e, sky, "picture", Value::Str("sky.png".into())).unwrap();
    assert_eq!(renderer.image_names(&world).collect::<Vec<_>>(), vec!["sky.png"]);
    renderer.set_image("sky.png", 2, 1, vec![128, 128, 128, 255, 128, 128, 128, 255]).unwrap();
    let camera = Camera::pixels(80.0, 60.0);
    let first = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    let expected = frost_core::linear_of(128);
    for v in first.ambient([0.0, 1.0, 0.0]) {
        assert!((v - expected).abs() < 0.002);
    }
    assert_eq!(first.radiance([0.0, 1.0, 0.0]), [expected; 3]);
    renderer.set_image("sky.png", 2, 1, vec![0, 0, 255, 255, 0, 0, 255, 255]).unwrap();
    let second = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    assert_eq!(second.radiance([0.0, 1.0, 0.0]), [0.0, 0.0, 1.0]);
    assert!(!Arc::ptr_eq(&first, &second));
}
#[test]
fn cloud_coverage_zero_is_clear_and_one_casts_a_soft_shadow() {
    let mut p = params();
    let mut data = SkyData::default();
    clouds::make(&mut data, &p);
    p.coverage = [0.0; 2];
    uniforms::update(&mut data, &p, &Tables::new(&p), [0.0; 3], 0);
    assert_eq!(data.cloud_shadow([12.0, 0.0, 36.0]), 1.0);
    p.coverage = [1.0; 2];
    uniforms::update(&mut data, &p, &Tables::new(&p), [0.0; 3], 0);
    let shade = data.cloud_shadow([12.0, 0.0, 36.0]);
    assert!(shade > 0.0 && shade < 0.95, "{shade}");
}

#[test]
fn night_light_scales_the_moonlight_and_the_night_sky_s_glow_and_nothing_by_day() {
    let lit = |time: f32, night: f64| {
        let mut p = params();
        (p.time, p.night, p.coverage) = (time, night, [0.0; 2]);
        let mut data = SkyData::default();
        data.weather[0][3] = 1.0;
        uniforms::update(&mut data, &p, &Tables::new(&p), [0.0; 3], 0);
        (data.moon_color, data.night_sky([0.0, 1.0, 0.0]), data.weather[6])
    };
    let (moon, glow, _) = lit(0.0, 1.0);
    let (dim_moon, dim_glow, _) = lit(0.0, 0.25);
    assert!(moon[2] > 0.0 && glow[2] > 0.0, "a night has moonlight and a glow: {moon:?} {glow:?}");
    for c in 0..3 {
        assert!((dim_moon[c] - moon[c] * 0.25).abs() <= moon[c] * 1e-6, "{dim_moon:?} {moon:?}");
        assert!((dim_glow[c] - glow[c] * 0.25).abs() <= glow[c] * 1e-6, "{dim_glow:?} {glow:?}");
    }
    assert_eq!(lit(12.0, 1.0).2, lit(12.0, 0.25).2, "noon's light is the same");
}

#[test]
fn every_signed_seed_is_usable_and_noise_tiles_join() {
    let mut p = params();
    p.seed = u64::MAX; // Authored seed = -1.
    let mut data = SkyData::default();
    clouds::make(&mut data, &p);
    for layer in 0..2 {
        let rect = [352, 64 + layer * 64, 64, 64];
        for i in 0..64 {
            let u = i as f32 / 63.0;
            assert_eq!(data.sample(rect, [0.0, u]), data.sample(rect, [1.0, u]));
            assert_eq!(data.sample(rect, [u, 0.0]), data.sample(rect, [u, 1.0]));
        }
    }
}

#[test]
fn stellar_rotation_has_known_quarter_day_positions() {
    for (time, expected) in [(0.0, [1.0, 0.0, 0.0]), (6.0, [0.0, 0.0, -1.0]), (12.0, [-1.0, 0.0, 0.0])] {
        let at = frost_core::quat::rotate(night::stellar_turn(time), [1.0, 0.0, 0.0]);
        for c in 0..3 {
            assert!((at[c] - expected[c]).abs() < 1e-12);
        }
    }
}
#[test]
fn zenith_transmission_matches_earth_optical_depths() {
    let at = [0.0, R + 0.001, 0.0];
    let trans = tables::transmission(at, [0.0, 1.0, 0.0], 100.0, 2.0);
    // Rayleigh beta*8 km, Mie beta*1.2 km, ozone's 15 km triangular column.
    for (c, expected) in [0.9353, 0.8629, 0.7583].iter().enumerate() {
        assert!((trans[c] - expected).abs() < 0.02, "{trans:?}");
    }
}

#[test]
fn incremental_build_matches_settled_build_and_held_frames_do_no_work() {
    let p = params();
    let mut one = rebuild::Build::new(p.clone(), [0.0; 3], 42, None, SkyData::default());
    while !one.slice(None) {}
    one.finish(None);
    let mut two = rebuild::Build::new(p, [0.0; 3], 42, None, SkyData::default());
    let mut slices = 0;
    loop {
        slices += 1;
        if two.slice(None) {
            break;
        }
    }
    two.finish(None);
    assert!(slices > 100);
    assert_eq!(one.data, two.data);

    let mut world = World::new();
    let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    world.set(e, id, "look", Value::Str("desert".into())).unwrap();
    let camera = Camera::pixels(1920.0, 1080.0);
    let first = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    for step in 1..=300 {
        world.advance_change_tick();
        world.set(e, id, "time", Value::F32(12.0 + step as f32 * 0.0005)).unwrap();
        let a = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
        let b = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
        assert!(Arc::ptr_eq(&a, &b), "a read must not advance a slice");
    }
    let next = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    assert!(!first.same_texture(&next), "a replacement must eventually publish");
    renderer.settle_sky(&world, camera);
    let settled = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    let mut fresh = crate::Renderer::in_space(&mut World::new(), false, Space::Three).unwrap();
    let rebuilt = fresh.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    assert_eq!(settled, rebuilt, "capture is independent of live cache history");
}
/// `Sky.air` is that many times the air between the eye and a thing: 4 km at `air = 8` lets
/// through what 4 km of air lets through, eight times over, and `air = 1` is the sky as it
/// was, every texel.
#[test]
fn air_thickens_the_haze_between_the_eye_and_a_thing_and_one_is_the_sky_as_it_was() {
    let lit = |air: Option<f32>| {
        let mut world = World::new();
        let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
        let id = world.component("Sky").unwrap();
        let e = world.spawn();
        world.insert(e, id).unwrap();
        world.set(e, id, "look", Value::Str("clear".into())).unwrap();
        if let Some(air) = air {
            world.set(e, id, "air", Value::F32(air)).unwrap();
        }
        renderer.frame_lighting(&world, Camera::pixels(640.0, 360.0)).unwrap().atmosphere.unwrap()
    };
    let (plain, one, thick) = (lit(None), lit(Some(1.0)), lit(Some(8.0)));
    assert_eq!(plain.texels, one.texels);
    // Up a slope, clear of the rows that end at the ground just below the horizon.
    let far = [0.0, 1200.0, -3800.0];
    let (through, less) = (plain.transmission(far), thick.transmission(far));
    for c in 0..3 {
        let expected = f64::from(through[c]).powf(8.0) as f32;
        // Between the table's 64 distances and 32 heights its texels are mixed in a line.
        assert!((less[c] - expected).abs() < 0.02, "{c}: {} against {expected}", less[c]);
        assert!(less[c] < through[c] - 0.05, "4 km is in haze: {less:?} against {through:?}");
    }
    assert!(less[2] < less[0], "blue is scattered out first: {less:?}");
}
#[test]
fn aerial_ground_limit_and_true_solar_diameter_are_resolved() {
    let mut world = World::new();
    let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    world.set(e, id, "look", Value::Str("clear".into())).unwrap();
    let data = renderer.frame_lighting(&world, Camera::pixels(1920.0, 1080.0)).unwrap().atmosphere.unwrap();
    assert!(data.transmission([0.0, -2.0, 150000.0]).iter().all(|v| *v < 0.00001));
    let below = data.radiance([0.0, -0.0001, -1.0]);
    let above = data.radiance([0.0, 0.0001, -1.0]);
    assert!((below[2] - above[2]).abs() < 0.03, "haze meets horizon: {below:?} {above:?}");
    let centre = data.celestial(data.sun);
    assert!(centre.iter().all(|c| *c > 1.0), "the sun reaches bloom as HDR: {centre:?}");
    let right = tables::unit([-f64::from(data.sun[2]), 0.0, f64::from(data.sun[0])]);
    let off = |r: f64| {
        tables::unit(std::array::from_fn(|c| f64::from(data.sun[c]) + right[c] * r)).map(|v| v as f32)
    };
    assert!(data.celestial(off(0.004))[0] > centre[0] * 0.4);
    assert!(data.celestial(off(0.005))[0] < centre[0] * 0.1);
}

#[test]
fn clear_sky_luminance_and_colour_have_the_expected_angular_range() {
    let mut p = params();
    p.turbidity = 1.6;
    p.albedo = 0.3;
    let t = Tables::new(&p);
    let sun = crate::sky::day(12.0, 0.0).towards;
    let at = [0.0, R + 0.0017, 0.0];
    let zenith = t.radiance(at, [0.0, 1.0, 0.0], sun);
    let horizon = t.radiance(at, tables::unit([-sun[2], 0.035, sun[0]]), sun);
    let luminance = |v: [f64; 3]| v[0] * 0.2126 + v[1] * 0.7152 + v[2] * 0.0722;
    let ratio = luminance(horizon) / luminance(zenith);
    println!("clear noon: zenith {zenith:?}, horizon {horizon:?}, horizon/zenith {ratio}");
    // A clear sky's long near-horizon path is brighter and less blue than its zenith.
    // A broad physical sanity range, not a fitted photographic golden.
    assert!((1.5..8.0).contains(&ratio));
    assert!(zenith[2] > zenith[0] * 2.0);
    assert!(zenith[2] / zenith[0] > horizon[2] / horizon[0]);
}

#[test]
fn paused_weather_edits_update_uniforms_without_rebuilding_the_environment() {
    let mut world = World::new();
    let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    world.set(e, id, "look", Value::Str("desert".into())).unwrap();
    let camera = Camera::pixels(1920.0, 1080.0);
    let first = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    world.set(e, id, "cloud_coverage", Value::F32(0.8)).unwrap();
    world.set(e, id, "wind_x", Value::F32(20.0)).unwrap();
    let next = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    assert!(first.same_texture(&next));
    assert_eq!(next.weather[1][0], 0.8);
    assert!(renderer.atmosphere.pending.is_none());
    // The form of the low clouds is live too: 1 the slab, 2 the soft form.
    assert_eq!(next.weather[0][3], 1.0);
    world.set(e, id, "clouds", Value::Str("soft".into())).unwrap();
    let soft = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    assert_eq!(soft.weather[0][3], 2.0);
}

#[test]
fn adapted_night_and_twilight_light_a_matte_road_through_aces() {
    let mut world = World::new();
    let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    world.set(e, id, "look", Value::Str("desert".into())).unwrap();
    let camera = Camera::pixels(1920.0, 1080.0);
    for time in [0.0, 5.25, 6.0, 18.0, 18.75] {
        world.set(e, id, "time", Value::F32(time)).unwrap();
        renderer.settle_sky(&world, camera);
        let view = renderer.frame_lighting(&world, camera).unwrap();
        let data = view.atmosphere.as_ref().unwrap();
        let ambient = data.ambient([0.0, 1.0, 0.0]);
        // A neutral 18% road, away from specular highlights. Test the actual SH and
        // directional terms through the showcase's exposure-one ACES toe.
        let point = frost_gfx::lit::LitPoint {
            at: [0.0, 0.0, -5.0],
            normal: [0.0, 1.0, 0.0],
            base: [0.18; 3],
            rough: 1.0,
            flat: [0.0, 1.0, 0.0],
            metal: 0.0,
            shade: 1.0,
            glow: [0.0; 3],
        };
        let rgb = frost_gfx::lit::light(&view, &point, 1.0).0.sum();
        let shown = rgb.map(|x| {
            frost_core::srgb_byte((x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0))
        });
        println!("hour {time}: SH {ambient:?}, road linear {rgb:?}, ACES {shown:?}");
        assert!(shown[1] >= 30, "the road vanishes at {time}: {shown:?}");
        if time == 0.0 {
            assert!(shown[2] > shown[0] && shown[2] < 110, "a dim blue-grey night");
        } else {
            assert!(ambient[0] > ambient[2], "warm twilight still reaches the road: {ambient:?}");
        }
    }
}

/// A sky picture 1024 by 512 in stripes eight pixels wide, black and white.
fn striped() -> Vec<u8> {
    let stripe = |x: u32| if (x / 8).is_multiple_of(2) { 255 } else { 0 };
    (0..512).flat_map(|_| (0..1024).flat_map(|x| [stripe(x), stripe(x), stripe(x), 255])).collect()
}

/// A sky of `pixels`, 1024 by 512, turned by each of `turns` in degrees and settled there, seen at
/// `size` texels a side (0: the default).
fn pictured(pixels: Vec<u8>, size: u32, turns: &[f32]) -> Vec<Arc<frost_gfx::SkyData>> {
    let mut world = World::new();
    let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    renderer.set_sky_size(size);
    let sky = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, sky).unwrap();
    world.set(e, sky, "picture", Value::Str("sky.png".into())).unwrap();
    renderer.set_image("sky.png", 1024, 512, pixels).unwrap();
    let camera = Camera::pixels(80.0, 60.0);
    let mut turned = |turn: &f32| {
        world.set(e, sky, "turn", Value::F32(*turn)).unwrap();
        renderer.settle_sky(&world, camera);
        renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap()
    };
    turns.iter().map(&mut turned).collect()
}

#[test]
fn a_pictured_sky_is_seen_from_a_finer_square_and_lit_the_same_whatever_its_size() {
    let [fine, coarse] = [0, 64].map(|size| pictured(striped(), size, &[0.0]).remove(0));
    assert_eq!((fine.picture, fine.size()), (512, [512, 704]), "the default: 512 a side under the atlas");
    assert_eq!((coarse.picture, coarse.size()), (64, [480, 256]));
    // Looking a little above the horizon at the middle of each stripe: the finer square
    // holds the stripes, 64 texels a side cannot (a texel there is wider than a stripe).
    let held = |data: &frost_gfx::SkyData| {
        (0..128)
            .filter(|stripe| {
                let turn = ((f64::from(*stripe) * 8.0 + 4.0) / 1024.0 - 0.5) * std::f64::consts::TAU;
                let ray = [(turn.cos() * 0.96) as f32, 0.28, (turn.sin() * 0.96) as f32];
                let want = if stripe % 2 == 0 { 1.0 } else { 0.0 };
                (data.radiance(ray)[0] - want).abs() < 0.2
            })
            .count()
    };
    assert!(held(&fine) >= 124, "the finer square holds the stripes: {} of 128", held(&fine));
    assert!(held(&coarse) < 100, "64 a side does not: {} of 128", held(&coarse));
    // Its light is worked out from the picture: the same whatever is seen.
    assert_eq!(fine.sh, coarse.sh);
    let up = [0.0, 1.0, 0.0];
    assert_eq!(fine.radiance_low(up), coarse.radiance_low(up));
    for rough in [0.0, 0.5, 1.0] {
        assert_eq!(fine.reflection([0.6, 0.8, 0.0], rough), coarse.reflection([0.6, 0.8, 0.0], rough));
    }
    // What the atlas takes, each of its texels four 32-bit floats.
    let bytes = |data: &frost_gfx::SkyData| data.texels.len() * 16;
    assert_eq!((bytes(&coarse), bytes(&fine)), (480 * 256 * 16, 512 * 704 * 16));
    // No picture, no square: the atlas every sky had.
    assert_eq!(frost_gfx::SkyData::default().size(), frost_gfx::SKY_SIZE);
}

/// A pictured sky gives the light of all of its picture. Of a dark one with a moon four degrees wide
/// that is as much whichever way it is turned, the moon between two texels of the light's square or
/// on one of them.
#[test]
fn a_moon_in_a_pictured_sky_gives_as_much_light_whichever_way_the_sky_is_turned() {
    use std::f64::consts::PI;
    let (high, wide) = (35.0_f64.to_radians(), 2.0_f64.to_radians());
    let (mut pixels, mut mean) = (Vec::new(), 0.0);
    for (y, x) in (0..512).flat_map(|y| (0..1024).map(move |x| (y, x))) {
        let (down, round) = ((f64::from(y) + 0.5) * PI / 512.0, (f64::from(x) + 0.5) * PI / 512.0 - PI);
        let towards = down.sin() * round.cos() * high.cos() + down.cos() * high.sin();
        let value = if towards > wide.cos() { 255 } else { 8 };
        pixels.extend([value, value, value, 255]);
        mean += f64::from(frost_core::linear_of(value)) * down.sin() * PI / (2.0 * 512.0 * 1024.0);
    }
    let skies = pictured(pixels, 0, &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0]);
    // The first of its nine terms, times its basis function, is the mean of all round.
    let all: Vec<f64> = skies.iter().map(|sky| f64::from(sky.sh[0][0]) * 0.282095 / mean).collect();
    let above: Vec<f64> = skies.iter().map(|sky| f64::from(sky.ambient([0.0, 1.0, 0.0])[0])).collect();
    // Read off single pixels, 0.89 to 1.07 of it, and 30 in a hundred less on what looks up.
    assert!(all.iter().all(|part| (part - 1.0).abs() < 0.02), "of its light: {all:?}");
    let spread = above.iter().fold(0.0, |most: f64, n| most.max((n / above[0] - 1.0).abs()));
    assert!(spread < 0.02, "on what looks up: {above:?}");
}

/// The sky that comes is at first the one before, all round and below, whichever of the two has a
/// picture and so an atlas of another width.
#[test]
fn a_pictured_sky_and_one_worked_out_begin_as_the_other_was() {
    let mut world = World::new();
    let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    world.set(e, id, "model", Value::Str("physical".into())).unwrap();
    // Brightest due east, darkest due west and brighter below, with no seam.
    let soft = |x: u32, y: u32| [(x.abs_diff(512) / 3) as u8, (y / 3) as u8, 90, 255];
    let picture = (0..512).flat_map(|y| (0..1024).flat_map(move |x| soft(x, y))).collect();
    renderer.set_image("sky.png", 1024, 512, picture).unwrap();
    let camera = Camera::pixels(80.0, 60.0);
    let mut shown = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    for picture in ["sky.png", ""] {
        world.set(e, id, "picture", Value::Str(picture.into())).unwrap();
        let next = loop {
            world.advance_change_tick();
            let next = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
            if !next.same_texture(&shown) {
                break next;
            }
        };
        assert_eq!((next.blend, next.picture > 0), (0.0, !picture.is_empty()));
        let rays = (0..2000).map(|i| lighting::sphere_direction(i, 2000).map(|v| v as f32));
        // Past the ground's own glow at the horizon, which is drawn live and in no picture.
        for ray in rays.filter(|ray| ray[1].abs() > 0.09) {
            // Seen as its light is: a pictured one's own finer square is not kept.
            let was = if shown.picture > 0 { shown.radiance_low(ray) } else { shown.air(ray) };
            assert_eq!(next.air(ray), was, "to {picture:?} along {ray:?}");
        }
        shown = next;
        for _ in 0..30 {
            world.advance_change_tick();
            shown = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
        }
        assert_eq!(shown.blend, 1.0);
    }
}

/// A sky is worked out over some two hundred steps. Where its picture comes, changes or goes in the
/// middle of that it is ended as it was begun, and the next one has what came.
#[test]
fn a_sky_is_worked_out_to_its_end_with_the_picture_it_was_begun_with() {
    let mut world = World::new();
    let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    world.set(e, id, "model", Value::Str("physical".into())).unwrap();
    // No wind: the clouds, and so their light, are the same at every step.
    for wind in ["wind_x", "wind_z"] {
        world.set(e, id, wind, Value::F32(0.0)).unwrap();
    }
    renderer.set_image("wide.png", 1024, 512, striped()).unwrap();
    renderer.set_image("tiny.png", 4, 2, [90, 140, 250, 255, 60, 40, 20, 255].repeat(4)).unwrap();
    let camera = Camera::pixels(80.0, 60.0);
    let mut see = |picture: &str, hour: f32, whole: bool| {
        world.advance_change_tick();
        world.set(e, id, "picture", Value::Str(picture.into())).unwrap();
        world.set(e, id, "time", Value::F32(hour)).unwrap();
        if whole {
            renderer.settle_sky(&world, camera);
        }
        renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap()
    };
    for (before, after) in [("", "wide.png"), ("wide.png", "tiny.png"), ("tiny.png", "")] {
        let ends = [before, after].map(|picture| see(picture, 12.3, true).sh);
        for steps in [10, 70] {
            let (mut shown, mut came) = (see(before, 12.0, true), Vec::new());
            for step in 0..500 {
                let next = see(if step < steps { before } else { after }, 12.3, false);
                if !next.same_texture(&shown) {
                    came.push(next.sh);
                }
                shown = next;
            }
            assert_eq!(came, ends, "{before:?}, then {after:?} after {steps} steps");
        }
    }
}

/// The soft form of the low clouds against the slab, on the same sky: how much of what is
/// behind a cloud is hidden, across 90 degrees of sky a twentieth of a degree at a time
/// (a fragment of a picture 1080 tall, about), at three heights above the horizon.
#[test]
fn a_soft_cloud_s_rim_thins_out_where_the_slab_s_is_a_step() {
    let mut world = World::new();
    let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    world.set(e, id, "look", Value::Str("alpine".into())).unwrap();
    world.set(e, id, "cloud_coverage", Value::F32(0.5)).unwrap();
    world.set(e, id, "cirrus_coverage", Value::F32(0.0)).unwrap();
    let camera = Camera::pixels(1920.0, 1080.0);
    let mut steepest = |form: &str| {
        world.set(e, id, "clouds", Value::Str(form.into())).unwrap();
        renderer.settle_sky(&world, camera);
        let data = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
        let (mut most, mut covered): (f32, usize) = (0.0, 0);
        for lift in [0.2f32, 0.4, 0.7] {
            let flat = (1.0 - lift * lift).sqrt();
            let mut before = None;
            for i in 0..1800 {
                let turn = (i as f32 * 0.05).to_radians();
                let dir = [turn.sin() * flat, lift, -turn.cos() * flat];
                let hidden = 1.0 - (data.clouds(dir, [1.0; 3])[0] - data.clouds(dir, [0.0; 3])[0]);
                covered += usize::from(hidden > 0.5);
                most = most.max(before.map_or(0.0, |b: f32| (hidden - b).abs()));
                before = Some(hidden);
            }
        }
        (most, covered)
    };
    let (soft, soft_covered) = steepest("soft");
    let (slab, slab_covered) = steepest("");
    assert!(soft_covered > 540 && slab_covered > 540, "clouds in a tenth of the sky at least");
    // Measured: the soft form's steepest rim hides 0.205 more from one fragment to the
    // next, the slab's 0.377 (and the slab is in four flat layers besides).
    assert!(soft < 0.25, "the soft form's steepest rim takes four fragments and more: {soft}");
    assert!(slab > soft * 1.5, "the slab's is half as steep again: {slab}, the soft form's {soft}");
}

/// The sky that is seen is read out of a square of texels with a crease along each of its middle
/// lines, due east, south, west and north. Held to the sky as it is worked out for each ray, no
/// upright stripe stands there: 3.8 steps of 255 did while the creases lay between two texels.
#[test]
fn no_upright_stripe_stands_in_a_clear_sky_at_a_quarter_turn() {
    let mut world = World::new();
    let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    world.set(e, id, "model", Value::Str("physical".into())).unwrap();
    let camera = Camera::pixels(80.0, 60.0);
    for time in [9.0, 12.0, 16.0] {
        world.set(e, id, "time", Value::F32(time)).unwrap();
        renderer.settle_sky(&world, camera);
        let data = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
        let p = Params::read(&world, id, 0, [0.0; 3]).unwrap();
        let (tables, sun) = (Tables::new(&p), crate::sky::day(p.time, p.turn).towards);
        let at = [0.0, R + p.altitude / 1000.0, 0.0];
        for up in [3.0f64, 8.0, 15.0, 30.0, 50.0] {
            let ray = |turn: f64| {
                let (up, turn) = (up.to_radians(), turn.to_radians());
                [turn.sin() * up.cos(), up.sin(), -turn.cos() * up.cos()]
            };
            // How many steps of 255 the sky that is seen is over the one worked out.
            let over = |turn: f64| {
                let ray = ray(turn);
                let exact = tables.radiance(at, ray, sun);
                let step = |light: f64| 255.0 * (1.055 * light.powf(1.0 / 2.4) - 0.055);
                step(f64::from(data.air(ray.map(|v| v as f32))[1])) - step(exact[1] * p.tint[1])
            };
            // Not within ten degrees of the sun: the peak of its glow is narrower than a texel.
            let clear = |turn: &f64| tables::dot(ray(*turn), sun) < 10f64.to_radians().cos();
            for turn in [0.0, 90.0, 180.0, 270.0].into_iter().filter(clear) {
                let stripe = over(turn) - (over(turn - 3.0) + over(turn + 3.0)) / 2.0;
                assert!(stripe.abs() < 0.6, "at {time}, {up} up and {turn} round: {stripe} steps of 255");
            }
        }
    }
}
