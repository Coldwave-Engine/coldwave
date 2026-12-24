//! Actual sky fragments held to the CPU witness, including cloud edges and HDR sun.
use frost_core::{Space, Value, World};
use frost_gfx::{graph::Graph, Batch, Camera, Color, Gfx, GfxError, SkyView};

#[test]
fn cloud_volume_night_and_twilight_fragments_follow_the_cpu_twin() {
    fragments_follow_the_cpu_twin(&[]);
}

/// The soft form's too, at a coverage that fills the frame with rims and bodies.
#[test]
fn soft_cloud_fragments_follow_the_cpu_twin() {
    fragments_follow_the_cpu_twin(&[
        ("clouds", Value::Str("soft".into())),
        ("cloud_coverage", Value::F32(0.5)),
    ]);
}

/// And a sky the clouds have closed, in both forms: half way, and wholly.
#[test]
fn a_closed_sky_s_fragments_follow_the_cpu_twin() {
    for (clouds, coverage) in [("", 1.5), ("", 2.0), ("soft", 2.0)] {
        fragments_follow_the_cpu_twin(&[
            ("clouds", Value::Str(clouds.into())),
            ("cloud_coverage", Value::F32(coverage)),
        ]);
    }
}

fn fragments_follow_the_cpu_twin(fields: &[(&str, Value)]) {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED sky weather parity: no graphics adapter");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    gfx.use_graph(&Graph::implicit_sky()).unwrap();
    let target = gfx.target(96, 64).unwrap();
    let camera = Camera::pixels(96.0, 64.0);
    let mut world = World::new();
    let mut renderer = frost_render::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    world.set(e, id, "look", Value::Str("alpine".into())).unwrap();
    for (field, value) in fields {
        world.set(e, id, field, value.clone()).unwrap();
    }
    for time in [0.0, 5.25, 6.0, 12.0, 17.75, 18.1, 18.75] {
        world.set(e, id, "time", Value::F32(time)).unwrap();
        renderer.settle_sky(&world, camera);
        let mut view = renderer.frame_lighting(&world, camera).unwrap();
        let data = view.atmosphere.clone().unwrap();
        let sky = SkyView {
            ahead: [0.0, 0.6, -0.8],
            right: [1.2, 0.0, 0.0],
            up: [0.0, 0.64, 0.48],
            towards: data.sun,
            ..Default::default()
        };
        view.sky = Some(sky);
        let batch = Batch { view, ..Batch::new(Color::rgb(0), camera, &[]) };
        gfx.render(&target, &batch, &[], &[]);
        let pixels = gfx.read(&target).unwrap();
        for y in 0..64 {
            for x in 0..96 {
                let dx = (x as f32 + 0.5) / 48.0 - 1.0;
                let dy = 1.0 - (y as f32 + 0.5) / 32.0;
                let ray: [f32; 3] =
                    std::array::from_fn(|c| sky.ahead[c] + dx * sky.right[c] + dy * sky.up[c]);
                let length = ray.iter().map(|v| v * v).sum::<f32>().sqrt();
                // A fragment's spread: the view's `up` (0.8 long) over half the 64 rows.
                let want = data.seen(ray.map(|v| v / length), 0.8 / 32.0).map(frost_core::srgb_byte);
                let at = (y * 96 + x) * 4;
                for c in 0..3 {
                    assert!(
                        pixels[at + c].abs_diff(want[c]) <= 2,
                        "hour {time}, pixel {x},{y}: GPU {:?}, CPU {want:?}",
                        &pixels[at..at + 3]
                    );
                }
            }
        }
    }
}

/// A pictured sky's fragments are its finer square's, as the CPU twin reads it: stripes
/// eight pixels wide in a picture 1024 across are in the frame, which the 64 texels a
/// side its light is worked out from cannot hold.
#[test]
fn a_pictured_sky_is_drawn_from_its_finer_square_as_the_cpu_twin_reads_it() {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED pictured sky parity: no graphics adapter");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    gfx.use_graph(&Graph::implicit_sky()).unwrap();
    let target = gfx.target(96, 64).unwrap();
    let camera = Camera::pixels(96.0, 64.0);
    let mut world = World::new();
    let mut renderer = frost_render::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let id = world.component("Sky").unwrap();
    let e = world.spawn();
    world.insert(e, id).unwrap();
    world.set(e, id, "picture", Value::Str("sky.png".into())).unwrap();
    let stripe = |x: u32| if (x / 8).is_multiple_of(2) { 255 } else { 0 };
    let striped: Vec<u8> =
        (0..512).flat_map(|_| (0..1024).flat_map(|x| [stripe(x), stripe(x), stripe(x), 255])).collect();
    renderer.set_image("sky.png", 1024, 512, striped).unwrap();
    renderer.settle_sky(&world, camera);
    let mut view = renderer.frame_lighting(&world, camera).unwrap();
    let data = view.atmosphere.clone().unwrap();
    assert_eq!(data.picture, 512);
    // A narrow view (about 14 degrees across) a little above the horizon.
    let sky = SkyView {
        ahead: [0.0, 0.25, -0.97],
        right: [0.12, 0.0, 0.0],
        up: [0.0, 0.08, 0.02],
        ..Default::default()
    };
    view.sky = Some(sky);
    let batch = Batch { view, ..Batch::new(Color::rgb(0), camera, &[]) };
    gfx.render(&target, &batch, &[], &[]);
    let pixels = gfx.read(&target).unwrap();
    let (mut far, mut coarse) = (0, 0);
    for y in 0..64 {
        for x in 0..96 {
            let dx = (x as f32 + 0.5) / 48.0 - 1.0;
            let dy = 1.0 - (y as f32 + 0.5) / 32.0;
            let ray: [f32; 3] = std::array::from_fn(|c| sky.ahead[c] + dx * sky.right[c] + dy * sky.up[c]);
            let length = ray.iter().map(|v| v * v).sum::<f32>().sqrt();
            let ray = ray.map(|v| v / length);
            let want = data.radiance(ray).map(frost_core::srgb_byte);
            let low = data.radiance_low(ray).map(frost_core::srgb_byte);
            let at = (y * 96 + x) * 4;
            far += usize::from(pixels[at].abs_diff(want[0]) > 6);
            coarse += usize::from(pixels[at].abs_diff(low[0]) > 40);
        }
    }
    // A stripe's edge is steep: a few fragments there may round another way.
    assert!(far <= 96 * 64 / 50, "GPU as the CPU twin's finer square: {far} fragments apart");
    assert!(coarse > 96 * 64 / 4, "and not the 64 texels a side: only {coarse} fragments differ");
}
