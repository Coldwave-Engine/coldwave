//! The frame graph's tests (`graph.rs`).
use super::PipelineKind::{Mixed, Quads, Shapes};
use super::*;

fn pass(name: &str, work: Work, into: &str, read: &[&str]) -> PassSpec {
    let read = read.iter().map(|read| (*read).to_owned()).collect();
    PassSpec { name: name.to_owned(), work, into: into.to_owned(), read, depth: None }
}

fn target(name: &str, format: Format, size: Size) -> TargetSpec {
    TargetSpec { name: name.to_owned(), format, size }
}

fn layers() -> Work {
    Work::Layers { from: i32::MIN, to: i32::MAX }
}

fn effect(name: &str) -> Work {
    Work::Effect { name: name.to_owned(), threshold: 0.6, strength: 1.0 }
}

#[test]
fn the_implicit_graph_is_one_pass_of_every_layer_into_the_frame_with_the_quads_and_shapes_pipelines() {
    let compiled = Graph::implicit().compile().unwrap();
    assert_eq!(compiled.steps.len(), 1);
    let step = &compiled.steps[0];
    assert_eq!((step.into, step.clear, step.bars, step.pipeline), (None, true, true, 0));
    assert_eq!(step.work, Work::Layers { from: i32::MIN, to: i32::MAX });
    assert_eq!(compiled.pipelines, [Quads(Format::Rgba8), Shapes(Format::Rgba8), Mixed(Format::Rgba8)]);
    assert!(compiled.culled.is_empty() && compiled.slots.is_empty());
}

#[test]
fn a_pass_nothing_reads_is_culled_and_targets_whose_lives_do_not_meet_share_a_texture() {
    let half = Size::Divided(2);
    let graph = Graph {
        targets: vec![
            target("scene", Format::Rgba16Float, Size::Frame),
            target("down", Format::Rgba16Float, half),
            target("up", Format::Rgba16Float, half),
            target("again", Format::Rgba16Float, half),
            target("unused", Format::Rgba8, Size::Frame),
        ],
        passes: vec![
            pass("world", Work::Layers { from: -1000, to: 99 }, "scene", &[]),
            pass("debug", effect("copy"), "unused", &["scene"]),
            pass("halve", effect("blur"), "down", &["scene"]),
            pass("widen", effect("blur"), "up", &["down"]),
            pass("soften", effect("blur"), "again", &["up"]),
            pass("tone", effect("add"), FRAME, &["scene", "again"]),
            pass("ui", Work::Layers { from: 100, to: 1000 }, FRAME, &[]),
        ],
        materials: Vec::new(),
        effects: Vec::new(),
        raster: Default::default(),
    };
    let compiled = graph.compile().unwrap();
    assert_eq!(compiled.culled, ["debug"]);
    let names: Vec<&str> = compiled.steps.iter().map(|step| step.name.as_str()).collect();
    assert_eq!(names, ["world", "halve", "widen", "soften", "tone", "ui"], "the written order, kept");
    // down lives for passes 1 and 2, again for 3 and 4: one texture. up meets both.
    let slot = |name: &str| compiled.targets.iter().find(|(target, _)| target == name).unwrap().1;
    assert_eq!(slot("down"), slot("again"));
    assert_ne!(slot("down"), slot("up"));
    assert_eq!(compiled.slots.len(), 3, "scene, and two half-size textures for three targets");
    assert!(compiled.targets.iter().all(|(name, _)| name != "unused"), "a culled target has no texture");
    // The first pass into a target clears it; the last into the frame draws the bars.
    let flags: Vec<(bool, bool)> = compiled.steps.iter().map(|step| (step.clear, step.bars)).collect();
    assert_eq!(
        flags,
        [(true, false), (true, false), (true, false), (true, false), (true, false), (false, true)]
    );
    // The quads of the world and of the interface are one pipeline each format.
    let kinds = &compiled.pipelines;
    assert_eq!(kinds.iter().filter(|kind| matches!(kind, PipelineKind::Quads(_))).count(), 2);
    assert_eq!(
        kinds.iter().filter(|kind| matches!(kind, PipelineKind::Effect(name, ..) if name == "blur")).count(),
        1
    );
}

#[test]
fn an_effect_into_the_frame_still_has_the_quads_pipeline_for_the_bars() {
    let graph = Graph {
        targets: vec![target("scene", Format::Rgba8, Size::Frame)],
        passes: vec![
            pass("world", Work::Layers { from: i32::MIN, to: i32::MAX }, "scene", &[]),
            pass("show", effect("copy"), FRAME, &["scene"]),
        ],
        materials: Vec::new(),
        effects: Vec::new(),
        raster: Default::default(),
    };
    let compiled = graph.compile().unwrap();
    assert!(compiled.steps[1].bars);
    assert_eq!(
        compiled.pipelines,
        [
            PipelineKind::Quads(Format::Rgba8),
            PipelineKind::Effect("copy".to_owned(), Format::Rgba8, true),
            PipelineKind::Shapes(Format::Rgba8),
            PipelineKind::Mixed(Format::Rgba8)
        ],
        "the world's quads and the bars share one pipeline, and its shapes' pipeline is beside it"
    );
}

#[test]
fn a_meshes_pass_tests_depth_which_its_first_use_clears_and_no_effect_reads() {
    let depth = || Some("depth".to_owned());
    let graph = Graph {
        targets: vec![
            target("depth", Format::Depth, Size::Frame),
            target("scene", Format::Rgba8, Size::Frame),
        ],
        passes: vec![
            PassSpec { depth: depth(), ..pass("world", Work::Meshes, "scene", &[]) },
            PassSpec { depth: depth(), ..pass("more", Work::Meshes, "scene", &[]) },
            pass("show", effect("copy"), FRAME, &["scene"]),
        ],
        materials: Vec::new(),
        effects: Vec::new(),
        raster: Default::default(),
    };
    let compiled = graph.compile().unwrap();
    let slot = compiled.targets.iter().find(|(name, _)| name == "depth").unwrap().1;
    assert_eq!((compiled.steps[0].depth, compiled.steps[1].depth), (Some((slot, true)), Some((slot, false))));
    assert!(compiled.pipelines.contains(&PipelineKind::Meshes(Format::Rgba8, true, 0, Lit::default())));
    // Depth is only for meshes, and only into a depth target.
    let refused = |pass: PassSpec| {
        Graph {
            targets: graph.targets.clone(),
            passes: vec![pass],
            materials: Vec::new(),
            effects: Vec::new(),
            raster: Default::default(),
        }
        .compile()
        .unwrap_err()
    };
    assert!(matches!(
        refused(PassSpec { depth: depth(), ..pass("a", layers(), FRAME, &[]) }),
        GraphError::NotDrawn { .. }
    ));
    let into_scene = PassSpec { depth: Some("scene".to_owned()), ..pass("a", Work::Meshes, FRAME, &[]) };
    assert!(matches!(refused(into_scene), GraphError::NotDrawn { .. }));
}

#[test]
fn a_3d_game_with_no_graph_draws_its_meshes_then_its_layers() {
    let compiled = Graph::implicit_3d().compile().unwrap();
    let names: Vec<&str> = compiled.steps.iter().map(|step| step.name.as_str()).collect();
    assert_eq!(names, ["meshes", "layers"]);
    assert_eq!((compiled.steps[0].depth, compiled.steps[1].bars), (Some((0, true)), true));
}

#[test]
fn a_3d_game_with_a_sky_and_no_graph_draws_the_sky_in_the_meshes_pass_with_a_pipeline_of_its_own() {
    let compiled = Graph::implicit_sky().compile().unwrap();
    let names: Vec<&str> = compiled.steps.iter().map(|step| step.name.as_str()).collect();
    assert_eq!(names, ["sky", "meshes", "layers"]);
    let flags: Vec<(bool, bool)> = compiled.steps.iter().map(|step| (step.clear, step.bars)).collect();
    assert_eq!(flags, [(false, false), (true, false), (false, true)], "the meshes' pass clears the frame");
    assert_eq!(compiled.steps.iter().map(|step| step.within).collect::<Vec<_>>(), [Some(1), None, None]);
    assert_eq!(compiled.steps[0].depth, None);
    assert_eq!(compiled.pipelines[compiled.steps[0].pipeline], PipelineKind::Sky(Format::Rgba8, true));
    // Meshes that test no depth cannot tell where it shows: it is a pass before them.
    let mut flat = Graph::implicit_sky();
    flat.passes[1].depth = None;
    let compiled = flat.compile().unwrap();
    assert_eq!((compiled.steps[0].clear, compiled.steps[0].within), (true, None));
    assert_eq!(compiled.pipelines[compiled.steps[0].pipeline], PipelineKind::Sky(Format::Rgba8, false));
    // The sky tests no depth.
    let mut graph = Graph::implicit_sky();
    graph.passes[0].depth = Some("depth".to_owned());
    assert!(matches!(graph.compile().unwrap_err(), GraphError::NotDrawn { .. }));
}

#[test]
fn a_graph_that_cannot_run_is_refused_with_why() {
    let layers = Work::Layers { from: 0, to: 0 };
    let refused = |targets: Vec<TargetSpec>, passes: Vec<PassSpec>| {
        Graph { targets, passes, materials: Vec::new(), effects: Vec::new(), raster: Default::default() }
            .compile()
            .unwrap_err()
    };
    let scene = || target("scene", Format::Rgba8, Size::Frame);
    assert_eq!(
        refused(vec![target(FRAME, Format::Rgba8, Size::Frame)], vec![]),
        GraphError::Twice(FRAME.to_owned())
    );
    assert!(matches!(
        refused(vec![], vec![pass("a", layers.clone(), "nowhere", &[])]),
        GraphError::NoTarget { .. }
    ));
    assert!(matches!(
        refused(vec![scene()], vec![pass("a", effect("blur"), "scene", &["scene"])]),
        GraphError::ReadsItself { .. }
    ));
    assert!(matches!(
        refused(vec![scene()], vec![pass("a", effect("blur"), FRAME, &["scene"])]),
        GraphError::ReadBeforeWritten { .. }
    ));
    assert_eq!(
        refused(vec![], vec![pass("a", effect("sparkle"), FRAME, &[])]),
        GraphError::Effect {
            pass: "a".to_owned(),
            problem: "runs `sparkle`, which is not an effect: copy, bright, blur, add, panini, aces, ao, ao_blur, resample, glass_down, glass_up, taa"
                .to_owned()
        }
    );
    assert!(matches!(
        refused(
            vec![scene()],
            vec![pass("a", layers.clone(), "scene", &[]), pass("b", effect("add"), FRAME, &["scene"])]
        ),
        GraphError::Effect { .. }
    ));
    assert_eq!(refused(vec![scene()], vec![pass("a", layers.clone(), "scene", &[])]), GraphError::NoFrame);
    let depth = target("depth", Format::Depth, Size::Frame);
    assert!(matches!(
        refused(vec![depth], vec![pass("a", layers, "depth", &[])]),
        GraphError::NotDrawn { .. }
    ));
}
