//! Fur and what is seen through, drawn from the world and compared pixel by pixel: a coat
//! inside clear plastic, behind a pane and before one is the coat alone with that much of the
//! pane's colour over it and under it, never darker and never dotted. On a machine with no
//! adapter the test says so and passes without drawing.
#![cfg(feature = "fur")]

use frost_core::{Entity, Value, World};
use frost_gfx::graph::Graph;
use frost_gfx::{Camera, Color, Gfx, GfxError, MeshData};
use frost_render::{Look, Renderer};

/// Large enough that hair is drawn in the pass `ao` reads, which leaves out short hair.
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

/// Panes four units a side that face the eye, one at each distance of `at` before the model's
/// own place.
fn panes(at: &[f32]) -> MeshData {
    let mut mesh = MeshData::default();
    for z in at {
        let first = mesh.positions.len() as u32;
        for [x, y] in [[-2.0, -2.0], [2.0, -2.0], [2.0, 2.0], [-2.0, 2.0]] {
            mesh.positions.push([x, y, *z]);
            mesh.normals.push([0.0, 0.0, 1.0]);
            mesh.colors.push([220, 200, 60, 90]);
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
    }
    mesh
}

fn put(world: &mut World, name: &str, [x, y, z]: [f32; 3]) -> Entity {
    let c = |name: &str| world.component(name).unwrap();
    let (transform, mesh) = (c("Transform"), c("Mesh"));
    let thing = world.spawn();
    world.insert(thing, transform).unwrap();
    world.insert(thing, mesh).unwrap();
    for (field, value) in [("x", x), ("y", y), ("z", z)] {
        world.set(thing, transform, field, Value::F32(value)).unwrap();
    }
    world.set(thing, mesh, "file", Value::Str(name.to_owned())).unwrap();
    thing
}

/// The picture of a coat (when `furred`) four units ahead with the panes over `clear`, and
/// where the panes' thing stands.
fn picture(gfx: &mut Gfx, furred: bool, glass: Option<(MeshData, [f32; 3])>, clear: Color) -> Vec<[u8; 3]> {
    let mut world = World::new();
    world.declare(frost_core::Space::Three.transform()).unwrap();
    let mut renderer = Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
    world.declare(frost_core::fur_schema()).unwrap();
    let see_through = Look { blend: true, double_sided: true, ..Look::default() };
    renderer.set_model("ball", vec![(ball(), Look::default())]);
    let (transform, camera, light) = (
        world.component("Transform").unwrap(),
        world.component("Camera").unwrap(),
        world.component("Light").unwrap(),
    );
    let eye = world.spawn();
    world.insert(eye, transform).unwrap();
    world.insert(eye, camera).unwrap();
    world.set(eye, camera, "fov", Value::F32(30.0)).unwrap();
    // One light that is everywhere, which ambient occlusion shades.
    let lamp = world.spawn();
    world.insert(lamp, light).unwrap();
    world.set(lamp, light, "kind", Value::Str("ambient".to_owned())).unwrap();
    if furred {
        let body = put(&mut world, "ball", [0.0, 0.0, -4.0]);
        let fur = world.component(frost_core::FUR).unwrap();
        world.insert(body, fur).unwrap();
        world.set(body, fur, "length", Value::F32(0.35)).unwrap();
    }
    if let Some((mesh, at)) = glass {
        renderer.set_model("glass", vec![(mesh, see_through)]);
        put(&mut world, "glass", at);
    }
    let target = gfx.target(SIDE, SIDE).unwrap();
    let side = SIDE as f32;
    let camera = Camera { left: 0.0, right: side, bottom: 0.0, top: side };
    renderer.render(&world, gfx, &target, clear, camera).unwrap();
    gfx.read(&target).unwrap().as_chunks::<4>().0.iter().map(|p| [p[0], p[1], p[2]]).collect()
}

/// How far the picture with the panes is from the coat alone with one pane of them under it
/// where `behind` and one over it where `before`: the most levels of a channel, and how many
/// pixels are more than two off.
fn apart(gfx: &mut Gfx, glass: (MeshData, [f32; 3]), behind: bool, before: bool) -> (u8, usize) {
    let backdrop = Color::rgb(0x2a4050);
    let drawn = picture(gfx, true, Some(glass), backdrop);
    // One pane's own colour, and how much it lets through: over black, and over a grey.
    let one = |gfx: &mut Gfx, clear: u32| {
        let pane = (panes(&[0.0]), [0.0, 0.0, -4.0]);
        picture(gfx, false, Some(pane), Color::rgb(clear))[(SIDE * SIDE / 2 + SIDE / 2) as usize]
    };
    let (own, over) = (one(gfx, 0x000000), one(gfx, 0xc8c8c8));
    let laid =
        |under: f32, k: usize| f32::from(own[k]) + under * (f32::from(over[k]) - f32::from(own[k])) / 200.0;
    let [r, g, b] = [backdrop.r, backdrop.g, backdrop.b].map(f32::from);
    let under = if behind { [laid(r, 0), laid(g, 1), laid(b, 2)] } else { [r, g, b] };
    let [r, g, b] = under.map(|n| n.round() as u32);
    let coat = picture(gfx, true, None, Color::rgb(r << 16 | g << 8 | b));
    let (mut most, mut off) = (0, 0);
    for (drawn, coat) in drawn.iter().zip(&coat) {
        let far = (0..3)
            .map(|k| {
                let wanted = if before { laid(f32::from(coat[k]), k) } else { f32::from(coat[k]) };
                drawn[k].abs_diff(wanted.round() as u8)
            })
            .max()
            .unwrap_or(0);
        most = most.max(far);
        off += usize::from(far > 2);
    }
    (most, off)
}

#[test]
fn fur_seen_through_plastic_is_the_fur_with_the_plastic_s_colour_over_it() {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ GfxError::NoAdapter { .. }) => {
            eprintln!(
                "SKIPPED fur_seen_through_plastic_is_the_fur_with_the_plastic_s_colour_over_it: {error}"
            );
            return;
        }
        Err(error) => panic!("{error}"),
    };
    let mut wrong = Vec::new();
    for (occluded, graph) in [(false, Graph::implicit_3d()), (true, Graph::implicit_3d().occluded(0.8, 0.85))]
    {
        gfx.use_graph(&graph).unwrap();
        for (what, glass, behind, before) in [
            ("round it", (panes(&[-1.0, 1.0]), [0.0, 0.0, -4.0]), true, true),
            // Its own place is on the other side of the coat, which must not matter.
            ("before it", (panes(&[3.0]), [0.0, 0.0, -6.0]), false, true),
            ("behind it", (panes(&[-3.0]), [0.0, 0.0, -2.0]), true, false),
        ] {
            let (most, off) = apart(&mut gfx, glass, behind, before);
            if off > 0 {
                wrong.push(format!("{what}, occluded {occluded}: {off} pixels off, {most} levels at most"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
