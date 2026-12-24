//! What a frame records of a pass that rests ([`Batch::resting`]).
use super::*;
use crate::graph::{PassSpec, Work};

/// The passes of a frame of one mesh drawn by `graph` with `resting` at rest: each one's name,
/// how many commands it has and what it clears its target to.
type Recorded = Vec<(String, usize, Option<[f64; 4]>)>;

/// Those of each of `frames`, drawn one after another by one runner, and the shadow passes.
fn recorded(graph: &Graph, frames: &[&[&str]]) -> Vec<(Recorded, usize)> {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
    let names: Vec<String> = runner.graph().steps.iter().map(|step| step.name.clone()).collect();
    let draws = [super::bindings::mesh()];
    let mut batch = Batch {
        meshes: &draws,
        bounds: &[[0., 0., 0.5, 0.1]],
        ..Batch::new(Color::rgb(0x336699), Camera::pixels(64., 64.), &[])
    };
    let mut shot = Vec::new();
    for (at, resting) in frames.iter().enumerate() {
        // The shadow's place moves with the frame, so that no kept map stands for its pass.
        let lift = 0.01 + at as f32 * 0.01;
        batch.view.shadow = Some(Shadow { clip: batch.view.clip, lift, bias: 0.0001 });
        batch.resting = resting;
        (device.recorded, device.passes) = (Vec::new(), 0);
        runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
        let passes = device.recorded.iter().filter(|pass| names.contains(&pass.name));
        shot.push((
            passes.map(|pass| (pass.name.clone(), pass.commands.len(), pass.clear)).collect(),
            device.passes,
        ));
    }
    shot
}

/// The pass `name` of a frame's.
fn of<'a>(passes: &'a Recorded, name: &str) -> Option<&'a (String, usize, Option<[f64; 4]>)> {
    passes.iter().find(|(is, ..)| is == name)
}

#[cfg(feature = "mirror")]
#[test]
fn a_mirror_at_rest_is_cleared_to_nothing_and_the_rest_of_the_frame_is_as_it_was() {
    let graph = Graph::implicit_3d().mirrored(0.0, vec!["floor".into()], crate::graph::Size::Divided(2));
    let frames = recorded(&graph, &[&[], &["mirrored"], &["layers"], &[]]);
    let [(awake, shadows), (resting, cast), (still, _), (again, _)] = &frames[..] else { panic!() };
    assert!(of(awake, "mirrored").unwrap().1 > 0);
    assert_eq!(of(resting, "mirrored").unwrap(), &("mirrored".to_owned(), 0, Some([0.0; 4])));
    let but = |passes: &Recorded, name: &str| -> Recorded {
        passes.iter().filter(|(is, ..)| is != name).cloned().collect()
    };
    assert_eq!(but(resting, "mirrored"), but(awake, "mirrored"));
    assert_eq!((*shadows, *cast), (1, 1), "the lit pass still sees the shadows");
    assert_eq!(but(still, "layers"), but(awake, "layers"));
    assert_eq!(again, awake, "a pass that rested is drawn again as it was");
}

#[test]
fn a_frame_whose_meshes_rest_keeps_its_background_and_casts_no_shadows() {
    let frames = recorded(&Graph::implicit_3d(), &[&[], &["meshes"]]);
    let [(awake, shadows), (resting, cast)] = &frames[..] else { panic!() };
    let clear = of(awake, "meshes").unwrap().2;
    assert!(clear.is_some_and(|clear| clear[2] > 0.0));
    assert_eq!(of(resting, "meshes").unwrap(), &("meshes".to_owned(), 0, clear));
    assert_eq!((*shadows, *cast), (1, 0));
}

/// A second pass of meshes over the first's: at rest it has no pass at all, unless it is the
/// one that makes the samples one.
#[test]
fn a_pass_that_clears_nothing_rests_without_a_pass_but_for_the_samples_it_makes_one() {
    let mut graph = Graph::implicit_3d();
    let at = graph.passes.iter().position(|pass| pass.work == Work::Meshes).unwrap();
    let more = PassSpec { name: "more".to_owned(), ..graph.passes[at].clone() };
    graph.passes.insert(at + 1, more);
    for samples in [1, 4] {
        graph.raster.samples = samples;
        let frames = recorded(&graph, &[&[], &["more"]]);
        assert!(of(&frames[0].0, "more").unwrap().1 > 0);
        let rests = of(&frames[1].0, "more").map(|(_, commands, clear)| (*commands, *clear));
        assert_eq!(rests, (samples > 1).then_some((0, None)), "{samples} samples");
    }
}
