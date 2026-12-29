use super::afar::{ALONG, LAYERS};
use super::*;
use frost_core::{Place, Space, Value, World};
use frost_gfx::View3;

/// A world with a flat ground 128 metres a side, and a renderer of a scatter that grows a
/// blade of three corners on it, `density` a hundred square metres out to `far` metres.
fn grown(density: f32, far: [f32; 2], budget: f32) -> (World, crate::Renderer) {
    let mut world = World::new();
    let transform = world.declare(Space::Three.transform()).unwrap();
    let mut r = crate::Renderer::in_space(&mut world, false, Space::Three).unwrap();
    let scatter = r.solid.as_ref().unwrap().scatter;
    let thing = world.spawn();
    world.insert(thing, transform).unwrap();
    world.insert(thing, scatter).unwrap();
    world.set(thing, scatter, "file", Value::Str("s".into())).unwrap();
    let ground = Ground {
        side: 129,
        size: [128.0; 2],
        heights: vec![2.0; 129 * 129],
        layers: Vec::new(),
        painted: None,
    };
    let rule = Grown {
        density,
        up: [0.0, 1.0],
        height: [-1e6, 1e6],
        layers: 0,
        least: 0.0,
        drift: 0.0,
        lot: 0,
        picture: 1,
        band: [0.0, 1.0],
        near: [0.0; 2],
        sink: 0.0,
        tilt: 0.0,
        scale: [1.0; 2],
        tall: [1.0; 2],
        turn: [0.0, std::f32::consts::TAU],
        thin: 1.0,
        blend: 0.0,
        sizes: [0.0; 2],
        rows: 0.0,
    };
    let kind = frost_assets::scatter::Kind {
        model: "blade.glb".into(),
        far,
        cast: false,
        tint: 0xffffff,
        sway: 0.0,
        material: String::new(),
        p: [0.0; 4],
        impostor: None,
        writes_depth: false,
        dropped: [0; 4],
        placed: Vec::new(),
        grown: Some(rule),
    };
    // None on its western half, all on its eastern.
    let picture = frost_assets::scatter::grown::Picture { size: [4, 2], samples: [0, 0, 255, 255].repeat(2) };
    let cover = Cover { ground: "g".into(), budget, pictures: vec![picture] };
    r.set_scatter(
        "s",
        &frost_assets::Scatter { cell: 16.0, kinds: vec![kind], cover },
        Some(("g".into(), Arc::new(ground))),
    );
    let blade = MeshData {
        positions: vec![[-0.1, 0.0, 0.0], [0.1, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: vec![[0.0, 1.0, 0.0]; 3],
        indices: vec![0, 1, 2],
        ..MeshData::default()
    };
    r.set_model("blade.glb", vec![(blade, crate::Look::default())]);
    r.grow_cover().unwrap();
    (world, r)
}

/// The draws of a frame seen from `eye`, looking to -z, each with its number.
fn drawn(world: &World, r: &crate::Renderer, eye: [f32; 3]) -> Vec<(MeshDraw, u32)> {
    let at = Place { at: eye.map(f64::from), ..Place::ORIGIN };
    let lens = frost_core::Mat4::lens(60.0, 16.0 / 9.0, 0.1, 0.0);
    let view = View3 { clip: frost_core::Mat4::seen(&at, lens).0, eye, ..View3::default() };
    let solid = r.solid.as_ref().unwrap();
    let (mut draws, mut numbers) = (Vec::new(), Vec::new());
    let names: Vec<&str> = r.meshes.iter().map(|(name, _)| name.as_str()).collect();
    cover_draws(
        &world.eyes(frost_core::PlayerId(0)),
        (solid.scatter, &solid.strewn, &mut solid.growing.borrow_mut()),
        &|name| names.iter().position(|known| *known == name).map(|at| (at as u32, 1)),
        &|_| Some(Place::ORIGIN),
        (&view, 0.0, &[], ([0.25, 0.08], 0.1), crate::meshes::Materials::default()),
        (&mut draws, &mut numbers, &mut Default::default()),
        0,
    );
    draws.into_iter().map(|(_, _, draw)| draw).zip(numbers).collect()
}

/// Each patch is a draw of its own number, in the picture, where the picture of the density
/// lets any stand; a far one is a mesh of fewer copies; and what lies on its page is the
/// ground's there.
#[test]
fn a_patch_is_drawn_where_its_kind_stands_and_far_ones_by_fewer_copies() {
    let (world, r) = grown(400.0, [20.0, 40.0], 1e6);
    let draws = drawn(&world, &r, [0.0, 4.0, 0.0]);
    let growing = r.solid.as_ref().unwrap().growing.borrow();
    let mut numbers: Vec<u32> = draws.iter().map(|(_, number)| *number).collect();
    numbers.sort_unstable();
    numbers.dedup();
    assert_eq!(numbers.len(), draws.len());
    assert!(draws.len() > 8, "{}", draws.len());
    let copies = |draw: &MeshDraw| r.meshes[draw.mesh as usize].1[0].0.positions.len() / 3;
    let mut far_least = [usize::MAX, 0];
    for (draw, _) in &draws {
        assert_eq!(draw.skin, GROWN);
        let [x, y, z, reach] = growing.ball(draw);
        // The picture's middle samples are 21 metres off the middle: none stands west of that.
        assert!(x + reach > -22.0 && z - reach < 0.0, "a patch at {x}, {z}");
        assert!((y - 2.0).abs() < 1e-4);
        if x.hypot(z) > 36.0 {
            far_least[0] = far_least[0].min(copies(draw));
        }
        far_least[1] = far_least[1].max(copies(draw));
        let base = draw.uv[0] as usize;
        assert_eq!(growing.texels[base + 1][0], 2.0, "the ground's height at its first sample");
    }
    assert!(far_least[0] * 2 <= far_least[1], "{far_least:?}");
}

/// The device keeps the rows it was sent when a game is loaded again, by a renderer of its own, or
/// its scatter is made anew: no row of the new has a stamp of the old, so each is sent.
#[test]
fn what_grows_anew_is_all_sent_again() {
    let stamps = |world: &World, r: &crate::Renderer, x: f32| {
        assert!(!drawn(world, r, [x, 4.0, 0.0]).is_empty());
        r.solid.as_ref().unwrap().growing.borrow().stamps.clone()
    };
    let (world, mut r) = grown(400.0, [20.0, 40.0], 1e6);
    let first = stamps(&world, &r, 0.0);
    r.grow_anew();
    r.grow_cover().unwrap();
    let anew = stamps(&world, &r, 30.0);
    let (world, again) = grown(400.0, [20.0, 40.0], 1e6);
    let again = stamps(&world, &again, 30.0);
    let written = |stamps: &[u32]| stamps.iter().filter(|stamp| **stamp > 1).count();
    assert!(written(&first) > 1 && written(&anew) > 1);
    for (old, new) in [(&first, &anew), (&anew, &again)] {
        assert!(old.iter().zip(new).all(|(old, new)| old != new || *new == 1), "{old:?} {new:?}");
    }
}

/// A walk finds each page it draws from there: worked out a few a frame ahead of it, never
/// all at once when it arrives, and the pages behind it are used again.
#[test]
fn a_walk_never_waits_for_a_page() {
    let (world, r) = grown(400.0, [20.0, 30.0], 1e6);
    let (mut had, mut most) = (std::collections::HashSet::new(), 0_usize);
    for step in 0..900 {
        // Twelve metres a second, sixty frames of them.
        let eye = [20.0, 4.0, 60.0 - step as f32 * 0.2];
        drawn(&world, &r, eye);
        let growing = r.solid.as_ref().unwrap().growing.borrow();
        let now: std::collections::HashSet<Which> = growing.by.keys().copied().collect();
        // The first works out all it stands in at once.
        most = most.max(if step == 0 { 0 } else { now.difference(&had).count() });
        had = now;
    }
    assert!((1..=AHEAD).contains(&most), "{most} pages in one frame");
}

/// Past its budget a scatter keeps as large a part of every kind as it has triangles for.
#[test]
fn a_budget_thins_what_grows() {
    let kept = |budget: f32| {
        let (_, r) = grown(400.0, [20.0, 40.0], budget);
        let growing = r.solid.as_ref().unwrap().growing.borrow();
        growing.fields[0].crops[0].kept
    };
    // Four a square metre within forty metres.
    let whole = 4.0 * std::f32::consts::PI * 1600.0;
    assert_eq!(kept(whole * 1.1), 1.0);
    assert!((kept(whole / 4.0) - 0.25).abs() < 0.01);
}

/// The colour and the share of the ground an eye far off sees `metres` east of its middle.
fn afar_at(field: &Field, metres: f32) -> [u8; 4] {
    let picture = field.afar();
    let across = ((metres / 128.0 + 0.5) * picture.width as f32) as usize;
    let at = (picture.height / 2 * picture.width) as usize + across;
    picture.rgba.as_chunks::<4>().0[at]
}

/// Past where the cover is grown its ground is of its colour, where and as thick as it stands.
#[test]
fn a_ground_shows_far_off_what_is_grown_on_it() {
    let seen = |density: f32, far: [f32; 2], change: &dyn Fn(&mut Kind)| {
        let (_, mut r) = grown(density, far, 1e6);
        let solid = r.solid.as_mut().unwrap();
        change(&mut solid.strewn[0].1.kinds[0]);
        solid.growing.get_mut().stale = true;
        r.grow_cover().unwrap();
        let growing = r.solid.as_mut().unwrap().growing.get_mut();
        let field = growing.fields.remove(0);
        (field.reach(), [-50.0, 50.0].map(|metres| afar_at(&field, metres)))
    };
    let red = |kind: &mut Kind| kind.tint = frost_gfx::Color::rgb(0xff0000);
    let (reach, [west, east]) = seen(400.0, [20.0, 40.0], &red);
    assert_eq!(reach, [20.0, 40.0]);
    // Its picture of the density has none in the west; what is there is no other colour.
    assert_eq!((west[3], west[..3].to_vec()), (0, vec![255, 0, 0]));
    // Four blades of a tenth of a square metre a metre, half of each seen, along the ground.
    let hides = 1.0 - (-ALONG * 4.0 * 0.1 * 0.5f32).exp();
    assert_eq!(east[..3], [255, 0, 0]);
    assert!((f32::from(east[3]) / 255.0 - hides).abs() < 0.02, "{} for {hides}", east[3]);
    assert!(seen(800.0, [20.0, 40.0], &red).1[1][3] > east[3], "thicker hides more");
    // One that takes over far off stands for the others and is no more of them.
    let (reach, [_, east]) = seen(400.0, [20.0, 40.0], &|kind| {
        kind.grown.as_mut().unwrap().near = [10.0, 20.0];
    });
    assert_eq!((reach[1], east[3]), (0.0, 0));
    // One all of the ground's own colour changes nothing of it.
    let (_, [_, east]) = seen(400.0, [20.0, 40.0], &|kind| kind.grown.as_mut().unwrap().blend = 1.0);
    assert_eq!(east[3], 0);
}

/// The picture lies where a painted ground's last four layers' weights would; one with more
/// layers keeps them.
#[test]
fn a_ground_of_more_than_twelve_layers_shows_its_layers_alone() {
    let shown = |layers: usize| {
        let (_, mut r) = grown(400.0, [20.0, 40.0], 1e6);
        let picture = || frost_assets::Texture::made(4, 4, vec![128; 64], false, 0);
        let layer = frost_assets::ground::painted::PaintedLayer {
            tile: 4.0,
            triplanar: false,
            colour: picture(),
            surface: picture(),
        };
        let painted = frost_assets::ground::painted::Painted {
            layers: vec![layer; layers],
            blend: 0.0,
            variation: 0.0,
            wide: 0,
            tints: frost_assets::ground::painted::NO_TINTS,
            weights: vec![255; 129 * 129 * layers],
        };
        let ground = Ground {
            side: 129,
            size: [128.0; 2],
            heights: vec![2.0; 129 * 129],
            layers: Vec::new(),
            painted: Some(painted),
        };
        r.set_painted_ground("g", &ground).unwrap();
        r.solid.as_mut().unwrap().strewn[0].1.cover.as_mut().unwrap().0 = ("g".into(), Arc::new(ground));
        assert!(r.grow_cover().unwrap() == (layers <= LAYERS));
        let glow = r.meshes.iter().find(|(name, _)| name == "g").unwrap().1[0].1.glow.clone();
        (r.grounds[0].1.tints[3], glow)
    };
    assert_eq!(shown(2), (20.0 + 4096.0 * 40.0, Some("g#cover".into())));
    let (reach, glow) = shown(13);
    assert_eq!(reach, 0.0);
    assert_ne!(glow, Some("g#cover".into()));
}

/// A kind's own sizes stand in for the game's, and one in rows is culled by a ball that holds
/// a copy put over to its line.
#[test]
fn a_kind_s_own_sizes_and_rows_are_kept() {
    let (_, r) = grown(400.0, [20.0, 40.0], 1e6);
    let mut growing = r.solid.as_ref().unwrap().growing.borrow_mut();
    let field = &mut growing.fields[0];
    assert_eq!(field.crops[0].sizes([0.25, 0.08]), [0.25, 0.08]);
    let (body, plain) = (&r.meshes[0].1, field.crops[0].patches.reach);
    let rule = Grown { sizes: [0.06, 0.02], rows: 0.5, ..field.crops[0].rule };
    let strewn = &r.solid.as_ref().unwrap().strewn[0].1;
    let crop = Crop::of((0, &strewn.kinds[0], rule), field, (body, body), false).unwrap();
    assert_eq!(crop.sizes([0.25, 0.08]), [0.06, 0.02]);
    assert!((crop.patches.reach - plain - 0.25).abs() < 1e-6);
    assert_eq!(crop.growth(&strewn.kinds[0], &body[0], (0, 0), [64.0; 2]).rows, 0.5);
}
