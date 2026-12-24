//! Temporal anti-aliasing (`[render] taa`): rails thinner than a pixel, passed by a camera
//! moving less than a pixel a frame or carried by their material's `vertex`, flicker
//! without it and hardly with it; a still view settles; the first frame is the frame
//! drawn; and what it keeps is what `ssr` mirrors, behind a see-through thing too.
use super::*;

/// A rail `width` metres wide and as tall as the view, its middle at `x`, six metres ahead.
fn rail(x: f32, width: f32) -> MeshDraw {
    let mut draw = placed(0, x, 0.0, -6.0);
    draw.rows[0][0] = width;
    draw.rows[1][1] = 20.0;
    draw.rows[2][2] = 0.01;
    draw
}

/// A lens of 90 degrees looking down -z from `x` metres across, depth reversed.
fn from(x: f32) -> View3 {
    View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, -x, 0.0, 0.1, 0.0],
        ambient: [1.0; 3],
        ..View3::default()
    }
}

/// A material that carries what it draws across, `p[0].x` metres a second of the clock.
fn carrier() -> MaterialSpec {
    let wgsl = "fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    return world + vec3<f32>(clock() * p[0].x, 0.0, 0.0);\n}";
    MaterialSpec {
        name: "carrier".to_owned(),
        vertex: Some(Stage { file: "carrier.wgsl".to_owned(), wgsl: wgsl.to_owned() }),
        ..MaterialSpec::default()
    }
}

/// `frames` frames of 128 pixels square of thirty white rails a fifth of a pixel wide, the
/// camera moved `step` metres across each frame, or with `carried` the rails carried the
/// other way by the graph's first material ([`carrier`]) at a second a frame, each frame's
/// grey levels.
fn pass_by(gfx: &mut Gfx, graph: &Graph, frames: usize, step: f32, carried: bool) -> Vec<Vec<u8>> {
    gfx.use_graph(graph).unwrap();
    let meshes = [gfx.mesh(&cube([255, 255, 255, 255]), &Paint::default()).unwrap()];
    let target = gfx.target(128, 128).unwrap();
    // A pixel six metres ahead is 12 / 128 metres across.
    let material = u32::from(carried);
    let rails: Vec<MeshDraw> =
        (0..30).map(|i| MeshDraw { material, ..rail(-5.0 + i as f32 * 0.37, 0.02) }).collect();
    (0..frames)
        .map(|frame| {
            let mut view = if carried { from(0.0) } else { from(frame as f32 * step) };
            (view.materials[0][0], view.clock) = (-step, frame as f32);
            let batch = Batch {
                meshes: &rails,
                view,
                ..Batch::new(Color::rgb(0x000000), Camera::pixels(128.0, 128.0), &[])
            };
            gfx.render(&target, &batch, &[], &meshes);
            pixels(&gfx.read(&target).unwrap()).iter().map(|p| p[0]).collect()
        })
        .collect()
}

/// The share of pixels that blink: brighter or darker than in both the frame before and
/// the frame after by more than 20 levels (`films/shutter/measure.py`'s count).
fn blinking(frames: &[Vec<u8>]) -> f64 {
    let mut blinks = 0usize;
    for at in 1..frames.len() - 1 {
        for ((&p, &q), &r) in frames[at - 1].iter().zip(&frames[at]).zip(&frames[at + 1]) {
            let (p, q, r) = (i32::from(p), i32::from(q), i32::from(r));
            blinks += usize::from((q - p > 20 && q - r > 20) || (p - q > 20 && r - q > 20));
        }
    }
    blinks as f64 / (frames[0].len() * (frames.len() - 2)) as f64
}

#[test]
fn rails_thinner_than_a_pixel_stop_blinking_as_the_camera_passes_or_stands() {
    let Some(mut gfx) = gfx("rails_thinner_than_a_pixel_stop_blinking_as_the_camera_passes_or_stands") else {
        return;
    };
    // A third of a pixel a frame.
    let step = 12.0 / 128.0 / 3.0;
    let plain = blinking(&pass_by(&mut gfx, &Graph::implicit_3d(), 40, step, false)[8..]);
    let steadied = Graph::implicit_3d().steadied(1.0);
    let moving = blinking(&pass_by(&mut gfx, &steadied, 40, step, false)[8..]);
    assert!(plain > 0.02, "without, the rails blink: {plain}");
    assert!(moving < plain / 20.0, "with, a twentieth of that at most: {moving} against {plain}");
    // The camera cut back to where it began: nothing of the frames before is left.
    let still = pass_by(&mut gfx, &steadied, 40, 0.0, false);
    assert!(still[1][64 * 128..64 * 128 + 10].iter().all(|level| *level == 0), "left after the cut");
    // Still, drawn aside frame by frame, it settles: no pixel blinks, none moves 8 levels,
    // and a rail a fifth of a pixel wide is a faint grey line, not pixels on and off.
    assert_eq!(blinking(&still[8..]), 0.0);
    let most = still[38].iter().zip(&still[39]).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(most < 8, "a still view moves {most} levels a frame");
    let row = &still[39][64 * 128..65 * 128];
    let grey = row.iter().filter(|level| (10..128).contains(*level)).count();
    assert!(grey >= 25 && row.iter().all(|level| *level < 128), "{row:?}");
}

#[test]
fn at_strength_0_each_frame_is_the_frame_drawn_aside() {
    let Some(mut gfx) = gfx("at_strength_0_each_frame_is_the_frame_drawn_aside") else {
        return;
    };
    let none = pass_by(&mut gfx, &Graph::implicit_3d().steadied(0.0), 2, 0.0, false);
    let plain = pass_by(&mut gfx, &Graph::implicit_3d(), 1, 0.0, false);
    assert_ne!(none[0], none[1], "drawn aside, frame by frame");
    let differ = none[1].iter().zip(&plain[0]).filter(|(a, b)| a != b).count();
    assert!(differ > 0 && differ < plain[0].len() / 8, "the same picture a part of a pixel aside: {differ}");
}

#[test]
fn rails_their_material_carries_by_the_clock_are_followed_as_a_moving_camera_is() {
    let Some(mut gfx) = gfx("rails_their_material_carries_by_the_clock_are_followed_as_a_moving_camera_is")
    else {
        return;
    };
    let step = 12.0 / 128.0 / 3.0;
    let graph = Graph { materials: vec![carrier()], ..Graph::implicit_3d() };
    let plain = blinking(&pass_by(&mut gfx, &graph, 40, step, true)[8..]);
    let steadied = graph.clone().steadied(1.0);
    let carried = pass_by(&mut gfx, &steadied, 40, step, true);
    assert!(plain > 0.02, "without, the rails blink: {plain}");
    assert!(blinking(&carried[8..]) < plain / 20.0, "with, a twentieth of that at most");
    // Carried as the camera passing them would see them, they are the picture it draws
    // within a few levels: followed by their motion, not only held to the colours round
    // them (which, measured, is twice as far from it).
    let passed = pass_by(&mut gfx, &steadied, 40, step, false);
    let apart: u32 = passed[39].iter().zip(&carried[39]).map(|(a, b)| u32::from(a.abs_diff(*b))).sum();
    assert!(apart < 3 * 128 * 128, "{apart} levels apart over the picture");
}

/// A graph with a second distance pass of half the size beside the one `taa` reads, which
/// the meshes read (as an outline's hull would), draws as the graph without it: each writes
/// the motion beside its own target, of its own size.
#[test]
fn a_second_distance_pass_of_another_size_writes_its_own_motion() {
    let Some(mut gfx) = gfx("a_second_distance_pass_of_another_size_writes_its_own_motion") else {
        return;
    };
    let steadied = Graph::implicit_3d().steadied(1.0);
    let mut two = steadied.clone();
    let first = two.passes.iter().position(|pass| pass.work == Work::Meshes).unwrap();
    for (name, format) in [("half_distance", Format::Rgba8), ("half_depth", Format::Depth)] {
        two.targets.push(TargetSpec { name: name.to_owned(), format, size: Size::Divided(2) });
    }
    two.passes.insert(
        first,
        PassSpec {
            depth: Some("half_depth".to_owned()),
            ..pass("half_seen", Work::Distance, "half_distance", &[])
        },
    );
    two.passes[first + 1].read.push("half_distance".to_owned());
    let step = 12.0 / 128.0 / 3.0;
    let (one, both) = (pass_by(&mut gfx, &steadied, 6, step, false), pass_by(&mut gfx, &two, 6, step, false));
    assert_eq!(one, both);
}

/// `frames` frames of [`pass_by`]'s rails before a dark wall, passed `step` metres a frame,
/// with a view model (a grey block a metre across, three metres ahead through a lens of its
/// own, which does not move) over them: each frame's grey levels.
fn held_by(gfx: &mut Gfx, graph: &Graph, frames: usize, step: f32) -> Vec<Vec<u8>> {
    gfx.use_graph(graph).unwrap();
    let meshes = [
        gfx.mesh(&cube([255, 255, 255, 255]), &Paint::default()).unwrap(),
        gfx.mesh(&cube([128, 128, 128, 255]), &Paint::default()).unwrap(),
        gfx.mesh(&cube([40, 40, 40, 255]), &Paint::default()).unwrap(),
    ];
    let target = gfx.target(128, 128).unwrap();
    let mut wall = placed(2, 0.0, 0.0, -8.0);
    (wall.rows[0][0], wall.rows[1][1]) = (60.0, 60.0);
    let rails = (0..30).map(|i| rail(-5.0 + i as f32 * 0.37, 0.02));
    let rails: Vec<MeshDraw> = rails.chain([wall]).collect();
    let held = [placed(1, 0.0, 0.0, -3.0)];
    (0..frames)
        .map(|frame| {
            let view = View3 { held: Some(from(0.0).clip), ..from(frame as f32 * step) };
            let batch = Batch {
                meshes: &rails,
                held: &held,
                view,
                ..Batch::new(Color::rgb(0x000000), Camera::pixels(128.0, 128.0), &[])
            };
            gfx.render(&target, &batch, &[], &meshes);
            pixels(&gfx.read(&target).unwrap()).iter().map(|p| p[0]).collect()
        })
        .collect()
}

/// A view model stands still on the screen while the world passes behind it, so `taa`
/// keeps it where it is: its distance pass draws it, with its motion (none of its own),
/// and the block within its edges is the block drawn still, to the level (its edges are
/// softened by the jitter: the next test). Followed by the world behind, as before, it
/// was 1368 levels from it.
#[test]
fn a_view_model_is_followed_as_it_moves_not_as_the_world_behind_it() {
    let Some(mut gfx) = gfx("a_view_model_is_followed_as_it_moves_not_as_the_world_behind_it") else {
        return;
    };
    // Four pixels a frame; with ambient occlusion's distance pass, and with `taa`'s own.
    let step = 12.0 / 128.0 * 4.0;
    for graph in [Graph::implicit_3d(), Graph::implicit_3d().occluded(1.0, 0.8)] {
        let plain = held_by(&mut gfx, &graph, 1, 0.0).remove(0);
        let steadied = held_by(&mut gfx, &graph.steadied(1.0), 12, step);
        // The block's square, 26 pixels a side in the middle, but its edges' pixels.
        let block = |frame: &[u8]| -> Vec<u8> {
            (52..76).flat_map(|y| frame[y * 128 + 52..y * 128 + 76].to_vec()).collect()
        };
        let apart: u32 =
            block(&plain).iter().zip(block(&steadied[11])).map(|(a, b)| u32::from(a.abs_diff(b))).sum();
        assert!(apart < 24 * 24, "{apart} levels from the block drawn still");
    }
}

/// A view model drawn a part of a pixel aside each frame with the world: still, before a
/// still wall, its edges are softened as a still world's are, so `taa` gives the block a
/// coverage at its edges where the frame drawn without it has them hard. Drawn where the
/// view's own lens is and not moved aside, it was the hard picture every frame.
#[test]
fn a_still_view_model_is_drawn_aside_with_the_world_and_its_edges_softened() {
    let Some(mut gfx) = gfx("a_still_view_model_is_drawn_aside_with_the_world_and_its_edges_softened") else {
        return;
    };
    let frames = |gfx: &mut Gfx, graph: &Graph, frames: usize| -> Vec<u8> {
        gfx.use_graph(graph).unwrap();
        let meshes = [
            gfx.mesh(&cube([128, 128, 128, 255]), &Paint::default()).unwrap(),
            gfx.mesh(&cube([40, 40, 40, 255]), &Paint::default()).unwrap(),
        ];
        let target = gfx.target(128, 128).unwrap();
        let mut wall = placed(1, 0.0, 0.0, -8.0);
        (wall.rows[0][0], wall.rows[1][1]) = (60.0, 60.0);
        let (world, held) = ([wall], [placed(0, 0.0, 0.0, -3.0)]);
        let view = View3 { held: Some(from(0.0).clip), ..from(0.0) };
        let mut last = Vec::new();
        for _ in 0..frames {
            let batch = Batch {
                meshes: &world,
                held: &held,
                view: view.clone(),
                ..Batch::new(Color::rgb(0x000000), Camera::pixels(128.0, 128.0), &[])
            };
            gfx.render(&target, &batch, &[], &meshes);
            last = pixels(&gfx.read(&target).unwrap()).iter().map(|p| p[0]).collect();
        }
        last
    };
    let hard = frames(&mut gfx, &Graph::implicit_3d(), 1);
    let soft = frames(&mut gfx, &Graph::implicit_3d().steadied(1.0), 16);
    // The block's edges, a pixel wide all round, 26 pixels a side: 100 pixels, measured.
    let softened = hard.iter().zip(&soft).filter(|(a, b)| a.abs_diff(**b) > 8).count();
    assert!(softened >= 80, "{softened} pixels softened");
}

/// `frames` frames of a still view of a grey wall eight metres ahead and a white block a
/// metre across seven metres ahead, the light that is everywhere `light[0]` before frame
/// `at` and `light[1]` from it, and the block `x[0]` metres across before it and `x[1]` from
/// it (a script's move: no motion of its own): each frame's grey levels.
fn relit(
    gfx: &mut Gfx,
    graph: &Graph,
    frames: usize,
    at: usize,
    light: [f32; 2],
    x: [f32; 2],
) -> Vec<Vec<u8>> {
    gfx.use_graph(graph).unwrap();
    let meshes = [
        gfx.mesh(&cube([255, 255, 255, 255]), &Paint::default()).unwrap(),
        gfx.mesh(&cube([160, 160, 160, 255]), &Paint::default()).unwrap(),
    ];
    let target = gfx.target(128, 128).unwrap();
    let mut wall = placed(1, 0.0, 0.0, -8.0);
    (wall.rows[0][0], wall.rows[1][1]) = (60.0, 60.0);
    (0..frames)
        .map(|frame| {
            let after = usize::from(frame >= at);
            let drawn = [wall, placed(0, x[after], 0.0, -7.0)];
            let view = View3 { ambient: [light[after]; 3], ..from(0.0) };
            let batch = Batch {
                meshes: &drawn,
                view,
                ..Batch::new(Color::rgb(0x000000), Camera::pixels(128.0, 128.0), &[])
            };
            gfx.render(&target, &batch, &[], &meshes);
            pixels(&gfx.read(&target).unwrap()).iter().map(|p| p[0]).collect()
        })
        .collect()
}

/// A still view whose light goes down to a third, and a block a script moves away: a
/// second later `taa` gives the picture drawn without it, where the block was and on the
/// wall, within a few levels. Held a margin beyond the colours round them, as the margin
/// that keeps a line thinner than a pixel held them, the wall stayed brighter and the block
/// stayed where it was, faded, for as long as the view stood still: 14 levels off.
#[test]
fn light_that_changed_and_a_thing_that_moved_on_leave_nothing_kept_in_a_still_view() {
    let Some(mut gfx) =
        gfx("light_that_changed_and_a_thing_that_moved_on_leave_nothing_kept_in_a_still_view")
    else {
        return;
    };
    let (light, x) = ([1.0, 0.3], [-1.0, 3.0]);
    let plain = relit(&mut gfx, &Graph::implicit_3d(), 1, 0, light, x).remove(0);
    let steadied = relit(&mut gfx, &Graph::implicit_3d().steadied(1.0), 100, 40, light, x);
    // Where the block was, nine pixels a side left of the middle but its edges, and a patch
    // of wall above it.
    let apart = |frame: &[u8], ys: std::ops::Range<usize>, xs: std::ops::Range<usize>| {
        ys.flat_map(|y| xs.clone().map(move |x| y * 128 + x))
            .map(|at| frame[at].abs_diff(plain[at]))
            .max()
            .unwrap()
    };
    let last = &steadied[99];
    assert!(apart(last, 61..67, 52..58) <= 3, "where the block was, {} levels", apart(last, 61..67, 52..58));
    assert!(apart(last, 20..40, 30..60) <= 3, "on the wall, {} levels", apart(last, 20..40, 30..60));
}

/// One block brighter than a half float holds, for one frame of a still view: the frames
/// after it are the picture drawn without it. What it left in the kept picture was not a
/// number, and in a browser it stayed there, spread to its neighbours each frame and by the
/// first blur over the whole screen: black for as long as the game ran.
#[test]
fn a_frame_with_a_colour_that_is_not_a_number_leaves_nothing_behind() {
    let Some(mut gfx) = gfx("a_frame_with_a_colour_that_is_not_a_number_leaves_nothing_behind") else {
        return;
    };
    for bad in [1e30, f32::INFINITY, f32::NAN] {
        gfx.use_graph(&super::tonemap::hdr(1.0).steadied(1.0)).unwrap();
        let meshes = [gfx.mesh(&cube([160, 160, 160, 255]), &Paint::default()).unwrap()];
        let target = gfx.target(128, 128).unwrap();
        let mut wall = placed(0, 0.0, 0.0, -8.0);
        (wall.rows[0][0], wall.rows[1][1]) = (60.0, 60.0);
        let block = MeshDraw { emission: [bad, bad, bad, 0.0], ..placed(0, 0.0, 0.0, -7.0) };
        let mut frames = Vec::new();
        for frame in 0..60 {
            let drawn = if frame == 20 { vec![wall, block] } else { vec![wall] };
            let batch = Batch {
                meshes: &drawn,
                view: from(0.0),
                ..Batch::new(Color::rgb(0x000000), Camera::pixels(128.0, 128.0), &[])
            };
            gfx.render(&target, &batch, &[], &meshes);
            frames.push(pixels(&gfx.read(&target).unwrap()).to_vec());
        }
        let off = frames[19].iter().zip(&frames[59]).filter(|(a, b)| a[0].abs_diff(b[0]) > 3).count();
        assert_eq!(off, 0, "{bad}: pixels that never came back");
    }
}

/// A polished floor mirrors a block that shines as the screen shows it, whether or not a
/// see-through sheet stands before the block: `taa` keeps the distance of a pixel the sheet
/// covered as not a surface's, and `ssr`, which looks for the block by that distance, finds
/// it. With -1 kept there it found nothing: the floor under a thing in mist, or behind a
/// flame's glow, was black.
#[test]
fn a_floor_mirrors_what_stands_behind_a_see_through_thing() {
    let Some(mut gfx) = gfx("a_floor_mirrors_what_stands_behind_a_see_through_thing") else {
        return;
    };
    let polished = Paint { factors: [1.0, 0.0, 1.0, 0.0], ..Paint::default() };
    let meshes = [
        gfx.mesh(&cube([255, 255, 255, 255]), &polished).unwrap(),
        gfx.mesh(&cube([255, 255, 255, 255]), &Paint::default()).unwrap(),
    ];
    let target = gfx.target(128, 128).unwrap();
    let sized = |mesh: u32, size: [f32; 3], at: [f32; 3]| {
        let mut draw = placed(mesh, at[0], at[1], at[2]);
        for (axis, size) in size.into_iter().enumerate() {
            draw.rows[axis][axis] = size;
        }
        draw
    };
    // The floor a metre under the eye, and on it a block a metre tall whose near face is 7.5
    // metres ahead: rows 64 to 72 of the picture, its mirror image rows 73 to 80.
    let floor = sized(0, [20.0, 1.0, 20.0], [0.0, -1.5, -6.0]);
    let block = MeshDraw { emission: [1.0, 1.0, 1.0, 0.0], ..sized(1, [2.0, 1.0, 1.0], [0.0, -0.5, -8.0]) };
    // Before the block's rows alone, five metres ahead, taking a twentieth of its light.
    let sheet = MeshDraw {
        color: Color { r: 0, g: 0, b: 0, a: 13 },
        look: [-1.0, -1.0, MeshDraw::BLEND, 1.0],
        ..sized(1, [2.5, 1.0, 0.01], [0.0, -0.2, -5.0])
    };
    let mut mirrored = |draws: &[MeshDraw]| -> [i32; 2] {
        // Cut to: nothing of the last picture is left.
        gfx.use_graph(&Graph::implicit_3d()).unwrap();
        let mut graph = Graph::implicit_3d();
        graph.raster.ssr = true;
        gfx.use_graph(&graph.steadied(1.0)).unwrap();
        for _ in 0..12 {
            let batch = Batch {
                meshes: draws,
                view: View3 { ambient: [0.0; 3], ..from(0.0) },
                ..Batch::new(Color::rgb(0x000000), Camera::pixels(128.0, 128.0), &[])
            };
            gfx.render(&target, &batch, &[], &meshes);
        }
        let rgba = gfx.read(&target).unwrap();
        // Under the block, and beside it.
        [64, 24].map(|x| i32::from(pixel(&rgba, 128, x, 76)[0]))
    };
    let [plain, beside] = mirrored(&[floor, block]);
    assert!(plain > beside + 100, "the floor mirrors the block: {plain} against {beside} beside it");
    let [behind, _] = mirrored(&[floor, block, sheet]);
    // As the screen shows it, through the sheet: a little darker.
    assert!((0..40).contains(&(plain - behind)), "behind the sheet {behind}, without it {plain}");
}
