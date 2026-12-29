//! `Renderer::hairs` says without a graphics device where `fur.wgsl` puts each hair: a thin
//! coat is drawn, and what it changes of the picture lies where the hairs are said to be, and
//! nowhere is one said to be that is not there. On a machine with no adapter the test says so
//! and passes without drawing.
#![cfg(feature = "fur")]

use frost_core::{Value, World};
use frost_gfx::graph::Graph;
use frost_gfx::{Camera, Color, Gfx, GfxError, MeshData};
use frost_render::{Look, Renderer};

const SIDE: u32 = 640;

/// A ball of radius 0.5: a body a coat grows on.
fn ball() -> MeshData {
    let (rows, columns) = (16u32, 24u32);
    let mut mesh = MeshData::default();
    for (row, column) in (0..=rows).flat_map(|row| (0..=columns).map(move |column| (row, column))) {
        let (a, b) = (row as f32 / rows as f32, column as f32 / columns as f32);
        let (up, round) = (a * std::f32::consts::PI, b * std::f32::consts::TAU);
        let n = [up.sin() * round.sin(), up.cos(), up.sin() * round.cos()];
        mesh.positions.push(n.map(|n| n * 0.5));
        mesh.normals.push(n);
        mesh.colors.push([200, 190, 180, 255]);
        mesh.uvs.push([b, a]);
    }
    for (row, column) in (0..rows).flat_map(|row| (0..columns).map(move |column| (row, column))) {
        let at = row * (columns + 1) + column;
        let below = at + columns + 1;
        mesh.indices.extend([at, below, at + 1, at + 1, below, below + 1]);
    }
    mesh
}

/// The ball four units ahead with the parts `of` set, and what it is drawn by.
fn scene(of: &[(&str, &str, Value)], furred: bool) -> (World, Renderer) {
    let mut world = World::new();
    world.declare(frost_core::Space::Three.transform()).unwrap();
    let mut renderer = Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
    world.declare(frost_core::fur_schema()).unwrap();
    renderer.set_model("ball", vec![(ball(), Look::default())]);
    let mut put = |parts: &[(&str, &str, Value)]| {
        let thing = world.spawn();
        for (part, field, value) in parts {
            let part = world.component(part).unwrap();
            if world.row(thing, part).is_none() {
                world.insert(thing, part).unwrap();
            }
            world.set(thing, part, field, value.clone()).unwrap();
        }
    };
    let number = Value::F32;
    let word = |word: &str| Value::Str(word.to_owned());
    put(&[("Transform", "x", number(0.0)), ("Camera", "fov", number(30.0))]);
    put(&[("Light", "kind", word("ambient"))]);
    let mut body = vec![("Transform", "z", number(-4.0)), ("Mesh", "file", word("ball"))];
    if furred {
        body.extend([("Fur", "length", number(0.35)), ("Fur", "density", number(0.02))]);
    }
    body.extend(of.iter().filter(|(part, ..)| furred || *part != "Fur").cloned());
    put(&body);
    renderer.set_clock(0.7);
    (world, renderer)
}

fn picture(gfx: &mut Gfx, (world, renderer): &mut (World, Renderer)) -> Vec<[u8; 4]> {
    let target = gfx.target(SIDE, SIDE).unwrap();
    renderer.render(world, gfx, &target, Color::rgb(0x2a4050), frame()).unwrap();
    gfx.read(&target).unwrap().as_chunks::<4>().0.to_vec()
}

fn frame() -> Camera {
    Camera { left: 0.0, right: SIDE as f32, bottom: 0.0, top: SIDE as f32 }
}

/// How far `p` is from the line from `a` to `b`.
fn beside(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (along, to) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
    let long = (along[0] * along[0] + along[1] * along[1]).max(1e-9);
    let t = ((along[0] * to[0] + along[1] * to[1]) / long).clamp(0.0, 1.0);
    (to[0] - t * along[0]).hypot(to[1] - t * along[1])
}

#[test]
fn hairs_are_said_to_be_where_they_are_drawn() {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED hairs_are_said_to_be_where_they_are_drawn: {error}");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    gfx.use_graph(&Graph::implicit_3d()).unwrap();
    let number = Value::F32;
    let turned = [("Transform", "qy", number(0.6)), ("Transform", "qw", number(0.8))];
    let cases = [
        ("as it stands", vec![]),
        ("in the wind", vec![("Wind", "strength", number(9.0)), ("Wind", "turn", number(60.0))]),
        ("wet and curled", vec![("Fur", "wet", number(0.5)), ("Fur", "curl", number(0.8))]),
        ("mirrored", [&turned[..], &[("Transform", "sx", number(-1.0))]].concat()),
    ];
    for (name, of) in cases {
        let bare = picture(&mut gfx, &mut scene(&of, false));
        let mut coat = scene(&of, true);
        // Asked first: of a coat no frame was drawn of yet.
        let hairs = coat.1.hairs(&coat.0, frame(), [0.0, 0.0, 1.0, 1.0], None);
        let furred = picture(&mut gfx, &mut coat);
        assert!(hairs.len() > 100, "{name}: {} hairs", hairs.len());
        // The eye stands at the middle and looks along -z.
        let one = SIDE as f32 / 2.0 / 15.0f32.to_radians().tan();
        let half = SIDE as f32 / 2.0;
        let on = |p: [f32; 3]| [half + p[0] / -p[2] * one, half - p[1] / -p[2] * one];
        let clear = |x: f32, y: f32| (x - half).hypot(y - half) > 0.5 / 4.0 * one * 1.05;
        let changed = |x: usize, y: usize| {
            let at = y * SIDE as usize + x;
            (0..3).any(|k| bare[at][k].abs_diff(furred[at][k]) > 2)
        };
        // Each pixel the coat changed lies in a hair, a pixel more or less.
        let mut near = vec![false; (SIDE * SIDE) as usize];
        let (mut shown, mut looked) = (0, 0);
        for hair in &hairs {
            for (at, ends) in hair.line.windows(2).enumerate() {
                let [a, b] = [on(ends[0]), on(ends[1])];
                let wide = hair.wide[at].max(hair.wide[at + 1]) / 2.0 / -ends[0][2] * one + 1.5;
                let [left, top] = [0, 1].map(|k| (a[k].min(b[k]) - wide).max(0.0) as usize);
                let [right, bottom] =
                    [0, 1].map(|k| ((a[k].max(b[k]) + wide) as usize).min(SIDE as usize - 1));
                for (x, y) in (top..=bottom).flat_map(|y| (left..=right).map(move |x| (x, y))) {
                    let within = beside([x as f32 + 0.5, y as f32 + 0.5], a, b) <= wide;
                    near[y * SIDE as usize + x] |= within;
                }
            }
            // The half of a hair that covers well is seen where nothing is before it: beside
            // the ball, over the clear colour.
            let middle = hair.line.len() / 2;
            let [x, y] = on(hair.line[middle]);
            if hair.covers > 0.6 && clear(x, y) {
                looked += 1;
                // Its ribbon has gaps between its few hairs.
                let wide = (hair.wide[middle] / 2.0 / -hair.line[middle][2] * one) as usize + 1;
                let (x, y) = (x as usize, y as usize);
                let there = |x| (y - wide..=y + wide).any(|y| changed(x, y));
                shown += usize::from((x - wide..=x + wide).any(there));
            }
        }
        let pixels = (0..SIDE as usize).flat_map(|y| (0..SIDE as usize).map(move |x| (x, y)));
        let drawn: Vec<_> = pixels.filter(|(x, y)| changed(*x, *y)).collect();
        // The skin under wet hair is darker everywhere.
        let wet = of.iter().any(|(_, field, _)| *field == "wet");
        let stray = drawn.iter().filter(|(x, y)| !near[y * SIDE as usize + x]);
        let stray = stray.filter(|(x, y)| !wet || clear(*x as f32, *y as f32)).count();
        let share = near.iter().filter(|near| **near).count() as f32 / near.len() as f32;
        println!(
            "{name}: {} hairs; {} pixels changed, {stray} outside them; {shown} of {looked} seen; {share:.2} of the frame is near one",
            hairs.len(),
            drawn.len()
        );
        // A curled ribbon's edge stands out a little where two of its pieces meet.
        assert!(
            drawn.len() > 1000 && stray * 10_000 <= drawn.len(),
            "{name}: {stray} of {} pixels in no hair",
            drawn.len()
        );
        assert!(looked > 10 && shown * 10 >= looked * 9, "{name}: {shown} of {looked} hairs are there");
    }
}

/// Hair made thinner (`Fur.thick` under 1) is less hair and still hair: one finer than a pixel
/// used to cover too little of one to be drawn, so a coat asked a little thinner was bald.
#[test]
fn hair_made_thinner_covers_as_much_less_and_never_nothing() {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED hair_made_thinner_covers_as_much_less_and_never_nothing: {error}");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    gfx.use_graph(&Graph::implicit_3d()).unwrap();
    // Near and from farther off, where a hair is finer than a pixel.
    for away in [-4.0, -8.0] {
        let place = ("Transform", "z", Value::F32(away));
        let bare = picture(&mut gfx, &mut scene(std::slice::from_ref(&place), false));
        let mut hair = |thick: f32| {
            let of = [place.clone(), ("Fur", "thick", Value::F32(thick))];
            let coat = picture(&mut gfx, &mut scene(&of, true));
            let apart =
                |(a, b): (&[u8; 4], &[u8; 4])| (0..3).map(|k| f32::from(a[k].abs_diff(b[k]))).sum::<f32>();
            coat.iter().zip(&bare).map(apart).sum::<f32>()
        };
        let [whole, half, quarter] = [1.0, 0.5, 0.25].map(&mut hair);
        let [half, quarter] = [half / whole, quarter / whole];
        println!("{away}: {whole} of hair; at 0.5 {half:.2} of it, at 0.25 {quarter:.2}");
        assert!((0.35..0.8).contains(&half), "{away}: half as thick is {half:.2} as much hair");
        assert!((0.15..0.5).contains(&quarter), "{away}: a quarter as thick is {quarter:.2} as much hair");
    }
}
