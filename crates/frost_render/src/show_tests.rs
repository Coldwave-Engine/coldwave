//! What each player of one world is shown (`For`, [`Renderer::show`]), without a device.

use frost_core::{for_schema, Entity, PlayerId, Space, Value, World};
use frost_gfx::{Camera, MeshData};

use crate::Renderer;

const VIEW: Camera = Camera { left: 0.0, right: 320.0, bottom: 0.0, top: 180.0 };

type Fields<'a> = &'a [(&'a str, Value)];

/// A thing called `name` with `parts`.
fn put(world: &mut World, name: &str, parts: &[(&str, Fields)]) -> Entity {
    let thing = world.spawn();
    world.name(thing, name).unwrap();
    for (part, fields) in parts {
        give(world, thing, part, fields);
    }
    thing
}

fn give(world: &mut World, thing: Entity, part: &str, fields: Fields) {
    let part = world.component(part).unwrap();
    if !world.has(thing, part) {
        world.insert(thing, part).unwrap();
    }
    for (field, value) in fields {
        world.set(thing, part, field, value.clone()).unwrap();
    }
}

fn at<'a>(x: f32, y: f32) -> [(&'a str, Value); 2] {
    [("x", Value::F32(x)), ("y", Value::F32(y))]
}

fn of<'a>(player: i32) -> [(&'a str, Value); 1] {
    [("player", Value::I32(player))]
}

fn not_of<'a>(player: i32) -> [(&'a str, Value); 1] {
    [("except", Value::I32(player))]
}

#[test]
fn a_2d_picture_is_through_its_player_s_camera_and_a_batch_kept_for_one_is_not_another_s() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    world.declare(for_schema()).unwrap();
    let blue = |n: i32| [("w", Value::F32(4.0)), ("h", Value::F32(4.0)), ("color", Value::I32(n))];
    put(&mut world, "eye-0", &[("Transform", &at(100.0, 90.0)), ("Camera", &[]), ("For", &of(0))]);
    put(&mut world, "eye-1", &[("Transform", &at(200.0, 50.0)), ("Camera", &[]), ("For", &of(1))]);
    put(&mut world, "rock", &[("Transform", &at(150.0, 90.0)), ("Rect", &blue(1))]);
    let mark = put(&mut world, "mark", &[("Transform", &at(150.0, 90.0)), ("Rect", &blue(2))]);
    give(&mut world, mark, "For", &of(0));
    let body = put(&mut world, "body", &[("Transform", &at(150.0, 90.0)), ("Rect", &blue(3))]);
    give(&mut world, body, "For", &not_of(0));
    let mut shown = |world: &World, player| {
        r.show(PlayerId(player));
        r.batch(world, VIEW);
        r.quads.iter().map(|quad| (quad.x, quad.y, quad.color.b)).collect::<Vec<_>>()
    };
    // The middle of the frame is 160, 90.
    let (zero, one) = ([(210.0, 90.0, 1), (210.0, 90.0, 2)], [(110.0, 130.0, 1), (110.0, 130.0, 3)]);
    assert_eq!((shown(&world, 0), shown(&world, 1)), (zero.to_vec(), one.to_vec()));
    // Nothing of the world moved: what was kept for one player is not drawn for the other.
    assert_eq!((shown(&world, 0), shown(&world, 1)), (zero.to_vec(), one.to_vec()));
    // One nobody made a camera for sees the world as the frame, as in a game with none.
    assert_eq!(shown(&world, 2), [(150.0, 90.0, 1), (150.0, 90.0, 3)]);
    // Given to the other player, it is theirs from the next picture on.
    give(&mut world, mark, "For", &of(1));
    assert_eq!(shown(&world, 0), [zero[0]]);
    assert_eq!(shown(&world, 1), [(110.0, 130.0, 1), (110.0, 130.0, 2), (110.0, 130.0, 3)]);
}

#[test]
fn a_3d_picture_is_its_player_s_eye_bodies_lights_fog_and_view_model() {
    let mut world = World::new();
    world.declare(Space::Three.transform()).unwrap();
    let mut r = Renderer::in_space(&mut world, false, Space::Three).unwrap();
    world.declare(frost_core::parent_schema()).unwrap();
    world.declare(for_schema()).unwrap();
    let corners = vec![[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    r.set_mesh("box.glb", MeshData { positions: corners, indices: vec![0, 1, 2], ..MeshData::default() });
    let mesh: Fields = &[("file", Value::Str("box.glb".into()))];
    let under = |name: &str| [("of", Value::Str(name.into()))];
    let kind = |kind: &str| [("kind", Value::Str(kind.into())), ("energy", Value::F32(1.0))];
    let mut bodies = Vec::new();
    for player in 0..2 {
        let x = player as f32 * 10.0;
        let (body, eye, hands) =
            (format!("body-{player}"), format!("eye-{player}"), format!("hands-{player}"));
        let not = not_of(player);
        bodies.push(put(&mut world, &body, &[("Transform", &at(x, 0.0)), ("Mesh", mesh), ("For", &not)]));
        // The eye is under a body its player does not see, and is theirs by its own `For`.
        put(
            &mut world,
            &eye,
            &[("Transform", &at(0.0, 2.0)), ("Camera", &[]), ("Parent", &under(&body)), ("For", &of(player))],
        );
        let fov = [("fov", Value::F32(40.0 + x))];
        put(&mut world, &hands, &[("Transform", &[]), ("Parent", &under(&eye)), ("ViewModel", &fov)]);
        let gun = format!("gun-{player}");
        bodies.push(put(&mut world, &gun, &[("Transform", &[]), ("Parent", &under(&hands)), ("Mesh", mesh)]));
    }
    let lamp = put(&mut world, "lamp", &[("Transform", &[]), ("Light", &kind("point")), ("For", &of(0))]);
    put(&mut world, "glow", &[("Light", &kind("ambient")), ("For", &of(1))]);
    put(&mut world, "mist", &[("Fog", &[("density", Value::F32(0.1))])]);
    put(&mut world, "smoke", &[("Fog", &[("density", Value::F32(0.5))]), ("For", &of(1))]);
    assert_eq!(r.check_view_models(&world), Ok(()));

    let before = world.checksum();
    let mut shown = |world: &World, player| {
        r.show(PlayerId(player));
        let view = r.frame_view(world, VIEW).unwrap();
        assert_eq!(r.frame_lighting(world, VIEW).unwrap().eye, view.eye);
        let drawn: Vec<bool> = bodies.iter().map(|body| r.mesh_instance(*body, 0).is_some()).collect();
        let held = r.view_model.draws.len();
        let fog = view.fog.map(|fog| fog[3]);
        (view.eye, drawn, (view.count, view.ambient != [0.0; 3], fog), held, view.held.unwrap()[5])
    };
    let one_over_tan = |fov: f64| (1.0 / (fov / 2.0).to_radians().tan()) as f32;
    // In the order made: body-0, gun-0, body-1, gun-1.
    for _ in 0..2 {
        let (eye, drawn, lit, held, lens) = shown(&world, 0);
        assert_eq!((eye, drawn), ([0.0, 2.0, 0.0], vec![false, true, true, false]));
        assert_eq!((lit, held), ((1, false, Some(0.1)), 1), "the lamp is player 0's, the mist everyone's");
        assert!((lens - one_over_tan(40.0)).abs() < 1e-6, "{lens}");
        let (eye, drawn, lit, held, lens) = shown(&world, 1);
        assert_eq!((eye, drawn), ([10.0, 2.0, 0.0], vec![true, false, false, true]));
        assert_eq!((lit, held), ((0, true, Some(0.5)), 1), "their own smoke in place of the mist");
        assert!((lens - one_over_tan(50.0)).abs() < 1e-6, "{lens}");
    }
    assert_eq!(world.checksum(), before, "being looked at moves no checksum");
    // A write of `For` alone is a new picture of the thing and of what is under it.
    give(&mut world, bodies[0], "For", &not_of(-1));
    give(&mut world, lamp, "For", &of(1));
    assert_eq!(shown(&world, 0).1, [true, true, true, false]);
    assert_eq!(shown(&world, 0).2, (0, false, Some(0.1)));
    assert_eq!(shown(&world, 1).2, (1, true, Some(0.5)));

    // Two that one player is shown are still refused, and the fix is said.
    let hands = world.named("hands-1").unwrap();
    give(&mut world, hands, "For", &of(0));
    assert_eq!(shown(&world, 0).1, [true; 4], "the gun in them is player 0's with them");
    let refused = r.check_view_models(&world).unwrap_err();
    assert!(refused.contains("`hands-0.ViewModel` and `hands-1.ViewModel`"), "{refused}");
    assert!(refused.contains("give each the `For` of its player"), "{refused}");
}
