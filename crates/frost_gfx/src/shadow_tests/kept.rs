//! Shadow squares kept from frame to frame (`kept.rs`): a still light's squares are drawn
//! once; a thing that moves redraws the squares it meets, where it was and where it is, each
//! cleared to far first while the map keeps its others; anything else draws as before.
use super::*;
use crate::ShadowFace;

/// A thing at `x`, half a unit ahead, posed by its joints when `skin` is not 0.
fn thing(x: f32, skin: u32) -> MeshDraw {
    MeshDraw {
        mesh: 0,
        rows: [[1., 0., 0., x], [0., 1., 0., 0.], [0., 0., 1., 0.5]],
        color: Color::rgb(0xffffff),
        material: 0,
        own: [0.; 4],
        look: MeshDraw::MODEL_S,
        emission: [0.; 4],
        tile: None,
        skin,
        dither: 0.,
        outline: MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
        impostors: false,
    }
}

/// A face of the atlas that sees from x - 1 to x + 1 (and y the same, z 0 to 1), in the
/// square at `at`.
fn face(x: f32, at: [u32; 2]) -> ShadowFace {
    let mut clip = [0.0; 16];
    (clip[0], clip[5], clip[10], clip[15], clip[12]) = (1.0, 1.0, 1.0, 1.0, -x);
    ShadowFace { shadow: Shadow { clip, lift: 0.01, bias: 0.0001 }, at, side: 512 }
}

/// The atlas's passes since the `from`th pass recorded: whether each cleared the map, its
/// square, and whether it cleared that square alone first.
fn atlas_passes(device: &Recorder, from: usize) -> Vec<(bool, [u32; 2], bool)> {
    device.recorded[from..]
        .iter()
        .filter(|pass| pass.name == "shadow.atlas")
        .map(|pass| {
            let at = pass.commands.iter().find_map(|command| match *command {
                Command::Viewport { at, .. } => Some(at),
                _ => None,
            });
            let far =
                pass.commands.iter().any(|command| matches!(command, Command::Draw { vertices: 3, .. }));
            (pass.depth.unwrap().1, at.unwrap(), far)
        })
        .collect()
}

/// Draws `batch` and answers the atlas's passes it drew.
fn draw(runner: &mut Runner, device: &mut Recorder, batch: &Batch<'_>) -> Vec<(bool, [u32; 2], bool)> {
    let from = device.recorded.len();
    runner.frame(device, &(), (64, 64), batch, &[], &[(false, false)]);
    atlas_passes(device, from)
}

#[test]
fn a_still_light_draws_its_squares_once_and_a_thing_that_moves_redraws_only_the_squares_it_meets() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let (a, b) = ([0, 0], [512, 0]);
    let at = |things: &[MeshDraw]| -> Vec<[f32; 4]> {
        things.iter().map(|t| [t.rows[0][3], 0., 0.5, 0.1]).collect()
    };
    let mut things = vec![thing(0.0, 0), thing(10.0, 0)];
    let mut bounds = at(&things);
    let mut batch = Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]);
    batch.view.faces[0] = Some(face(0.0, a));
    batch.view.faces[1] = Some(face(10.0, b));
    fn frame(
        runner: &mut Runner,
        device: &mut Recorder,
        batch: &Batch<'_>,
        things: &[MeshDraw],
        bounds: &[[f32; 4]],
    ) -> Vec<(bool, [u32; 2], bool)> {
        let ids = [(1, 0), (2, 0)];
        let batch = Batch { meshes: things, bounds, instance_ids: &ids[..things.len()], ..batch.clone() };
        draw(runner, device, &batch)
    }
    assert_eq!(
        frame(&mut runner, &mut device, &batch, &things, &bounds),
        [(true, a, false), (false, b, false)]
    );
    assert_eq!(frame(&mut runner, &mut device, &batch, &things, &bounds), [], "nothing moved: both kept");
    // The second thing moves within the second face: that square alone, cleared to far first.
    things[1] = thing(10.25, 0);
    bounds = at(&things);
    assert_eq!(frame(&mut runner, &mut device, &batch, &things, &bounds), [(false, b, true)]);
    assert_eq!(frame(&mut runner, &mut device, &batch, &things, &bounds), []);
    // It moves into the first face: both, where it was and where it is, so the map is cleared.
    things[1] = thing(0.5, 0);
    bounds = at(&things);
    assert_eq!(
        frame(&mut runner, &mut device, &batch, &things, &bounds),
        [(true, a, false), (false, b, false)]
    );
    // It goes: the first again, where it was.
    assert_eq!(frame(&mut runner, &mut device, &batch, &things[..1], &bounds[..1]), [(false, a, true)]);
    // The second light moves: its square alone.
    batch.view.faces[1] = Some(face(11.0, b));
    assert_eq!(frame(&mut runner, &mut device, &batch, &things[..1], &bounds[..1]), [(false, b, true)]);
    // Squares handed to the other light: both drawn, nothing kept from the swap.
    batch.view.faces[0] = Some(face(11.0, a));
    batch.view.faces[1] = Some(face(0.0, b));
    assert_eq!(
        frame(&mut runner, &mut device, &batch, &things[..1], &bounds[..1]),
        [(true, a, false), (false, b, false)]
    );
    // A frame that casts no shadow forgets: the next draws every square.
    let none = Batch { view: View3::default(), ..batch.clone() };
    assert_eq!(frame(&mut runner, &mut device, &none, &things[..1], &bounds[..1]), []);
    assert_eq!(
        frame(&mut runner, &mut device, &batch, &things[..1], &bounds[..1]),
        [(true, a, false), (false, b, false)]
    );
    // So does a mesh made or written over (`Gfx::mesh`, `Gfx::rewrite`).
    runner.forget_shadows();
    assert_eq!(
        frame(&mut runner, &mut device, &batch, &things[..1], &bounds[..1]),
        [(true, a, false), (false, b, false)]
    );
}

/// `batch` drawing `things`, each with a ball of 0.1 round where it stands.
fn with<'a>(batch: &Batch<'a>, things: &'a [MeshDraw], balls: &'a mut Vec<[f32; 4]>) -> Batch<'a> {
    const IDS: [(u32, u32); 2] = [(1, 0), (2, 0)];
    *balls = things.iter().map(|t| [t.rows[0][3], 0., 0.5, 0.1]).collect();
    Batch { meshes: things, bounds: balls, instance_ids: &IDS[..things.len()], ..batch.clone() }
}

/// A square not asked for in a frame is not looked at in it, but what moved in its view then
/// still moved: asked for again, it is drawn again, and so is a map left out of a frame.
#[test]
fn a_square_left_out_of_a_frame_while_a_thing_moved_in_its_view_is_drawn_again() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let (a, b) = ([0, 0], [512, 0]);
    let mut balls = Vec::new();
    let mut batch = Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]);
    batch.view.faces[0] = Some(face(0.0, a));
    batch.view.faces[1] = Some(face(10.0, b));
    let (still, moved) = ([thing(0.0, 0), thing(10.0, 0)], [thing(0.0, 0), thing(10.25, 0)]);
    assert_eq!(draw(&mut runner, &mut device, &with(&batch, &still, &mut balls)).len(), 2);
    // The second light is not shadowed this frame (another took its place in the ranking)
    // while the thing in its view moves; the first light's square is kept.
    let mut without = batch.clone();
    without.view.faces[1] = None;
    assert_eq!(draw(&mut runner, &mut device, &with(&without, &moved, &mut balls)), []);
    // Back, from the same place: its square no longer holds what it would draw.
    assert_eq!(draw(&mut runner, &mut device, &with(&batch, &moved, &mut balls)), [(false, b, true)]);

    // The sun's map likewise, left out of a frame in which the spot's is drawn.
    let mut sun = Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]);
    sun.view.shadow = Some(face(0.0, [0, 0]).shadow);
    sun.view.spot_shadow = Some(SpotShadow { light: 0, shadow: face(10.0, [0, 0]).shadow });
    let mut frame = |batch: &Batch<'_>| -> Vec<String> {
        let from = device.recorded.len();
        runner.frame(&mut device, &(), (64, 64), batch, &[], &[(false, false)]);
        let names = device.recorded[from..].iter().map(|pass| pass.name.clone());
        names.filter(|name| name.starts_with("shadow.")).collect()
    };
    let (one, nudged) = ([thing(0.0, 0)], [thing(0.25, 0)]);
    assert_eq!(frame(&with(&sun, &one, &mut balls)), ["shadow.sun", "shadow.spot"]);
    let mut spot_alone = sun.clone();
    spot_alone.view.shadow = None;
    assert_eq!(frame(&with(&spot_alone, &nudged, &mut balls)), Vec::<String>::new());
    assert_eq!(frame(&with(&sun, &nudged, &mut balls)), ["shadow.sun"]);
}

#[test]
fn a_posed_thing_redraws_its_square_when_the_joints_change_and_one_of_unknown_bounds_every_square() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let (a, b) = ([0, 0], [512, 0]);
    let things = [thing(0.0, 1), thing(10.0, 0)];
    let bounds = [[0.0, 0.0, 0.5, 0.1], [10.0, 0.0, 0.5, 0.1]];
    let ids = [(1, 0), (2, 0)];
    let joints = vec![[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
    let mut batch = Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]);
    batch.view.faces[0] = Some(face(0.0, a));
    batch.view.faces[1] = Some(face(10.0, b));
    let base = Batch { meshes: &things, bounds: &bounds, instance_ids: &ids, ..batch.clone() };
    let posed = Batch { joints: &joints, ..base.clone() };
    assert_eq!(draw(&mut runner, &mut device, &posed).len(), 2);
    assert_eq!(draw(&mut runner, &mut device, &posed), []);
    let mut bent = joints.clone();
    bent[0][3] = 0.1;
    let posed = Batch { joints: &bent, ..base.clone() };
    assert_eq!(draw(&mut runner, &mut device, &posed), [(false, a, true)], "the posed one's square alone");
    // A thing whose bounds are not known meets every square.
    let unknown = [[0.0, 0.0, 0.5, 0.1], [0.0, 0.0, 0.0, -1.0]];
    let moved = [things[0], thing(10.5, 0)];
    let batch =
        Batch { meshes: &moved, bounds: &unknown, instance_ids: &ids, joints: &bent, ..batch.clone() };
    assert_eq!(draw(&mut runner, &mut device, &batch), [(true, a, false), (false, b, false)]);
}

#[test]
fn the_suns_map_and_its_cascades_are_kept_while_nothing_moves_and_the_spots_map_too() {
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let things = [thing(0.0, 0)];
    let bounds = [[0.0, 0.0, 0.5, 0.1]];
    let mut batch = Batch {
        meshes: &things,
        bounds: &bounds,
        ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[])
    };
    let shadow = face(0.0, [0, 0]).shadow;
    batch.view.shadow = Some(shadow);
    batch.view.spot_shadow = Some(SpotShadow { light: 0, shadow });
    let shadows = |device: &Recorder, from: usize| {
        device.recorded[from..].iter().filter(|pass| pass.name.starts_with("shadow.")).count()
    };
    let mut from = device.recorded.len();
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert_eq!(shadows(&device, from), 2);
    from = device.recorded.len();
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    assert_eq!(shadows(&device, from), 0);
    // The camera moves the sun's map (its matrix): the sun's alone.
    batch.view.shadow = Some(face(0.5, [0, 0]).shadow);
    from = device.recorded.len();
    runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
    let names: Vec<_> = device.recorded[from..].iter().map(|pass| pass.name.as_str()).collect();
    assert!(names.contains(&"shadow.sun") && !names.contains(&"shadow.spot"), "{names:?}");
}

/// Which maps are drawn again as a thing in all their views comes, moves, goes, or begins or
/// stops casting follows from the maps it casts into, then and now ([`Batch::visibility`]):
/// none for what casts into none, however little is known of its bounds.
#[test]
fn a_thing_that_moves_has_only_the_maps_it_casts_into_drawn_again() {
    const PICTURE: u32 = 1 << 16;
    let mut device = Recorder::default();
    let mut runner = Runner::new(&mut device, Graph::implicit_3d().compile().unwrap()).unwrap();
    let mut batch = Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &[]);
    let all = face(0.0, [0, 0]);
    batch.view.shadow = Some(all.shadow);
    batch.view.spot_shadow = Some(SpotShadow { light: 0, shadow: all.shadow });
    batch.view.faces[0] = Some(all);
    // Whether the sun's map, the spot's and the atlas are drawn again in a frame of a still
    // caster and `other`, in its passes, its ball known (0.1 round it) or not (-1).
    let mut frame = |other: Option<(MeshDraw, u32, f32)>| -> [bool; 3] {
        let (mut things, mut balls, mut passes) =
            (vec![thing(0.0, 0)], vec![[0.0, 0.0, 0.5, 0.1]], vec![u32::MAX]);
        if let Some((draw, into, reach)) = other {
            things.push(draw);
            balls.push([draw.rows[0][3], 0.0, 0.5, reach]);
            passes.push(into);
        }
        let ids = &[(1, 0), (2, 0)][..things.len()];
        let batch = Batch {
            meshes: &things,
            bounds: &balls,
            visibility: &passes,
            instance_ids: ids,
            ..batch.clone()
        };
        let from = device.recorded.len();
        runner.frame(&mut device, &(), (64, 64), &batch, &[], &[(false, false)]);
        ["shadow.sun", "shadow.spot", "shadow.atlas"]
            .map(|map| device.recorded[from..].iter().any(|pass| pass.name == map))
    };
    let (none, every) = ([false; 3], [true; 3]);
    assert_eq!(frame(None), every, "the first frame draws each");

    // `Mesh.cast = false`, hair, grass and a kind that casts none; then light that is added
    // to what is behind it and a ground's tile no light sees, whatever passes they are given.
    let glow = |x: f32| MeshDraw { look: [0.0, 0.0, MeshDraw::ADD, 1.0], ..thing(x, 0) };
    let tile = |x: f32| {
        let at = (x * 10.0) as u32;
        let tile = crate::Tile { level: 0, at, seen: true, casts: false, place: [x; 4] };
        MeshDraw { tile: Some(tile), ..thing(x, 0) }
    };
    for reach in [0.1, -1.0] {
        for (x, step) in [(0.1, "comes"), (0.2, "moves"), (0.2, "stands")] {
            assert_eq!(frame(Some((thing(x, 0), PICTURE, reach))), none, "it {step}, its reach {reach}");
        }
        assert_eq!(frame(None), none, "it goes, its reach {reach}");
        for x in [0.1, 0.2] {
            assert_eq!(frame(Some((glow(x), u32::MAX, reach))), none, "a glow at {x}, its reach {reach}");
        }
        for x in [0.1, 0.2] {
            assert_eq!(frame(Some((tile(x), u32::MAX, reach))), none, "a tile at {x}, its reach {reach}");
        }
        assert_eq!(frame(None), none);
    }

    // What casts has each map it casts into drawn again: a thing every one, a level of a place
    // that one of the sun's cascades draws (`[lods] shadows`) the sun's alone, and so on.
    let ways = [
        (u32::MAX, every),
        (PICTURE | 1 << 17, [true, false, false]),
        (1 << 20, [true, false, false]),
        (PICTURE | 1 << 18, [false, true, false]),
        (PICTURE | 0xffff, [false, false, true]),
    ];
    for (into, again) in ways {
        let at = |x: f32, into: u32| Some((thing(x, 0), into, 0.1));
        assert_eq!(frame(at(0.1, into)), again, "{into:x} comes");
        assert_eq!(frame(at(0.1, into)), none, "{into:x} stands");
        assert_eq!(frame(at(0.2, into)), again, "{into:x} moves");
        assert_eq!(frame(at(0.2, PICTURE)), again, "{into:x} casts no more: once more without it");
        assert_eq!(frame(at(0.3, PICTURE)), none, "and moves");
        assert_eq!(frame(at(0.3, into)), again, "{into:x} casts again");
        assert_eq!(frame(None), again, "{into:x} goes");
    }
}
