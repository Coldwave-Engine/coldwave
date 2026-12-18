//! A phone's touch controls drawn on a real graphics adapter, off-screen: the picture a
//! phone shows, with no phone. On a machine with no adapter the test says so and passes.

use frost_core::{Value, World};
use frost_gfx::{Camera, Color, Gfx, GfxError};
use frost_render::{Control, ControlKind, ControlsLook, Renderer, Shown};

/// The picture as an RGB PPM file in the test's scratch folder, for a person to look at.
fn keep(name: &str, (width, height): (u32, u32), rgba: &[u8]) -> std::path::PathBuf {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let mut bytes = format!("P6\n{width} {height}\n255\n").into_bytes();
    bytes.extend(rgba.as_chunks::<4>().0.iter().flat_map(|pixel| [pixel[0], pixel[1], pixel[2]]));
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn a_stick_and_a_button_are_drawn_round_inside_the_safe_area_and_not_over_a_shown_panel() {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED a_stick_and_a_button_are_drawn_round_inside_the_safe_area: {error}");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    let mut world = World::new();
    let mut renderer = Renderer::new(&mut world).unwrap();
    let camera = Camera { left: 0.0, right: 320.0, bottom: 0.0, top: 180.0 };
    let clear = [0x15, 0x17, 0x1c];
    // A phone on its side in points: 874 by 402, an island's 62 kept at each side and the
    // home bar's 20 at the bottom, at one pixel a point (as large, at 3, on an iPhone).
    let (width, height) = (874, 402);
    let safe = [62, 0, 62, 20];
    let walk = Control {
        region: [-1.0, -1.0, 1.0, 2.0],
        kind: ControlKind::Stick { from: None, way: (0.0, 0.0) },
        pressed: false,
        made: false,
    };
    let jump = Control {
        region: [0.4, -1.0, 0.6, 1.2],
        kind: ControlKind::Button("jump".into()),
        pressed: true,
        made: false,
    };
    let controls = [walk, jump];
    let shown = Shown {
        safe,
        controls: &controls,
        look: ControlsLook::default(),
        scale: 1.0,
        under: false,
        splash: None,
        running_slow: false,
        rate: None,
        #[cfg(feature = "timings")]
        timings: "",
    };
    let target = gfx.target(width, height).unwrap();
    renderer.render_shown(&world, &mut gfx, &target, Color::rgb(0x15171c), camera, shown).unwrap();
    let rgba = gfx.read(&target).unwrap();
    let kept = keep("controls.ppm", (width, height), &rgba);
    // Rows counted from the top, as the target's pixels are.
    let pixel = |x: u32, y: u32| {
        let at = ((y * width + x) * 4) as usize;
        [rgba[at], rgba[at + 1], rgba[at + 2]]
    };
    let lighter = |x: u32, y: u32| pixel(x, y).iter().zip(clear).all(|(a, b)| *a > b + 20);
    // The frame is fitted inside the safe area: 382 points high, 679 wide, in the middle.
    let frame_left = 62.0 + (750.0 - 382.0 * 16.0 / 9.0) / 2.0;
    // The stick rests in its region's lower outer corner, 12 points in from the safe
    // area: its ring 112 points across, its knob in the middle; the ring's band is drawn,
    // the space between band and knob is not, nor the corners of its square.
    let (ring_x, ring_y) = ((frame_left + 56.0) as u32, height - 20 - 12 - 56);
    assert!(lighter(ring_x, ring_y), "the knob, at {:?}: {}", pixel(ring_x, ring_y), kept.display());
    assert!(lighter(ring_x - 50, ring_y), "the ring's band: {:?}", pixel(ring_x - 50, ring_y));
    assert_eq!(pixel(ring_x - 35, ring_y), clear, "between the band and the knob");
    assert_eq!(pixel(ring_x - 50, ring_y - 50), clear, "round: the square's corner is not drawn");
    assert_eq!(pixel(30, ring_y), clear, "nothing under the island");
    // The jump button, pressed, 64 points across, in its region's lower outer corner: the
    // frame's right edge, held 12 points inside the safe area, the mirror of the stick.
    let (button_x, button_y) = ((frame_left + 679.0 - 32.0) as u32, height - 20 - 12 - 32);
    assert_eq!(button_y, ring_y + 56 - 32, "on the stick's ring's bottom line");
    assert!(lighter(button_x - 25, button_y), "the button: {:?}", pixel(button_x - 25, button_y));
    assert_eq!(pixel(button_x - 40, button_y), clear, "32 points from its middle is past its edge");
    // With a panel shown over the middle of the frame, a button there is not drawn.
    let (transform, rect, screen) = (
        world.component("Transform").unwrap(),
        world.component("Rect").unwrap(),
        world.component("Screen").unwrap(),
    );
    let node = world
        .declare(
            frost_core::Schema::new("Node")
                .field("shown", Value::Bool(true))
                .field("parent", Value::Str(String::new())),
        )
        .unwrap();
    let panel = world.spawn();
    for component in [transform, rect, screen, node] {
        world.insert(panel, component).unwrap();
    }
    for (component, field, value) in
        [(transform, "x", 160.0), (transform, "y", 90.0), (rect, "w", 120.0), (rect, "h", 80.0)]
    {
        world.set(panel, component, field, Value::F32(value)).unwrap();
    }
    world.set(panel, rect, "color", Value::I32(0x10131c)).unwrap();
    let middle = [Control {
        region: [-0.1, -0.1, 0.2, 0.2],
        kind: ControlKind::Button("go".into()),
        pressed: false,
        made: false,
    }];
    let shown = Shown {
        safe,
        controls: &middle,
        look: ControlsLook::default(),
        scale: 1.0,
        under: false,
        splash: None,
        running_slow: false,
        rate: None,
        #[cfg(feature = "timings")]
        timings: "",
    };
    renderer.render_shown(&world, &mut gfx, &target, Color::rgb(0x15171c), camera, shown).unwrap();
    let over = gfx.read(&target).unwrap();
    let at = ((height / 2 * width + width / 2) * 4) as usize;
    assert_eq!(&over[at..at + 3], &[0x10, 0x13, 0x1c], "the panel, with no button over it");
    println!("the controls' picture: {}", kept.display());
}
