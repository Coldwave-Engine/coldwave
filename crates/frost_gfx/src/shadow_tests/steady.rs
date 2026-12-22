//! `taa` with two distance passes: each writes its motion beside its own target, and `taa`
//! reads the motion of the one it reads.
use super::*;

/// Ambient occlusion's distance pass, read only by its own effects, and `taa`'s after them,
/// into a target of the same format and size: their lives do not meet, so they share a
/// slot, and `taa` reads the motion of its own, the later of the two.
#[test]
fn taa_reads_the_motion_of_the_distance_pass_it_reads_where_two_share_a_slot() {
    let mut graph = Graph::implicit_3d().steadied(1.0).occluded(1.0, 0.8);
    let seen = graph.passes.iter().position(|pass| pass.name == "taa_seen").unwrap();
    let pass = graph.passes.remove(seen);
    let meshes = graph.passes.iter().position(|pass| pass.work == Work::Meshes).unwrap();
    graph.passes[meshes].read = vec!["ao".to_owned()];
    graph.passes.insert(meshes, pass);
    // Declared after ambient occlusion's, as the slots are given in that order.
    let distance = graph.targets.iter().position(|target| target.name == "taa_distance").unwrap();
    let target = graph.targets.remove(distance);
    graph.targets.push(target);
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
    let batch = Batch::new(Color::rgb(0), Camera::pixels(64.0, 64.0), &[]);
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[]);
    let step = |name: &str| runner.graph.steps.iter().position(|step| step.name == name).unwrap();
    let (ao, taa) = (step("ao_seen"), step("taa_seen"));
    assert_eq!(runner.graph.steps[ao].into, runner.graph.steps[taa].into, "one slot");
    let kept = runner.made.steady.as_ref().expect("a graph with `taa`");
    let motion = |at: usize| match kept.beside(at, Dest::<()>::Target(0)) {
        Dest::Beside(_, motion) => motion,
        _ => panic!("a distance pass writes its motion beside its target"),
    };
    assert_ne!(motion(ao), motion(taa));
    assert_eq!(kept.motion, motion(taa));
}
