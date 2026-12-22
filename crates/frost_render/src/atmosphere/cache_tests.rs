//! Cache regressions need no graphics adapter: these are the inputs a draw resolves.
use super::*;
use frost_core::{Space, Value};
use frost_gfx::Camera;

fn still(settle: bool, pictured: bool) {
    let mut world = World::new();
    let mut renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let sky = world.component("Sky").unwrap();
    let entity = world.spawn();
    world.insert(entity, sky).unwrap();
    world.set(entity, sky, "model", Value::Str("physical".into())).unwrap();
    for field in ["cloud_coverage", "cirrus_coverage", "wind_x", "wind_z"] {
        world.set(entity, sky, field, Value::F32(0.0)).unwrap();
    }
    if pictured {
        renderer.set_image("sky.png", 2, 1, vec![128; 8]).unwrap();
        world.set(entity, sky, "picture", Value::Str("sky.png".into())).unwrap();
    }
    let camera = Camera::pixels(80.0, 60.0);
    let first = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    frost_profile::end_frame();
    for step in 1..=960 {
        world.advance_change_tick();
        let checksum = world.checksum();
        if settle {
            renderer.settle_sky(&world, camera);
        }
        let next = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
        frost_profile::end_frame();
        assert!(
            frost_profile::last_frame().spans.iter().all(|s| s.name != "sky.slice" || s.count == 0),
            "unchanged sky rebuilt at step {step}, settle={settle}, pictured={pictured}"
        );
        assert!(renderer.atmosphere.pending.is_none());
        assert!(first.same_texture(&next));
        assert_eq!(world.checksum(), checksum, "drawing must never write the world");
    }
}

#[test]
fn still_live_skies_never_rebuild_on_a_timer() {
    still(false, false);
    still(false, true);
}

#[test]
fn still_captured_skies_reuse_the_settled_environment() {
    still(true, false);
    still(true, true);
}

fn sky() -> (World, crate::Renderer, frost_core::Entity, frost_core::ComponentId) {
    let mut world = World::new();
    let renderer = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let entity = world.spawn();
    world.insert(entity, id).unwrap();
    world.set(entity, id, "model", Value::Str("physical".into())).unwrap();
    (world, renderer, entity, id)
}

#[test]
fn sun_threshold_wraps_and_altitude_bands_ignore_camera_bob() {
    let (mut world, mut renderer, entity, id) = sky();
    let mut view = View3 { eye: [0.0, 5.0, 0.0], ..View3::default() };
    renderer.physical_sky(&world, &mut view);
    for i in 1..=300 {
        world.advance_change_tick();
        view.eye = [i as f32, 5.0 + (i % 5) as f32 * 0.1, -i as f32];
        renderer.physical_sky(&world, &mut view);
        assert!(renderer.atmosphere.pending.is_none());
    }
    world.set(entity, id, "time", Value::F32(12.01)).unwrap();
    renderer.physical_sky(&world, &mut view);
    assert!(renderer.atmosphere.pending.is_none(), "less than 0.3 degrees");
    world.set(entity, id, "time", Value::F32(12.03)).unwrap();
    renderer.physical_sky(&world, &mut view);
    assert!(renderer.atmosphere.pending.is_some(), "more than 0.3 degrees");

    let p = Params::read(&world, id, 0, [0.0, 5.0, 0.0]).unwrap();
    let mut built = invalidation::Environment { p: p.clone(), eye: [0.0; 3], step: 0, exact: true };
    let mut next = p.clone();
    next.altitude = 19.9;
    assert!(!built.changed(&next));
    next.altitude = 20.0;
    assert!(built.changed(&next), "crossing the 20 metre band");
    built.p.time = 23.999;
    next = built.p.clone();
    next.time = 0.001;
    assert!(!built.changed(&next), "midnight is not a jump");
    built.p.turn = 359.999;
    next.turn = 0.001;
    assert!(!built.changed(&next), "azimuth also wraps");
    let base = world.clone();
    let built = invalidation::Environment { p, eye: [0.0; 3], step: 0, exact: true };
    for field in ["turbidity", "albedo", "altitude", "haze", "haze_far", "moon_phase", "night_light"] {
        world = base.clone();
        world.set(entity, id, field, Value::F32(100.0)).unwrap();
        let next = Params::read(&world, id, 0, [0.0, 5.0, 0.0]).unwrap();
        assert!(built.changed(&next), "{field} must invalidate");
    }
    world = base.clone();
    world.set(entity, id, "air", Value::F32(8.0)).unwrap();
    assert!(built.changed(&Params::read(&world, id, 0, [0.0, 5.0, 0.0]).unwrap()), "air must invalidate");
}

#[test]
fn settling_after_live_weather_or_small_sun_moves_matches_a_fresh_build() {
    let (mut world, mut renderer, entity, id) = sky();
    let camera = Camera::pixels(80.0, 60.0);
    renderer.frame_lighting(&world, camera).unwrap();
    for (time, wind) in [(12.001, 0.0), (12.001, 8.0), (0.0, 0.0)] {
        world.set(entity, id, "time", Value::F32(time)).unwrap();
        world.set(entity, id, "wind_x", Value::F32(wind)).unwrap();
        world.advance_change_tick();
        renderer.frame_lighting(&world, camera).unwrap();
        renderer.settle_sky(&world, camera);
        let settled = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
        let mut fresh = crate::Renderer::in_space(&mut World::new(), false, Space::Three).unwrap();
        let expected = fresh.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
        assert_eq!(settled, expected, "capture must not depend on earlier frames");
        world.advance_change_tick();
        renderer.settle_sky(&world, camera);
        let settled = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
        let mut fresh = crate::Renderer::in_space(&mut World::new(), false, Space::Three).unwrap();
        let expected = fresh.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
        assert_eq!(settled, expected, "drift and stellar twinkle affect captured light");
    }
}

#[test]
fn changing_picture_resolution_invalidates_a_held_sky() {
    let (mut world, mut renderer, entity, id) = sky();
    world.set(entity, id, "picture", Value::Str("sky.png".into())).unwrap();
    renderer.set_image("sky.png", 256, 128, vec![128; 256 * 128 * 4]).unwrap();
    let camera = Camera::pixels(80.0, 60.0);
    let first = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    assert_eq!(first.picture, 128);
    renderer.set_sky_size(64);
    let next = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    assert_eq!(next.picture, 64);
    assert!(!first.same_texture(&next));
    renderer.set_sky_size(64);
    let held = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    assert!(Arc::ptr_eq(&next, &held));
}

#[test]
fn a_capture_cancels_a_reverted_live_build_even_when_it_can_reuse_the_atlas() {
    let (mut world, mut renderer, entity, id) = sky();
    for field in ["cloud_coverage", "cirrus_coverage", "wind_x", "wind_z"] {
        world.set(entity, id, field, Value::F32(0.0)).unwrap();
    }
    let camera = Camera::pixels(80.0, 60.0);
    let first = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    world.advance_change_tick();
    world.set(entity, id, "time", Value::F32(12.03)).unwrap();
    renderer.frame_lighting(&world, camera).unwrap();
    assert!(renderer.atmosphere.pending.is_some());
    world.set(entity, id, "time", Value::F32(12.0)).unwrap();
    renderer.settle_sky(&world, camera);
    let next = renderer.frame_lighting(&world, camera).unwrap().atmosphere.unwrap();
    assert!(renderer.atmosphere.pending.is_none());
    assert!(first.same_texture(&next));
}
