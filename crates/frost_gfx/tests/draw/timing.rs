//! What the graphics card took for each pass, the triangles drawn and the bytes held,
//! as `frost_profile` is told them.

use frost_gfx::graph::{Format, Graph, PassSpec, Size, TargetSpec, Work, FRAME};
use frost_gfx::{MeshData, Paint, View3};

use super::graphs::placed;
use super::*;

fn world() -> Graph {
    Graph {
        targets: vec![TargetSpec { name: "depth".to_owned(), format: Format::Depth, size: Size::Frame }],
        passes: vec![PassSpec {
            name: "world".to_owned(),
            work: Work::Meshes,
            into: FRAME.to_owned(),
            read: vec![],
            depth: Some("depth".to_owned()),
        }],
        materials: Vec::new(),
        effects: Vec::new(),
        raster: Default::default(),
    }
}

/// A square of two triangles.
fn sheet() -> MeshData {
    let mut mesh = MeshData::default();
    for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
        mesh.positions.push([x, y, 0.0]);
        mesh.normals.push([0.0, 0.0, 1.0]);
        mesh.colors.push([200, 200, 200, 255]);
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    mesh
}

/// Each pass's time comes back a frame or more late, under the frame that submitted it,
/// and never stalls a frame; every frame counts the triangles it drew and shows what the
/// device holds.
#[test]
fn the_card_s_time_for_each_pass_comes_back_under_the_frame_that_submitted_it() {
    let Some(mut gfx) = gfx("the_card_s_time_for_each_pass_comes_back_under_the_frame_that_submitted_it")
    else {
        return;
    };
    gfx.use_graph(&world()).unwrap();
    let meshes = [gfx.mesh(&sheet(), &Paint::default()).unwrap()];
    let target = gfx.target(64, 64).unwrap();
    let draws = [placed(0, -1.0, 0.0, -3.0), placed(0, 0.0, 0.0, -3.0), placed(0, 1.0, 0.0, -3.0)];
    let view = View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ambient: [1.0; 3],
        ..View3::default()
    };
    let batch = Batch { meshes: &draws, view, ..Batch::new(BACKGROUND, Camera::pixels(64.0, 64.0), &[]) };
    // A device times passes once somebody keeps what the profiler measures: a frame has
    // ended on this thread.
    frost_profile::end_frame();
    // Each frame waited for, as `frost bench` draws: a frame's timestamps are copied by
    // the next frame's commands, once the device has done its work, and read in the
    // frame after that.
    for _ in 0..8 {
        gfx.render(&target, &batch, &[], &meshes);
        gfx.settle();
        frost_profile::end_frame();
    }
    let rows = frost_profile::frame_rows(2, 9);
    assert!(rows.iter().all(|row| row.triangles == 6), "three squares a frame: {rows:?}");
    let held = frost_profile::last_frame().counters;
    let level =
        |name: &str| held.iter().find(|counter| counter.name == name).map_or(0, |counter| counter.value);
    assert!(level("gpu.buffer_bytes") > 0 && level("gpu.target_bytes") >= 64 * 64 * 4, "{held:?}");
    if !gfx.times_passes() {
        eprintln!("SKIPPED the GPU times: this adapter has no timestamps");
        return;
    }
    // Every frame's time has come back but the last two's, still on their way.
    let timed: Vec<u64> = rows.iter().filter_map(|row| row.gpu_ns).collect();
    assert_eq!(timed.len(), 6, "{rows:?}");
    assert!(timed.iter().all(|ns| *ns > 0 && *ns < 1_000_000_000), "{timed:?}");
    let passes = frost_profile::gpu_passes(2);
    assert_eq!(passes.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["world"]);
    assert_eq!(rows[0].gpu_ns, Some(passes[0].1), "one pass: the frame's time is the pass's");
}

/// A light pass, a pass thousands of times heavier, then light passes after it: each
/// pass's time is its own. Apple's tile GPUs begin a pass's vertex work while the pass
/// before it still shades, so a pass's own two timestamps also hold the heavy pass's
/// shading; the light passes after it must not read as heavy.
#[test]
fn passes_after_a_heavy_one_read_their_own_time_not_the_heavy_one_s() {
    let Some(mut gfx) = gfx("passes_after_a_heavy_one_read_their_own_time_not_the_heavy_one_s") else {
        return;
    };
    let target = |name: &str, size| TargetSpec { name: name.to_owned(), format: Format::Rgba8, size };
    let pass = |name: &str, work, into: &str, read: &[&str]| PassSpec {
        name: name.to_owned(),
        work,
        into: into.to_owned(),
        read: read.iter().map(|read| (*read).to_owned()).collect(),
        depth: None,
    };
    let layers = |at| Work::Layers { from: at, to: at };
    let graph = Graph {
        targets: vec![target("small", Size::Pixels(8)), target("huge", Size::Pixels(4096))],
        passes: vec![
            pass("light_before", layers(0), "small", &[]),
            pass("heavy", layers(1), "huge", &[]),
            pass(
                "join",
                Work::Effect { name: "add".to_owned(), threshold: 0.5, strength: 1.0 },
                FRAME,
                &["small", "huge"],
            ),
            pass("light_after", layers(2), FRAME, &[]),
        ],
        materials: Vec::new(),
        effects: Vec::new(),
        raster: Default::default(),
    };
    gfx.use_graph(&graph).unwrap();
    let target = gfx.target(32, 32).unwrap();
    // Layer 0 and 2: one small square. Layer 1: 400 see-through squares over the whole
    // 4096 by 4096 target, 6.7 billion blended pixels.
    let mut quads = vec![quad(4.0, 4.0, 4.0, 4.0, RED)];
    quads
        .extend((0..400).map(|_| Quad { color: Color { a: 8, ..SAND }, ..quad(0.0, 0.0, 32.0, 32.0, SAND) }));
    quads.push(quad(8.0, 8.0, 4.0, 4.0, RED));
    let marks = [(0, 0), (1, 1), (2, 401)];
    let batch = Batch { layers: &marks, ..Batch::new(BACKGROUND, Camera::pixels(32.0, 32.0), &quads) };
    frost_profile::end_frame();
    let first = frost_profile::frame_number();
    for _ in 0..22 {
        gfx.render(&target, &batch, &[], &[]);
        gfx.settle();
        frost_profile::end_frame();
    }
    if !gfx.times_passes() {
        eprintln!("SKIPPED the GPU times: this adapter has no timestamps");
        return;
    }
    // A card shared with other programs (the gate runs ten GPU tests at once, beside other
    // builds) may do their work between a pass's two timestamps, and that pass reads long in
    // that frame. Another program only ever adds time, so each pass's least time over twenty
    // frames is its own; the overlap this test is about adds the heavy pass's shading to the
    // pass after it in every frame, and its least time holds that too.
    let mut checked = 0;
    let (mut heavy, mut after, mut join) = (u64::MAX, u64::MAX, u64::MAX);
    let mut timed = Vec::new();
    for number in first..first + 20 {
        let passes = frost_profile::gpu_passes(number);
        let time = |name: &str| passes.iter().find(|(pass, _)| pass == name).map(|(_, ns)| *ns);
        let (Some(heavy_ns), Some(after_ns)) = (time("heavy"), time("light_after")) else { continue };
        assert!(heavy_ns > 1_000_000, "6.7 billion blended pixels take more than a millisecond: {passes:?}");
        (heavy, after) = (heavy.min(heavy_ns), after.min(after_ns));
        join = join.min(time("join").unwrap_or(u64::MAX));
        let row = frost_profile::frame_rows(number, number)[0];
        let total = row.gpu_ns.unwrap();
        if checked == 0 {
            eprintln!("{passes:?} of {total} ns, overlapped: {}", row.gpu_overlapped);
        }
        let sum: u64 = passes.iter().map(|(_, ns)| ns).sum();
        assert!(sum <= total, "the passes add up to no more than the frame: {sum} > {total}: {passes:?}");
        timed.push(passes);
        checked += 1;
    }
    assert!(checked >= 14, "most frames timed the heavy pass and the one after it");
    assert!(after * 20 < heavy, "a square after the heavy pass is not the heavy pass's time: {timed:?}");
    if join != u64::MAX {
        assert!(join * 20 < heavy, "a 32 by 32 effect is not the heavy pass's time: {timed:?}");
    }
}
