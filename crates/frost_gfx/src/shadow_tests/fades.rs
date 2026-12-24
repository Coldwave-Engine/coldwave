//! Which pipeline a run of meshes goes by, through the real runner: whole things by one that
//! neither blends nor throws a pixel away; and for as long as anything in the run fades, by
//! its twin that does both, made as the game loads.
use super::many::{drawn_with, lit_with};
use super::*;

const WHOLE: MeshDraw = MeshDraw {
    mesh: 0,
    rows: [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., -3.]],
    color: Color::rgb(0xffffff),
    material: 0,
    own: [0.; 4],
    look: MeshDraw::MODEL_S,
    emission: [0.; 4],
    tile: None,
    skin: 0,
    dither: 0.,
    outline: MeshDraw::NO_OUTLINE,
    uv: [0.0; 2],
    solid: false,
    impostors: false,
};

/// A distance pass asks no picture and no material of what is whole ([`Mode::bare`]): only a
/// part with a mask, a thing that fades and one that is see-through are drawn by the twin that
/// does. A game with none of them makes no twin, and one with a masked part none of its lit
/// pipelines through a door.
#[test]
fn a_distance_pass_asks_the_material_only_of_what_may_show_what_is_behind_it() {
    let graph = || Graph::implicit_3d().steadied(1.0).compile().unwrap();
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, graph()).unwrap();
    let mut asks = |draws: &[MeshDraw], paint: (bool, bool)| {
        let batch = Batch { meshes: draws, ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
        runner.frame(&mut device, &(), (64, 64), &batch, &[], &[paint]);
        let asked = drawn_with(&device, "taa_seen").iter().map(|mode| !mode.bare()).collect::<Vec<_>>();
        let door = |(_, kind, mode): &&(u32, PipelineKind, crate::raster::Mode)| {
            mode.dither && matches!(kind, PipelineKind::Meshes(..))
        };
        (asked, device.modes.iter().filter(door).count())
    };
    assert_eq!(asks(&[WHOLE; 3], (false, false)), (vec![false], 0));
    assert_eq!(asks(&[WHOLE; 3], (false, true)), (vec![true], 0), "a masked part");
    let see = MeshDraw { look: [-1., -1., MeshDraw::BLEND, 1.], ..WHOLE };
    assert_eq!(asks(&[see], (false, false)), (vec![true], 0), "a see-through thing");
    let (asked, doors) = asks(&[WHOLE, MeshDraw { dither: 0.9, ..WHOLE }], (false, false));
    assert!(asked == [true] && doors > 0, "a fading one");
    assert_eq!(asks(&[WHOLE; 3], (false, false)).0, [false], "and whole things as before");
}

/// A material that throws pixels away itself has them thrown away in the distance too.
#[test]
fn a_material_that_discards_is_asked_by_the_distance_pass() {
    let fragment = |wgsl: &str| crate::graph::MaterialSpec {
        name: "holes".into(),
        fragment: Some(crate::graph::Stage { file: "holes.wgsl".into(), wgsl: wgsl.into() }),
        ..Default::default()
    };
    for (wgsl, bare) in [("return color;", true), ("if uv.x < 0.5 { discard; } return color;", false)] {
        let mut graph = Graph::implicit_3d().steadied(1.0);
        graph.materials = vec![fragment(wgsl)];
        let mut device = Recorder::default();
        Runner::new(&mut device, graph.compile().unwrap()).unwrap();
        let of = |(_, kind, mode): &(u32, PipelineKind, crate::raster::Mode)| {
            matches!(kind, PipelineKind::Distance(_, _, 1)).then(|| mode.bare())
        };
        assert_eq!(device.modes.iter().filter_map(of).collect::<Vec<_>>(), [bare], "{wgsl}");
    }
}

#[test]
fn a_run_goes_by_the_twin_that_blends_only_while_a_thing_in_it_fades() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    runner.warm(&mut device, crate::Warm { doors: true, ..Default::default() });
    let made = device.modes.len();
    let whole = WHOLE;
    let mut blends = |draws: &[MeshDraw]| {
        let batch = Batch { meshes: draws, ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]) };
        runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
        assert_eq!(device.modes.len(), made, "no pipeline is made while it plays");
        lit_with(&device).iter().map(|mode| mode.blends()).collect::<Vec<_>>()
    };
    assert_eq!(blends(&[whole; 3]), [false]);
    let writes = MeshDraw::BLEND + MeshDraw::WRITES_DEPTH;
    for fading in [
        MeshDraw { dither: 0.9, ..whole },
        MeshDraw { look: [-1., -1., 0., 0.9], ..whole },
        MeshDraw { look: [-1., -1., writes, 1.], ..whole },
    ] {
        assert_eq!(blends(&[whole, fading, whole]), [true], "one run still: {fading:?}");
        assert_eq!(blends(&[whole; 3]), [false], "and back when it has faded");
    }
}
