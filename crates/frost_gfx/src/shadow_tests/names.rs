//! What a check of a game's shaders looks at (`checked.rs`), held to the pipelines the runner
//! asks a device for as a game with all there is loads: a material that declares every name of
//! ours, and one that reads all it is offered, compile in each of them, and no name of ours is in
//! one that the check has not looked at.
use super::*;
use crate::checked::{forms, naga_says};
use crate::graph::{Lit, MaterialSpec};
use crate::own::tests::every::{material, names, offered};
use std::collections::BTreeSet;

#[test]
fn a_material_that_declares_every_name_of_ours_compiles_in_every_pipeline_there_is() {
    let materials = [material(), MaterialSpec { pictures: vec!["b.png".to_owned()], ..offered() }];
    let mut graph = Graph::implicit_3d().occluded(1.0, 1.0).steadied(1.0).outlined().lensed();
    graph = graph.many_lit().fog_lit().mirrored(0.0, vec!["floor".to_owned()], crate::graph::Size::Frame);
    graph.materials = materials.to_vec();
    (graph.raster.cull, graph.raster.samples) = (true, 4);
    (graph.raster.baked, graph.raster.ssr) = (true, true);
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, graph.compile().unwrap()).unwrap();
    let every = crate::Warm {
        masked: true,
        posed: true,
        doors: true,
        impostors: true,
        over: true,
        sky: true,
        outline: true,
        painted: true,
        grass: true,
        fur: true,
        many: true,
        fades: true,
        fog_lights: true,
        lens: true,
    };
    runner.warm(&mut device, every);
    let looked = forms(&MaterialSpec::default());
    let looked = looked.map(|(lit, mode)| names(&crate::stage::meshes(&[], 0, (mode.hdr, lit), mode)));
    let looked: BTreeSet<String> = looked.into_iter().flatten().collect();
    let mut texts = std::collections::HashSet::new();
    for (_, kind, mode) in &device.modes {
        let (number, lit) = match *kind {
            PipelineKind::Meshes(_, _, number, lit) => (number, lit),
            PipelineKind::Distance(_, _, number) => (number, Lit::default()),
            _ => continue,
        };
        if number == 0 || number as usize > materials.len() {
            continue;
        }
        let of = |materials: &[MaterialSpec], number| {
            crate::stage::meshes(materials, number, (mode.hdr, lit), *mode)
        };
        let text = of(&materials, number);
        if texts.insert(text.clone()) {
            naga_says(&text).unwrap_or_else(|said| panic!("{kind:?} {mode:?}: {said}"));
            let new: Vec<String> = names(&of(&[], 0)).difference(&looked).cloned().collect();
            assert!(new.is_empty(), "{kind:?} {mode:?} has {new:?}, which no check looks at");
        }
    }
    assert!(texts.len() > 20 && device.modes.iter().any(|(_, _, mode)| mode.impostors && mode.many));
}
