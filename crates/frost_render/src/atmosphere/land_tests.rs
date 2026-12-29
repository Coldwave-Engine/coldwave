use super::*;
use frost_core::{Space, Value, World};

/// A ground 2 km a side with a wall 200 m high along z, 300 m west of its middle.
fn walled() -> (World, crate::Renderer, frost_core::Entity) {
    let mut world = World::new();
    let transform = world.declare(Space::Three.transform()).unwrap();
    let mut r = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let (side, size) = (257u32, 2048.0f32);
    let height = |x: u32| if (90..=92).contains(&x) { 200.0 } else { 0.0 };
    let heights: Vec<f32> = (0..side * side).map(|at| height(at % side)).collect();
    r.set_ground("g", (side, [size; 2], &heights), Vec::new()).unwrap();
    let (ground, sky) = (world.component("Ground").unwrap(), world.component("Sky").unwrap());
    let e = world.spawn();
    for id in [transform, ground, sky] {
        world.insert(e, id).unwrap();
    }
    world.set(e, ground, "file", Value::Str("g".into())).unwrap();
    world.set(e, sky, "look", Value::Str("clear".into())).unwrap();
    world.set(e, sky, "land_shadow", Value::Bool(true)).unwrap();
    (world, r, e)
}

fn lit(world: &World, r: &mut crate::Renderer) -> Arc<SkyData> {
    let camera = frost_gfx::Camera::pixels(320.0, 180.0);
    r.frame_lighting(world, camera).unwrap().atmosphere.unwrap()
}

fn settled(world: &World, r: &mut crate::Renderer) -> Arc<SkyData> {
    r.settle_sky(world, frost_gfx::Camera::pixels(320.0, 180.0));
    lit(world, r)
}

#[test]
fn a_wall_shades_the_land_behind_it_as_far_as_the_sun_is_low() {
    let (mut world, mut r, e) = walled();
    let sky = world.component("Sky").unwrap();
    for time in [8.0, 16.0] {
        world.set(e, sky, "time", Value::F32(time)).unwrap();
        let data = settled(&world, &mut r);
        // The wall's top is over x = -296; its shade ends where a ray over it lands.
        let wall = -1024.0 + 91.0 * 8.0;
        let end = wall - data.sun[0] / data.sun[1] * 200.0;
        let way = (end - wall).signum();
        assert!((end - wall).abs() > 100.0, "{time}: a low sun");
        let at = |x: f32, y: f32| data.land_shadow([x, y, 0.0]);
        assert_eq!(at(end - way * 70.0, 0.0), 0.0, "{time}: behind the wall");
        assert_eq!(at(end + way * 70.0, 0.0), 1.0, "{time}: past its shade");
        assert_eq!(at(wall - way * 70.0, 0.0), 1.0, "{time}: on its sunny side");
        assert_eq!(at(end - way * 70.0, 200.0), 1.0, "{time}: over it");
        assert_eq!(at(5000.0, 0.0), 1.0, "{time}: off the ground");
    }
    world.set(e, sky, "land_shadow", Value::Bool(false)).unwrap();
    let data = settled(&world, &mut r);
    assert!((-10..10).all(|x| data.land_shadow([x as f32 * 100.0, 0.0, 0.0]) == 1.0), "off, as it is left");
}

/// A ground that moves takes its shade along, fading, and nothing else of the sky is worked out
/// again for it.
#[test]
fn a_ground_that_moves_changes_its_shade_softly_and_no_other_part_of_the_sky() {
    let (mut world, mut r, e) = walled();
    let sky = world.component("Sky").unwrap();
    world.set(e, sky, "time", Value::F32(16.0)).unwrap();
    let before = settled(&world, &mut r);
    let behind = |x: f32| x - before.sun[0] / before.sun[1] * 200.0 + before.sun[0].signum() * 70.0;
    let (old, new) = ([behind(-296.0), 0.0, 0.0], [behind(204.0), 0.0, 0.0]);
    assert_eq!((before.land_shadow(old), before.land_shadow(new)), (0.0, 1.0));
    let transform = world.component("Transform").unwrap();
    world.set(e, transform, "x", Value::F32(500.0)).unwrap();
    let mut through = Vec::new();
    for _ in 0..40 {
        world.advance_change_tick();
        let data = lit(&world, &mut r);
        through.push(data.land_shadow(new));
        assert_eq!(data.texels[..64], before.texels[..64], "the sky's own texels stay");
    }
    assert!(through.windows(2).all(|w| w[1] <= w[0] && w[0] - w[1] < 0.1), "{through:?}");
    assert_eq!(through[39], 0.0);
    assert_eq!(lit(&world, &mut r).land_shadow(old), 1.0);
}

/// A valley in two tiles: the wall stands in one, its shade falls on the other, and the land is
/// put together once.
#[test]
fn a_wall_in_one_tile_shades_the_next() {
    let tile = |high: f32| Arc::new(Heights::of(64, [1024.0; 2], |x, _| if x >= 61 { high } else { 0.0 }));
    let piece = |heights: &Arc<Heights>, x: f64| Piece {
        heights: Arc::clone(heights),
        middle: [x, 0.0, 0.0],
        scale: [1.0; 3],
    };
    let (wall, flat) = (tile(200.0), tile(0.0));
    let both = [piece(&wall, -512.0), piece(&flat, 512.0)];
    let land = Land::of(both.to_vec()).unwrap();
    let stands = |sun: [f64; 3], x: f64, z: f64| {
        let at =
            [(x + 1024.0) / 2048.0, (z + 512.0) / 1024.0].map(|v| (v * (SIDE - 1) as f64).round() as usize);
        land.shade(sun)[at[1] * SIDE + at[0]]
    };
    let west = [-0.8, 0.6, 0.0]; // from the west, over the wall
    assert!(stands(west, 120.0, 0.0) > 60.0 && stands(west, 120.0, -400.0) > 60.0);
    assert!(stands(west, 400.0, 0.0) < 0.0, "its shade has ended");
    assert!(stands([0.8, 0.6, 0.0], 120.0, 0.0) < 0.0, "the sun on this side of it");
    // From the south-west, along rows and columns both: the shade goes north-east.
    let slant = [-0.5, 0.5, 0.707];
    assert!(stands(slant, 60.0, -100.0) > 60.0, "{}", stands(slant, 60.0, -100.0));
    assert!(land.is_of(both.iter().cloned()));
    assert!(!land.is_of([both[0].clone(), piece(&flat, 520.0)].into_iter()));
    assert!(Land::of(Vec::new()).is_none(), "no ground at all");
}
