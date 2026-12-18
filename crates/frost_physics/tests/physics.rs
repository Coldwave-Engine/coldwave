//! The simulation against a world, with no game around it.

mod lab;

use frost_core::{Queries, Value};
use lab::Lab;

#[test]
fn a_box_falls_onto_the_floor_and_comes_to_rest_on_it() {
    let mut lab = Lab::new();
    let floor = lab.wall((200.0, 8.0), (400.0, 16.0));
    let dropped = lab.crate_at((200.0, 200.0));
    lab.step(30);
    assert!(lab.get(dropped, "Body.vy") < -200.0, "it is falling: {}", lab.get(dropped, "Body.vy"));
    let events = lab.events_over(150);
    let y = lab.get(dropped, "Transform.y");
    assert!((y - 24.0).abs() < 0.5, "resting on the floor's top at 16, its centre is at 24: {y}");
    assert_eq!(lab.get(dropped, "Body.vy"), 0.0, "asleep");
    assert_eq!(lab.get(floor, "Transform.y"), 8.0, "a static collider is never written to");
    assert_eq!(events, [("contact_enter".to_owned(), floor, dropped)], "one event, the lower slot first");
    assert!(lab.physics.in_use());
}

#[test]
fn the_same_scene_run_twice_gives_the_same_checksum_at_every_step() {
    let build = || {
        let mut lab = Lab::new();
        lab.wall((200.0, 8.0), (400.0, 16.0));
        for row in 0..6 {
            for column in 0..5 {
                let lean = (row * 7 + column * 3) % 5;
                lab.crate_at((100.0 + column as f32 * 20.0 + lean as f32, 26.0 + row as f32 * 17.0));
            }
        }
        lab.spawn((60.0, 300.0), &["Collider", "Body"], &[("Collider.shape", Value::Str("circle".into()))]);
        lab
    };
    let (mut one, mut two) = (build(), build());
    let start = one.world.checksum();
    for _ in 0..240 {
        one.step(1);
        two.step(1);
        assert_eq!(one.world.checksum(), two.world.checksum());
    }
    assert_ne!(one.world.checksum(), start, "bodies moved, and the checksum saw it");
}

#[test]
fn a_body_that_turns_is_given_a_rotation_and_one_that_is_fixed_is_not() {
    let mut lab = Lab::new();
    lab.wall((200.0, 8.0), (400.0, 16.0));
    // Each hangs half off a ledge, so it tips.
    lab.wall((100.0, 40.0), (40.0, 48.0));
    lab.wall((300.0, 40.0), (40.0, 48.0));
    let free = lab.crate_at((124.0, 80.0));
    let fixed = lab.spawn((324.0, 80.0), &["Collider", "Body"], &[("Body.fixed", Value::Bool(true))]);
    lab.step(120);
    let rotation = lab.world.component("Rotation").unwrap();
    assert!(lab.world.has(free, rotation), "it tipped off the ledge");
    assert!(lab.get(free, "Rotation.angle").abs() > 20.0, "{}", lab.get(free, "Rotation.angle"));
    assert!(!lab.world.has(fixed, rotation));
}

#[test]
fn what_a_script_writes_moves_the_body_and_what_it_removes_is_gone() {
    let mut lab = Lab::new();
    lab.wall((200.0, 8.0), (400.0, 16.0));
    let pushed = lab.crate_at((100.0, 24.5));
    let lifted = lab.crate_at((300.0, 24.5));
    lab.step(60);
    lab.set(pushed, "Body.vx", Value::F32(200.0));
    lab.set(lifted, "Transform.y", Value::F32(150.0));
    lab.step(1);
    assert!(lab.get(pushed, "Transform.x") > 102.0, "a written velocity moves it");
    assert!(lab.get(lifted, "Transform.y") > 140.0, "a written place puts it there");
    lab.step(120);
    assert!((lab.get(lifted, "Transform.y") - 24.0).abs() < 0.5, "and it falls back");

    // Without its collider an entity has no body, and nothing moves it any more.
    let collider = lab.world.component("Collider").unwrap();
    lab.world.remove(lifted, collider);
    lab.set(lifted, "Transform.y", Value::F32(150.0));
    lab.step(30);
    assert_eq!(lab.get(lifted, "Transform.y"), 150.0);
    lab.world.despawn(pushed);
    lab.step(1);
}

#[test]
fn a_kinematic_body_moves_by_its_velocity_and_pushes_what_is_in_its_way() {
    let mut lab = Lab::new();
    lab.wall((200.0, 8.0), (400.0, 16.0));
    let fields = [("Body.kind", Value::Str("kinematic".into())), ("Body.vx", Value::F32(60.0))];
    let lift = lab.spawn((50.0, 24.0), &["Collider", "Body"], &fields);
    let load = lab.crate_at((80.0, 24.5));
    lab.step(60);
    assert!(
        (lab.get(lift, "Transform.x") - 110.0).abs() < 0.01,
        "one second at 60: {}",
        lab.get(lift, "Transform.x")
    );
    assert_eq!(lab.get(lift, "Transform.y"), 24.0, "gravity does not pull it");
    assert!(
        lab.get(load, "Transform.x") > 125.0,
        "the box was pushed ahead: {}",
        lab.get(load, "Transform.x")
    );
}

#[test]
fn a_sensor_reports_what_comes_in_and_what_leaves_and_stops_nothing() {
    let mut lab = Lab::new();
    lab.wall((200.0, 8.0), (400.0, 16.0));
    let zone = lab.spawn(
        (200.0, 60.0),
        &["Collider"],
        &[("Collider.sensor", Value::Bool(true)), ("Collider.w", Value::F32(40.0))],
    );
    let dropped = lab.crate_at((200.0, 120.0));
    let events = lab.events_over(180);
    let names: Vec<_> =
        events.iter().filter(|(_, a, _)| *a == zone).map(|(name, _, b)| (name.as_str(), *b)).collect();
    assert_eq!(names, [("sensor_enter", dropped), ("sensor_exit", dropped)], "{events:?}");
    assert!((lab.get(dropped, "Transform.y") - 24.0).abs() < 0.5, "it fell through the sensor to the floor");

    // A body that is removed while inside leaves.
    let inside = lab.spawn((200.0, 60.0), &["Collider", "Body"], &[("Body.gravity", Value::F32(0.0))]);
    let events = lab.events_over(2);
    assert_eq!(events, [("sensor_enter".to_owned(), zone, inside)]);
    lab.world.despawn(inside);
    assert_eq!(lab.events_over(2), [("sensor_exit".to_owned(), zone, inside)]);
}

#[test]
fn layers_decide_what_meets_what() {
    let mut lab = Lab::new();
    lab.wall((200.0, 8.0), (400.0, 16.0));
    // A shelf on layer 2. The first box meets every layer; the second only layer 1.
    let shelf = lab.spawn(
        (200.0, 100.0),
        &["Collider"],
        &[("Collider.w", Value::F32(200.0)), ("Collider.layer", Value::I32(2))],
    );
    let caught = lab.crate_at((150.0, 140.0));
    let passes = lab.spawn((250.0, 140.0), &["Collider", "Body"], &[("Collider.mask", Value::I32(1))]);
    lab.step(180);
    assert!((lab.get(caught, "Transform.y") - 116.0).abs() < 0.5, "{}", lab.get(caught, "Transform.y"));
    assert!((lab.get(passes, "Transform.y") - 24.0).abs() < 0.5, "{}", lab.get(passes, "Transform.y"));

    // Questions take a mask the same way.
    let down = |lab: &Lab, x: f32, mask: u32| {
        lab.physics.ray((x, 300.0), (x, 0.0), mask, None).map(|hit| hit.entity)
    };
    assert_eq!(down(&lab, 150.0, 0xffff), Some(caught));
    assert_eq!(down(&lab, 200.0, 0xffff), Some(shelf));
    assert_ne!(down(&lab, 200.0, 1), Some(shelf), "the shelf is not on layer 1");
    assert_eq!(down(&lab, 200.0, 0), None, "no layers, nothing seen");
}

#[test]
fn a_ray_says_where_it_met_what_and_an_overlap_lists_entities_in_slot_order() {
    let mut lab = Lab::new();
    let floor = lab.wall((200.0, 8.0), (400.0, 16.0));
    let near = lab.crate_at((100.0, 24.0));
    let far = lab.crate_at((140.0, 24.0));
    let sensor = lab.spawn((120.0, 24.0), &["Collider"], &[("Collider.sensor", Value::Bool(true))]);
    lab.physics.settle(&lab.world).unwrap();

    let hit = lab.physics.ray((0.0, 24.0), (200.0, 24.0), 0xffff, None).unwrap();
    assert_eq!(hit.entity, near);
    assert!((hit.x - 92.0).abs() < 0.01 && (hit.y - 24.0).abs() < 0.01, "{hit:?}");
    assert_eq!((hit.nx, hit.ny), (-1.0, 0.0));
    assert!((hit.fraction - 0.46).abs() < 0.001, "92 of 200: {}", hit.fraction);
    assert_eq!(lab.physics.ray((0.0, 200.0), (200.0, 200.0), 0xffff, None), None);
    assert_eq!(
        lab.physics.ray((5.0, 5.0), (5.0, 5.0), 0xffff, None),
        None,
        "a ray of no length meets nothing"
    );

    assert_eq!(
        lab.physics.overlap((120.0, 24.0), (60.0, 10.0), 0xffff, None),
        [near, far],
        "the sensor is not seen"
    );
    assert_eq!(lab.physics.overlap((120.0, 12.0), (300.0, 20.0), 0xffff, None), [floor, near, far]);
    assert!(lab.physics.overlap((120.0, 300.0), (60.0, 10.0), 0xffff, None).is_empty());
    let _ = sensor;

    // The handle a script host keeps answers the same.
    let asked = lab.physics.queries();
    assert_eq!(asked.ray((0.0, 24.0), (200.0, 24.0), 0xffff, None).map(|hit| hit.entity), Some(near));
}

#[test]
fn every_shape_can_be_made_and_drawn() {
    let mut lab = Lab::new();
    lab.wall((200.0, 8.0), (400.0, 16.0));
    let shape = |name: &str| ("Collider.shape", Value::Str(name.into()));
    lab.spawn((40.0, 60.0), &["Collider", "Body"], &[shape("circle")]);
    lab.spawn((80.0, 60.0), &["Collider", "Body"], &[shape("capsule"), ("Collider.h", Value::F32(32.0))]);
    lab.spawn((120.0, 60.0), &["Collider", "Body"], &[shape("capsule"), ("Collider.w", Value::F32(32.0))]);
    lab.spawn(
        (160.0, 60.0),
        &["Collider", "Body"],
        &[shape("polygon"), ("Collider.points", Value::Str("-10,-8 10,-8 0,12".into()))],
    );
    lab.physics.settle(&lab.world).unwrap();
    let shapes = lab.physics.shapes();
    let seen: Vec<_> = shapes.iter().map(|s| (s.body, s.points.len(), s.radius, s.closed)).collect();
    assert_eq!(
        seen,
        [
            ("static", 4, 0.0, true),
            ("dynamic", 1, 8.0, false),
            ("dynamic", 2, 8.0, false),
            ("dynamic", 2, 8.0, false),
            ("dynamic", 3, 0.0, true),
        ]
    );
    assert_eq!(shapes[0].points, [(0.0, 0.0), (400.0, 0.0), (400.0, 16.0), (0.0, 16.0)]);
    lab.step(120);
    for shape in lab.physics.shapes().iter().skip(1) {
        let lowest = shape.points.iter().map(|point| point.1).fold(f32::MAX, f32::min) - shape.radius;
        assert!((lowest - 16.0).abs() < 1.0, "resting on the floor: {shape:?}");
    }
    let contacts = lab.physics.contacts();
    assert!(contacts.len() >= 4, "{contacts:?}");
    assert!(
        contacts.iter().all(|contact| (contact.y - 16.0).abs() < 1.0),
        "all on the floor's top: {contacts:?}"
    );
}

#[test]
fn a_mistake_names_the_entity_and_leaves_the_rest_running() {
    let mut lab = Lab::new();
    lab.wall((200.0, 8.0), (400.0, 16.0));
    let fine = lab.crate_at((100.0, 100.0));
    let odd = lab.spawn((200.0, 100.0), &["Collider", "Body"], &[("Body.kind", Value::Str("floaty".into()))]);
    lab.world.name(odd, "balloon").unwrap();
    let error = lab.physics.step(&mut lab.world, 1.0 / 60.0).unwrap_err();
    assert_eq!((error.code(), error.entity.as_str()), ("E1101", "balloon"));
    assert!(
        error.to_string().contains("\"floaty\"") && error.to_string().contains("\"kinematic\""),
        "{error}"
    );
    assert!(lab.get(fine, "Body.vy") < 0.0, "the other box was stepped");
    assert_eq!(lab.get(odd, "Transform.y"), 100.0);

    let cases: [(&[(&str, Value)], &str); 6] = [
        (&[("Collider.shape", Value::Str("blob".into()))], "E1102"),
        (
            &[
                ("Collider.shape", Value::Str("polygon".into())),
                ("Collider.points", Value::Str("1,2 3".into())),
            ],
            "E1103",
        ),
        (
            &[
                ("Collider.shape", Value::Str("polygon".into())),
                ("Collider.points", Value::Str("0,0 1,1 2,2".into())),
            ],
            "E1103",
        ),
        (&[("Collider.w", Value::F32(0.0))], "E1104"),
        (&[("Collider.layer", Value::I32(0))], "E1105"),
        (&[("Collider.mask", Value::I32(70000))], "E1105"),
    ];
    for (fields, code) in cases {
        let mut lab = Lab::new();
        lab.spawn((0.0, 0.0), &["Collider", "Body"], fields);
        assert_eq!(lab.physics.settle(&lab.world).unwrap_err().code(), code, "{fields:?}");
        assert!(!lab.physics.in_use());
    }
    let mut lab = Lab::new();
    lab.spawn((0.0, 0.0), &["Collider", "Mover"], &[]);
    assert_eq!(lab.physics.settle(&lab.world).unwrap_err().code(), "E1106", "a mover that is a box");
    let mut lab = Lab::new();
    lab.spawn((0.0, 0.0), &["TileCollider"], &[]);
    assert_eq!(lab.physics.settle(&lab.world).unwrap_err().code(), "E1107", "tiles with no tilemap");
    let mut lab = Lab::new();
    lab.spawn((f32::NAN, 0.0), &["Collider"], &[]);
    assert_eq!(lab.physics.settle(&lab.world).unwrap_err().code(), "E1108");
}

#[test]
fn a_static_collider_that_is_moved_and_a_collider_that_is_changed_are_made_again() {
    let mut lab = Lab::new();
    let floor = lab.wall((200.0, 8.0), (400.0, 16.0));
    let dropped = lab.crate_at((200.0, 24.5));
    lab.step(60);
    // The floor goes away to the side: the crate falls.
    lab.set(floor, "Transform.x", Value::F32(900.0));
    lab.step(30);
    assert!(lab.get(dropped, "Transform.y") < 0.0, "{}", lab.get(dropped, "Transform.y"));
    // And comes back lower, as a wider and taller box.
    lab.set(floor, "Transform.x", Value::F32(200.0));
    lab.set(floor, "Transform.y", Value::F32(-300.0));
    lab.set(floor, "Collider.h", Value::F32(40.0));
    lab.set(dropped, "Collider.shape", Value::Str("circle".into()));
    lab.step(240);
    let y = lab.get(dropped, "Transform.y");
    assert!((y - -272.0).abs() < 0.5, "a ball of 16 resting on a top at -280: {y}");
}

#[test]
fn the_reference_s_table_is_the_components_this_crate_declares() {
    let world = Lab::new().world;
    let mut declared = Vec::new();
    for name in ["Body", "Collider", "TileCollider", "Mover", "Joint"] {
        let schema = world.schema(world.component(name).unwrap());
        // A line for what the component is, its field cell empty, then a line a field.
        declared.push(format!("`{name}` | | | "));
        for field in schema.fields() {
            let (kind, default) = match &field.default {
                Value::F32(number) => ("number", number.to_string()),
                Value::F64(number) => ("number", number.to_string()),
                Value::I32(number) => ("whole number", number.to_string()),
                Value::U32(number) => ("whole number", number.to_string()),
                Value::Bool(flag) => ("true or false", flag.to_string()),
                Value::Str(text) => ("text", format!("`\"{text}\"`")),
            };
            declared.push(format!("`{name}` | `{}` | {kind} | {default}", field.name));
        }
    }
    let cells = |line: &str| line.split('|').take(4).map(str::trim).collect::<Vec<_>>().join(" | ");
    let declared: Vec<String> = declared.iter().map(|line| cells(line)).collect();
    let table: Vec<String> = frost_physics::REFERENCE
        .lines()
        .filter(|line| {
            ["| `Body`", "| `Collider`", "| `TileCollider`", "| `Mover`", "| `Joint`"]
                .iter()
                .any(|start| line.starts_with(start))
        })
        .map(|line| cells(&line[1..]))
        .collect();
    assert_eq!(table, declared, "every field, with its type and default, in the order declared");
}

#[test]
fn a_box_that_is_moved_meets_what_a_ray_through_its_centre_misses() {
    let mut lab = Lab::new();
    let wall = lab.wall((200.0, 100.0), (16.0, 200.0));
    let step = lab.wall((120.0, 20.0), (16.0, 8.0));
    lab.step(1);
    // A box of 20 by 40 at 50, 40, moved 300 to the right: its lower edge meets the low
    // step, whose face is at 112, after 52 of the 300. A ray along its centre goes over.
    let met = lab.physics.cast((50.0, 40.0), (20.0, 40.0), (300.0, 0.0), 0xffff, None).unwrap();
    assert_eq!(met.entity, step);
    assert!((met.fraction - 52.0 / 300.0).abs() < 0.001 && (met.x - 112.0).abs() < 0.1, "{met:?}");
    assert_eq!((met.nx, met.ny), (-1.0, 0.0), "the face it met looks back at it");
    assert_eq!(lab.physics.ray((50.0, 40.0), (350.0, 40.0), 0xffff, None).unwrap().entity, wall);
    // Higher up it clears the step and meets the wall, whose face is at 192.
    let met = lab.physics.cast((50.0, 60.0), (20.0, 40.0), (300.0, 0.0), 0xffff, None).unwrap();
    assert!(met.entity == wall && (met.fraction - 132.0 / 300.0).abs() < 0.001, "{met:?}");
    // Nothing in the way, no move at all, and a mask that looks at no layer.
    assert_eq!(lab.physics.cast((50.0, 60.0), (20.0, 40.0), (-300.0, 0.0), 0xffff, None), None);
    assert_eq!(lab.physics.cast((50.0, 60.0), (20.0, 40.0), (0.0, 0.0), 0xffff, None), None);
    assert_eq!(lab.physics.cast((50.0, 60.0), (20.0, 40.0), (300.0, 0.0), 0, None), None);
    // Touching something where it starts is met at once.
    let met = lab.physics.cast((190.0, 100.0), (20.0, 20.0), (50.0, 0.0), 0xffff, None).unwrap();
    assert!(met.entity == wall && met.fraction == 0.0, "{met:?}");
}

#[test]
fn a_bullet_is_stopped_by_a_thin_moving_body_that_a_plain_one_flies_through() {
    let shot = |bullet: bool| {
        let mut lab = Lab::new();
        let floating = ("Body.gravity", Value::F32(0.0));
        // A plate 2 thick, free to move, and a pellet of 4 that covers 50 a step.
        let plate = [("Collider.w", Value::F32(2.0)), ("Collider.h", Value::F32(64.0)), floating.clone()];
        let plate = lab.spawn((200.0, 100.0), &["Collider", "Body"], &plate);
        let pellet = [
            ("Collider.shape", Value::Str("circle".into())),
            ("Collider.w", Value::F32(4.0)),
            ("Body.vx", Value::F32(3000.0)),
            ("Body.bullet", Value::Bool(bullet)),
            floating,
        ];
        let pellet = lab.spawn((20.0, 100.0), &["Collider", "Body"], &pellet);
        let events = lab.events_over(20);
        (lab.place(pellet).0, lab.get(plate, "Body.vx"), events.len())
    };
    let (x, pushed, events) = shot(false);
    assert!(x > 1000.0 && pushed == 0.0 && events == 0, "straight through: {x}, {pushed}, {events}");
    let (x, pushed, events) = shot(true);
    assert!(x < 600.0 && pushed > 10.0 && events >= 1, "it hit the plate: {x}, {pushed}, {events}");
}

#[test]
fn a_question_passes_over_the_entity_it_is_told_to_ignore() {
    let mut lab = Lab::new();
    let floor = lab.tiles((0.0, 0.0), "####################");
    let hero = lab.mover((100.0, 32.0));
    let other = lab.crate_at((140.0, 24.0));
    lab.step(1);
    let down = |ignore| lab.physics.ray((100.0, 32.0), (100.0, 0.0), 0xffff, ignore);
    // From inside the mover a ray meets the mover first, where it starts.
    let own = down(None).unwrap();
    assert_eq!((own.entity, own.fraction), (hero, 0.0));
    // Told to ignore it, it meets the floor under its feet, 16 of the 32 down.
    let under = down(Some(hero)).unwrap();
    assert_eq!(under.entity, floor);
    assert!((under.fraction - 0.5).abs() < 0.001 && (under.y - 16.0).abs() < 0.01, "{under:?}");
    assert_eq!(down(Some(other)).unwrap().entity, hero, "another entity ignored changes nothing");

    // A box the size of the mover, moved to the right from where the mover is.
    let along = |ignore| lab.physics.cast((100.0, 32.0), (16.0, 30.0), (100.0, 0.0), 0xffff, ignore);
    assert_eq!(along(None).unwrap().entity, hero);
    let met = along(Some(hero)).unwrap();
    assert_eq!(met.entity, other);
    assert!((met.x - 132.0).abs() < 0.1 && (met.fraction - 0.24).abs() < 0.01, "{met:?}");

    let around = |ignore| lab.physics.overlap((110.0, 30.0), (80.0, 40.0), 0xffff, ignore);
    assert_eq!(around(None), [floor, hero, other]);
    assert_eq!(around(Some(hero)), [floor, other]);
    // One of many shapes of one entity: a tilemap ignored is ignored whole.
    assert_eq!(around(Some(floor)), [hero, other]);
    assert_eq!(down(Some(floor)).unwrap().entity, hero);
    assert_eq!(lab.physics.ray((60.0, 32.0), (60.0, 0.0), 0xffff, Some(floor)), None);
    // An entity that is gone is not a reason to pass over the one that has its slot.
    lab.world.despawn(other);
    let later = lab.crate_at((140.0, 24.0));
    lab.step(1);
    assert_eq!(
        lab.physics.cast((100.0, 32.0), (16.0, 30.0), (100.0, 0.0), 0xffff, Some(hero)).unwrap().entity,
        later
    );
    assert_eq!(lab.physics.overlap((140.0, 24.0), (4.0, 4.0), 0xffff, Some(other)), [later]);
}

#[test]
fn a_sensor_reports_what_is_static_only_when_it_is_asked_to() {
    // The outside report's scene: a pad lying on a floor said the floor came in, in
    // its first step, on a box floor and on a tilemap alike.
    for tiles in [false, true] {
        let mut lab = Lab::new();
        let floor = match tiles {
            true => lab.tiles((0.0, 0.0), "####################"),
            false => lab.wall((240.0, 8.0), (480.0, 16.0)),
        };
        let pad = [
            ("Collider.sensor", Value::Bool(true)),
            ("Collider.w", Value::F32(20.0)),
            ("Collider.h", Value::F32(6.0)),
        ];
        let quiet = lab.spawn((100.0, 19.0), &["Collider"], &pad);
        let asks = lab.spawn((200.0, 19.0), &["Collider"], &pad);
        lab.set(asks, "Collider.senses", Value::Str("all".into()));
        // In each pad: a static block, a kinematic body, a mover and a dynamic body.
        let mut inside = Vec::new();
        for x in [100.0, 200.0] {
            let block = lab.wall((x - 6.0, 30.0), (4.0, 24.0));
            let lift =
                lab.spawn((x, 20.0), &["Collider", "Body"], &[("Body.kind", Value::Str("kinematic".into()))]);
            lab.set(lift, "Collider.w", Value::F32(4.0));
            let hero = lab.mover((x + 6.0, 32.0));
            lab.set(hero, "Collider.w", Value::F32(4.0));
            let body = lab.spawn((x + 9.4, 60.0), &["Collider", "Body"], &[("Collider.w", Value::F32(2.0))]);
            lab.set(body, "Body.fixed", Value::Bool(true));
            inside.push((block, lift, hero, body));
        }
        let events = lab.events_over(30);
        let entered = |sensor| {
            let mut who: Vec<_> = events
                .iter()
                .filter(|(name, a, _)| name == "sensor_enter" && *a == sensor)
                .map(|(_, _, b)| *b)
                .collect();
            who.sort_by_key(|entity| entity.index());
            who
        };
        let (block, lift, hero, body) = inside[0];
        assert_eq!(
            entered(quiet),
            [lift, hero, body],
            "tiles {tiles}: what moves, and not the floor or the block"
        );
        let _ = block;
        let (block, lift, hero, body) = inside[1];
        assert_eq!(entered(asks), [floor, block, lift, hero, body], "tiles {tiles}: asked for all");
        let left: Vec<_> = events.iter().filter(|(name, ..)| name == "sensor_exit").collect();
        assert!(left.is_empty(), "{left:?}");

        // A static thing taken away is told to the one that was told it came.
        lab.world.despawn(inside[0].0);
        lab.world.despawn(inside[1].0);
        assert_eq!(lab.events_over(2), [("sensor_exit".to_owned(), asks, inside[1].0)]);
    }
    let mut lab = Lab::new();
    let pad = lab.spawn((0.0, 0.0), &["Collider"], &[("Collider.senses", Value::Str("everything".into()))]);
    let error = lab.physics.step(&mut lab.world, 1.0 / 60.0).unwrap_err().to_string();
    assert!(
        error.starts_with("E1113") && error.contains("\"everything\"") && error.contains("\"moving\""),
        "{error}"
    );
    let _ = pad;
}

#[test]
fn a_paused_simulation_holds_everything_and_goes_on_from_where_it_was() {
    let scene = |lab: &mut Lab| {
        lab.wall((240.0, 8.0), (480.0, 16.0));
        let falling = lab.crate_at((100.0, 200.0));
        let lift = lab.spawn(
            (200.0, 100.0),
            &["Collider", "Body"],
            &[("Body.kind", Value::Str("kinematic".into()))],
        );
        lab.set(lift, "Body.vy", Value::F32(30.0));
        let hero = lab.mover((300.0, 100.0));
        lab.set(hero, "Mover.vy", Value::F32(-60.0));
        [falling, lift, hero]
    };
    let all = |lab: &Lab, things: &[frost_core::Entity; 3]| {
        things.map(|thing| (lab.place(thing), lab.get(things[0], "Body.vy").to_bits()))
    };
    let mut lab = Lab::new();
    let things = scene(&mut lab);
    lab.step(10);
    let before = all(&lab, &things);
    lab.world.set_state(frost_core::PHYSICS_PAUSED, frost_core::Data::Bool(true));
    // What a script makes and moves while it is held is taken in, and holds too.
    let made = lab.crate_at((400.0, 300.0));
    assert!(lab.events_over(30).is_empty(), "no event while it is held");
    assert_eq!(all(&lab, &things), before, "nothing moved in half a second");
    assert_eq!(lab.place(made), (400.0, 300.0));
    assert_eq!(lab.physics.overlap((400.0, 300.0), (4.0, 4.0), 0xffff, None), [made], "and it is known");
    lab.world.set_state(frost_core::PHYSICS_PAUSED, frost_core::Data::Bool(false));
    lab.step(10);
    assert!(lab.place(made).1 < 299.0, "let go, the new one falls");

    // Twenty steps with a pause in the middle end where twenty steps without end.
    let mut plain = Lab::new();
    let same = scene(&mut plain);
    plain.step(20);
    assert_eq!(all(&lab, &things), all(&plain, &same));
}

#[test]
fn a_polygon_with_a_dent_is_refused_and_a_convex_one_goes_either_way_round() {
    let polygon = |points: &str| {
        let mut lab = Lab::new();
        let fields = [
            ("Collider.shape", Value::Str("polygon".into())),
            ("Collider.points", Value::Str(points.into())),
        ];
        lab.spawn((0.0, 0.0), &["Collider", "Body"], &fields);
        lab.physics.settle(&lab.world).map_err(|error| error.to_string())
    };
    // The outside report's, which was taken silently and made its convex hull.
    let said = polygon("0,0 10,0 5,-5 5,10").unwrap_err();
    assert!(said.starts_with("E1103: ") && said.contains("it is not convex: at the corner 10,0"), "{said}");
    assert!(said.contains("made of convex pieces"), "{said}");
    // An L, and a star whose outline goes round twice with every turn the same way.
    assert!(polygon("0,0 20,0 20,10 10,10 10,20 0,20").unwrap_err().contains("at the corner 10,10"));
    assert!(polygon("0,10 6,-8 -10,3 10,3 -6,-8").unwrap_err().contains("it is not convex"));
    // Convex ones, round either way, with a corner on a side.
    for fine in ["0,0 10,0 10,10 0,10", "0,10 10,10 10,0 0,0", "0,0 5,0 10,0 10,10 0,10", "-10,-8 10,-8 0,12"]
    {
        assert_eq!(polygon(fine), Ok(()), "{fine}");
    }
}
