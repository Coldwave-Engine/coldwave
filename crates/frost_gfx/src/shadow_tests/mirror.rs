//! A flat mirror costs a game without one nothing: the pipelines, view groups and binds it
//! had before there was a mirror (counted with this same world in a program without the
//! `mirror` feature, whose lit path is the one before there was a mirror), and none reads one. In a game with one, the pipelines of the lit pass read it as group 3, but a
//! material's with pictures of its own, which are group 3 (`stage::Owned`).
use super::*;
use crate::graph::{Lit, Size};

/// The recorder's meshes are no mirror's.
impl crate::run::Part for (bool, bool) {
    fn mirror(&self) -> bool {
        false
    }
}

/// A world with ambient occlusion and two materials, the second with a picture of its own,
/// a part of each and one plain, drawn once (with a mirror whose part is no part's when
/// `mirror`); the device it was drawn on.
fn drawn(mirror: bool) -> Recorder {
    let mut graph = Graph::implicit_3d().occluded(0.5, 1.0);
    graph.materials.push(MaterialSpec { name: "plain".into(), ..MaterialSpec::default() });
    graph.materials.push(MaterialSpec {
        name: "sea".into(),
        pictures: vec!["foam.png".into()],
        ..MaterialSpec::default()
    });
    if mirror {
        graph = graph.mirrored(0.0, vec!["floor".into()], Size::Divided(2));
    }
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
    let draws: Vec<_> = (0..3).map(|material| MeshDraw { material, ..super::bindings::mesh() }).collect();
    let bounds = vec![[0., 0., 0.5, 0.1]; draws.len()];
    let batch =
        Batch { meshes: &draws, bounds: &bounds, ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    device
}

/// The pipelines asked for, and in the lit pass the pipelines and view groups bound.
fn counted(device: &Recorder) -> (usize, usize, usize) {
    let pass = device.recorded.iter().find(|pass| pass.name == "meshes").unwrap();
    let count = |is: fn(&Command) -> bool| pass.commands.iter().filter(|command| is(command)).count();
    (
        device.modes.len(),
        count(|command| matches!(command, Command::Pipeline(_))),
        count(|command| matches!(command, Command::View(_))),
    )
}

#[test]
fn a_game_without_a_mirror_has_the_pipelines_and_bindings_it_had_before_one() {
    let device = drawn(false);
    // A program without a mirror, this world: 15 pipelines asked for (one sample, the depth
    // prepass's twins); in the lit pass, 3 binds of a pipeline and 3 of the view group.
    assert_eq!(counted(&device), (15, 3, 3));
    for (_, kind, _) in &device.modes {
        if let PipelineKind::Meshes(.., lit) = kind {
            assert!(!lit.mirror && !lit.mirrored, "{kind:?}");
        }
        let materials = [
            MaterialSpec::default(),
            MaterialSpec { pictures: vec!["foam.png".into()], ..MaterialSpec::default() },
        ];
        let own = matches!(kind, PipelineKind::Meshes(_, _, 2, _) | PipelineKind::Distance(_, _, 2));
        assert_eq!(
            crate::stage::pictured(kind, &materials, &[]).is_some(),
            own,
            "group 3 is a material's own pictures alone: {kind:?}"
        );
    }
    for pass in &device.recorded {
        assert!(
            !pass.commands.iter().any(|command| matches!(command, Command::Reflections { .. })),
            "{}",
            pass.name
        );
    }
}

#[test]
fn with_a_mirror_the_lit_pass_reads_it_but_through_a_material_s_own_pictures() {
    let device = drawn(true);
    let pass = device.recorded.iter().find(|pass| pass.name == "meshes").unwrap();
    let mirror = pass.commands.iter().position(|command| matches!(command, Command::Reflections { .. }));
    let first = pass.commands.iter().position(|command| matches!(command, Command::Pipeline(_)));
    assert!(mirror.is_some() && mirror < first, "the mirror is named before the first pipeline");
    let mut read = 0;
    for (_, kind, _) in &device.modes {
        let PipelineKind::Meshes(_, _, material, lit) = kind else { continue };
        if lit.mirrored {
            assert!(!lit.mirror, "the mirror's own pass reads none");
            continue;
        }
        assert_eq!(lit.mirror, *material != 2, "{kind:?}");
        read += usize::from(lit.mirror);
    }
    assert!(read > 0);
    // The mirror's pass draws into its target, which the lit pass reads.
    assert!(device.recorded.iter().any(|pass| pass.name == "mirrored"));
    let _ = Lit::default();
}

/// What has pictures of its own is drawn by its own pipeline in every lit pass, whatever the
/// pass reflects: a material's part, a painted ground's tiles and its grass, fur, beside a flat
/// mirror, `ssr` or both, in the frame's pass and in the mirror's. Such a pipeline binds its
/// pictures where a pass binds what it reflects and so reads none (`Lit::of`); named without
/// that rule it was not the one the graph made, and a ground's pipeline drew the part: a
/// material's not at all, a painted ground in its weights read for pictures and its tints
/// for a glow.
#[test]
fn what_has_pictures_of_its_own_is_drawn_by_its_own_pipeline_whatever_the_pass_reflects() {
    use crate::stage::{FUR, GRASS, PAINTED};
    for (mirror, ssr) in [(true, false), (false, true), (true, true)] {
        let mut graph = Graph::implicit_3d();
        graph.materials.push(MaterialSpec { name: "plain".into(), ..MaterialSpec::default() });
        graph.materials.push(MaterialSpec {
            name: "sea".into(),
            pictures: vec!["foam.png".into()],
            ..MaterialSpec::default()
        });
        if mirror {
            graph = graph.mirrored(0.0, vec!["floor".into()], Size::Divided(2));
        }
        if ssr {
            graph.raster.ssr = true;
            graph = graph.steadied(1.0);
        }
        let mut device = Recorder::default();
        let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
        let draws =
            [0, 1, 2, PAINTED, GRASS, FUR].map(|material| MeshDraw { material, ..super::bindings::mesh() });
        let bounds = [[0., 0., 0.5, 0.1]; 6];
        let batch = Batch {
            meshes: &draws,
            bounds: &bounds,
            ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[])
        };
        runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
        for (pass, reflects) in [("meshes", true)].into_iter().chain(mirror.then_some(("mirrored", false))) {
            let recorded = device.recorded.iter().find(|recorded| recorded.name == pass).unwrap();
            // Each pipeline the pass drew with: its material, and whether it reads reflections.
            let mut drew: Vec<(u32, bool)> = recorded
                .commands
                .iter()
                .filter_map(|command| match command {
                    Command::Pipeline(id) => device.modes.iter().find(|(made, ..)| made == id),
                    _ => None,
                })
                .filter_map(|(_, kind, _)| match kind {
                    PipelineKind::Meshes(_, _, material, lit) => Some((*material, lit.reflects())),
                    _ => None,
                })
                .collect();
            drew.sort_unstable();
            // A flat mirror shows a body and not its fur.
            let mut wanted = vec![
                (0, reflects),
                (1, reflects),
                (2, false),
                (FUR, false),
                (GRASS, false),
                (PAINTED, false),
            ];
            wanted.retain(|(material, _)| pass == "meshes" || *material != FUR);
            assert_eq!(drew, wanted, "the {pass} pass of a game with a mirror ({mirror}) and ssr ({ssr})");
        }
    }
}
