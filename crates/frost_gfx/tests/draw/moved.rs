//! What `taa` makes of things that move by themselves: one a script carries, one it turns,
//! one bent by its joints, a row of whiskers, and a block that comes and is taken away, before
//! a wall of squares. Each frame is held to the same frame
//! drawn at sixteen places of each pixel and averaged: what every pixel should show.
use super::*;
use frost_gfx::Warm;

const SIDE: usize = 160;

/// A lens of 90 degrees looking down -z from `eye` along x, depth reversed, `aside` in clip
/// space.
fn lens(aside: [f32; 2], eye: f32) -> View3 {
    let mut clip = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0];
    clip[12] = -eye;
    frost_gfx::steady::moved(&mut clip, aside);
    View3 { clip, ambient: [1.0; 3], ..View3::default() }
}

/// A plank of `cells` cells along x, a metre each way, light and dark in turn; the corners at
/// its right end follow the second joint and those at its left the first.
fn plank(cells: usize, colors: [[u8; 4]; 2]) -> MeshData {
    let mut out = MeshData::default();
    for cell in 0..cells {
        let mut piece = cube(colors[cell % 2]);
        let first = out.positions.len() as u32;
        for p in &mut piece.positions {
            p[0] = (p[0] + 0.5 + cell as f32) / cells as f32 - 0.5;
            out.joints.push([0, 1, 0, 0]);
            out.weights.push([0.5 - p[0], 0.5 + p[0], 0.0, 0.0]);
        }
        out.positions.extend(&piece.positions);
        out.normals.extend(&piece.normals);
        out.colors.extend(&piece.colors);
        out.indices.extend(piece.indices.iter().map(|at| at + first));
    }
    out
}

/// What moves in a scene: its draws, each with who it is, and their joints; and how far aside
/// the eye is.
#[derive(Default)]
struct Moving {
    draws: Vec<(u32, MeshDraw)>,
    joints: Vec<[f32; 4]>,
    eye: f32,
}

/// A scene, by its frame.
type Scene = fn(f32) -> Moving;

fn one(draw: MeshDraw) -> Moving {
    Moving { draws: vec![(1, draw)], ..Moving::default() }
}

/// A pixel, five metres ahead: 10 / 160 metres.
const PIXEL: f32 = 10.0 / SIDE as f32;

fn sized(mut draw: MeshDraw, size: [f32; 3]) -> MeshDraw {
    for (row, size) in draw.rows.iter_mut().zip(size) {
        row[..3].iter_mut().for_each(|v| *v *= size);
    }
    draw
}

fn turned(mut draw: MeshDraw, by: f32) -> MeshDraw {
    let (s, c) = by.sin_cos();
    (draw.rows[0][0], draw.rows[0][1]) = (c, -s);
    (draw.rows[1][0], draw.rows[1][1]) = (s, c);
    draw
}

/// Carried 2.3 pixels a frame.
fn carried(frame: f32) -> Moving {
    one(sized(placed(1, -3.0 + frame * 2.3 * PIXEL, 0.3, -5.0), [2.0, 1.5, 0.2]))
}

/// Turned four degrees a frame where it stands.
fn turning(frame: f32) -> Moving {
    let mut draw = turned(placed(1, 0.0, 0.0, -5.0), frame * 0.07);
    draw.rows[0][1] *= 0.3;
    draw.rows[1][1] *= 0.3;
    draw.rows[0][0] *= 3.0;
    draw.rows[1][0] *= 3.0;
    one(draw)
}

/// A plank that stands, its right end swung up and down by its second joint.
fn posed(frame: f32) -> Moving {
    let mut draw = sized(placed(1, 0.0, 0.0, -5.0), [4.0, 0.4, 0.2]);
    draw.skin = 1;
    // The rows of a joint `up` metres up.
    let joint = |up: f32| [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, up], [0.0, 0.0, 1.0, 0.0]];
    let up = (frame * 0.35).sin() * 3.0;
    Moving { joints: [joint(0.0), joint(up)].concat(), ..one(draw) }
}

/// What a view model's parts are told apart by among a scene's draws.
const IN_HAND: u32 = 1000;

/// The same block carried in the hand: a view model's one part.
fn in_hand(frame: f32) -> Moving {
    let mut shown = carried(frame);
    shown.draws[0].0 = IN_HAND;
    shown
}

/// Whiskers: six lines half a pixel wide, slanted, swung together to and fro.
fn whiskers(frame: f32) -> Moving {
    let line = |i: u32| {
        let mut draw = turned(placed(2, 0.0, 0.0, 0.0), i as f32 * 0.25 - 0.6 + (frame * 0.3).sin() * 0.4);
        for row in &mut draw.rows {
            (row[0], row[1]) = (row[0] * 6.0, row[1] * 0.5 * PIXEL);
            row[2] *= 0.01;
        }
        draw.rows[2][3] = -5.0;
        (1 + i, draw)
    };
    Moving { draws: (0..6).map(line).collect(), ..Moving::default() }
}

/// A block that stands from frame 18 to frame 21, comes and is taken away at once.
fn sudden(frame: f32) -> Moving {
    let block = one(sized(placed(1, 0.0, 0.0, -5.0), [3.0, 3.0, 0.2]));
    if (18.0..22.0).contains(&frame) {
        block
    } else {
        Moving::default()
    }
}

/// Hairs that stand before a plain wall, a pixel wide and slanted, passed by an eye that goes a pixel of them a frame,
/// and an eighth of one of the wall.
fn passed(frame: f32) -> Moving {
    let mut shown = behind(frame);
    shown.draws.extend((0..24).map(|i| {
        let mut hair = turned(placed(2, i as f32 * 0.03 - 0.4, 0.0, -1.0), 0.1 * (i % 5) as f32);
        for row in &mut hair.rows {
            (row[0], row[1], row[2]) = (row[0] * 0.2 * PIXEL, row[1], row[2] * 0.01);
        }
        (3 + i, hair)
    }));
    shown
}

/// That without the hairs.
fn behind(frame: f32) -> Moving {
    let wall = sized(placed(3, 0.0, 0.0, -7.8), [20.0, 20.0, 0.1]);
    Moving { draws: vec![(2, wall)], eye: (frame - 14.0) * 0.2 * PIXEL, ..Moving::default() }
}

/// The scene's `frames` through `graph`: each one's grey levels.
fn drawn(
    gfx: &mut Gfx,
    graph: &Graph,
    scene: Scene,
    frames: std::ops::RangeInclusive<usize>,
    aside: [f32; 2],
) -> Vec<Vec<u8>> {
    gfx.use_graph(graph).unwrap();
    gfx.warm(Warm { posed: true, ..Warm::default() });
    let ends = [[230, 230, 230, 255], [60, 60, 60, 255]];
    let wall = [[150, 150, 150, 255], [100, 100, 100, 255]];
    let meshes = [
        gfx.mesh(&plank(40, wall), &Paint::default()).unwrap(),
        gfx.mesh(&plank(8, ends), &Paint::default()).unwrap(),
        gfx.mesh(&cube([240, 240, 240, 255]), &Paint::default()).unwrap(),
        gfx.mesh(&cube([90, 90, 90, 255]), &Paint::default()).unwrap(),
    ];
    let target = gfx.target(SIDE as u32, SIDE as u32).unwrap();
    let mut out = Vec::new();
    for frame in frames {
        let Moving { draws: moved, joints, eye } = scene(frame as f32);
        let (held, moved): (Vec<_>, Vec<_>) = moved.into_iter().partition(|(id, _)| *id == IN_HAND);
        let held: Vec<MeshDraw> = held.into_iter().map(|(_, draw)| draw).collect();
        let mut all: Vec<(u32, MeshDraw)> = (0..8)
            .map(|row| {
                (
                    100 + row,
                    sized(placed(0, (row % 2) as f32 * 0.4, row as f32 * 2.0 - 7.0, -8.0), [16.0, 2.0, 0.1]),
                )
            })
            .collect();
        all.extend(moved);
        all.sort_by_key(|(_, draw)| draw.mesh);
        let ids: Vec<(u32, u32)> = all.iter().map(|(id, _)| (*id, 0)).collect();
        let draws: Vec<MeshDraw> = all.into_iter().map(|(_, draw)| draw).collect();
        let batch = Batch {
            meshes: &draws,
            instance_ids: &ids,
            joints: &joints,
            held: &held,
            view: View3 { held: (!held.is_empty()).then(|| lens(aside, eye).clip), ..lens(aside, eye) },
            ..Batch::new(Color::rgb(0x000000), Camera::pixels(SIDE as f32, SIDE as f32), &[])
        };
        gfx.render(&target, &batch, &[], &meshes);
        out.push(pixels(&gfx.read(&target).unwrap()).iter().map(|p| p[0]).collect());
    }
    out
}

/// The `frames` of `scene` as every pixel should show them: sixteen places of each, averaged.
fn whole(gfx: &mut Gfx, scene: Scene, frames: std::ops::RangeInclusive<usize>) -> Vec<Vec<u8>> {
    let mut sum = vec![vec![0u32; SIDE * SIDE]; frames.clone().count()];
    for at in 0..16 {
        let place = [at % 4, at / 4].map(|k| ((k as f32 + 0.5) / 4.0 - 0.5) * 2.0 / SIDE as f32);
        for (sum, one) in sum.iter_mut().zip(drawn(gfx, &Graph::implicit_3d(), scene, frames.clone(), place))
        {
            sum.iter_mut().zip(one).for_each(|(sum, level)| *sum += u32::from(level));
        }
    }
    sum.into_iter().map(|sum| sum.into_iter().map(|sum| ((sum + 8) / 16) as u8).collect()).collect()
}

/// How far `shown` is from `truth`: levels a pixel; pixels a frame more than 32 levels off; and
/// how much what is off changes from one frame to the next, which the eye sees crawl.
fn off(shown: &[Vec<u8>], truth: &[Vec<u8>]) -> [f64; 3] {
    let by = |a: &[u8], b: &[u8]| -> Vec<i32> {
        a.iter().zip(b).map(|(a, b)| i32::from(*a) - i32::from(*b)).collect()
    };
    let by: Vec<Vec<i32>> = shown.iter().zip(truth).map(|(a, b)| by(a, b)).collect();
    let all = (by.len() * SIDE * SIDE) as f64;
    let each = || by.iter().flatten();
    let crawl = by.windows(2).flat_map(|two| two[0].iter().zip(&two[1])).map(|(a, b)| (a - b).abs() as f64);
    [
        each().map(|by| by.abs() as f64).sum::<f64>() / all,
        each().filter(|by| by.abs() > 32).count() as f64 / by.len() as f64,
        crawl.sum::<f64>() / all,
    ]
}

/// How many pixels a frame the hairs of [`passed`] leave on the wall behind it: those the
/// wall alone should show, more than 8 levels off the wall drawn alone the same way.
fn left_behind(gfx: &mut Gfx, graph: &Graph) -> f64 {
    let frames = 0..=27;
    let whole = [whole(gfx, passed, 16..=27), whole(gfx, behind, 16..=27)];
    let shown =
        [drawn(gfx, graph, passed, frames.clone(), [0.0; 2]), drawn(gfx, graph, behind, frames, [0.0; 2])];
    let mut left = 0;
    for at in 0..12 {
        let is = |frames: &[Vec<Vec<u8>>; 2], from: usize, by: u8| -> Vec<bool> {
            frames[0][at + from].iter().zip(&frames[1][at + from]).map(|(a, b)| a.abs_diff(*b) > by).collect()
        };
        let (hairs, off) = (is(&whole, 0, 0), is(&shown, 16, 8));
        left += hairs.iter().zip(off).filter(|(hair, off)| !**hair && *off).count();
    }
    left as f64 / 12.0
}

#[test]
fn what_the_camera_passes_leaves_no_trail_on_what_is_behind_it() {
    let Some(mut gfx) = gfx("what_the_camera_passes_leaves_no_trail_on_what_is_behind_it") else { return };
    let left = left_behind(&mut gfx, &Graph::implicit_3d().steadied(1.0));
    println!("shown left behind: {left:.1}");
    // The fringe of the hairs themselves, a pixel wide; 2,338 with the trail they left while
    // what they covered was held as a line of the wall's own.
    assert!(left < 800.0, "{left} pixels a frame");
}

#[test]
fn a_thing_that_moves_by_itself_is_followed() {
    let Some(mut gfx) = gfx("a_thing_that_moves_by_itself_is_followed") else { return };
    // How many pixels a frame may be more than 32 levels off, and in brackets how many were
    // when only the cameras were followed: each ghost of what moved.
    let scenes = [
        ("carried", carried as Scene, 160.0), // (642)
        ("in hand", in_hand, 160.0),          // (642)
        ("turning", turning, 60.0),           // (260)
        ("posed", posed, 60.0),               // (314)
        ("sudden", sudden, 100.0),            // (229)
        ("whiskers", whiskers, 365.0),        // (387)
    ];
    for (name, scene, most) in scenes {
        let truth = whole(&mut gfx, scene, 16..=27);
        let plain = drawn(&mut gfx, &Graph::implicit_3d(), scene, 16..=27, [0.0; 2]);
        let taa = drawn(&mut gfx, &Graph::implicit_3d().steadied(1.0), scene, 0..=27, [0.0; 2]).split_off(16);
        let (plain, taa) = (off(&plain, &truth), off(&taa, &truth));
        println!("shown {name}: plain {plain:.2?} taa {taa:.2?}");
        assert!(taa[0] < 0.65 * plain[0], "{name}: {taa:?} with taa and {plain:?} without");
        assert!(taa[1] < most, "{name}: {} pixels a frame are ghosts, at most {most}", taa[1]);
    }
}
