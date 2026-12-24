//! The sky in the pass of meshes: after what hides it and before what shows it, or first
//! where the pass's depth already holds something that fades.
use super::bindings::mesh;
use super::*;

/// What the meshes pass of `graph` draws of `draws`, in order: each run's first instance, and
/// None for the sky; and whether the sky is drawn everywhere.
fn order(graph: Graph, draws: &[MeshDraw]) -> (Vec<Option<u32>>, bool) {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
    let mut batch = Batch { meshes: draws, ..Batch::new(Color::rgb(0), Camera::pixels(64.0, 64.0), &[]) };
    batch.view.sky = Some(crate::SkyView::default());
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false), (false, false)]);
    let passes: Vec<_> = device.recorded.iter().filter(|pass| pass.name == "meshes").collect();
    assert!(passes.len() == 1 && device.recorded.iter().all(|pass| pass.name != "sky"));
    let mut all = false;
    let drawn = passes[0].commands.iter().filter_map(|command| match *command {
        Command::Mesh { first, .. } => Some(Some(first)),
        Command::Sky { everywhere, .. } => {
            all = everywhere;
            Some(None)
        }
        _ => None,
    });
    (drawn.collect(), all)
}

#[test]
fn the_sky_is_drawn_after_what_hides_it_and_before_what_shows_it() {
    let look = |mesh_at: u32, change: fn(&mut MeshDraw)| {
        let mut draw = MeshDraw { mesh: mesh_at, ..mesh() };
        change(&mut draw);
        draw
    };
    let (whole, other) = (look(0, |_| {}), look(1, |_| {}));
    let glass = look(0, |draw| draw.look[2] = MeshDraw::ADD);
    let faded = look(1, |draw| draw.look[3] = 0.5);
    let ringed = look(1, |draw| draw.outline[0] = 2.0);
    let plain = Graph::implicit_sky;
    let steady = || Graph::implicit_sky().steadied(1.0);
    assert_eq!(order(plain(), &[whole, other]), (vec![Some(0), Some(1), None], false));
    assert_eq!(order(plain(), &[whole, other, glass]), (vec![Some(0), Some(1), None, Some(2)], false));
    // A thing that fades shows it, wherever it is among those that do not.
    assert_eq!(order(plain(), &[whole, faded, whole]), (vec![Some(0), None, Some(1), Some(2)], false));
    let (ring, everywhere) = order(plain(), &[whole, ringed]);
    assert_eq!((&ring[..2], everywhere), (&[Some(0), None][..], false));
    // Where the pass's depth is already filled, one that fades would be taken for one that hides.
    assert_eq!(order(steady(), &[whole, other, glass]), (vec![Some(0), Some(1), None, Some(2)], false));
    assert_eq!(order(steady(), &[whole, faded, whole]), (vec![None, Some(0), Some(1), Some(2)], true));
}
