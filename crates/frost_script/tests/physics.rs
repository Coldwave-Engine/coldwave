//! `physics.ray`, `physics.overlap` and the second entity of an event, against a
//! stand-in for the physics: the host only knows `frost_core::Queries`.

use std::cell::RefCell;
use std::rc::Rc;

use frost_core::{
    Data, Entity, InputFrame, InputMap, Mass, Queries, RayHit, Schema, Value, World, PHYSICS_PAUSED,
};
use frost_script::{ScriptError, ScriptHost};

/// Answers every question with the entities it was given, and keeps the questions.
struct Canned {
    entities: Vec<Entity>,
    asked: RefCell<Vec<String>>,
}

impl Queries for Canned {
    fn ray(&self, from: (f32, f32), to: (f32, f32), mask: u32, ignore: Option<Entity>) -> Option<RayHit> {
        let past = ignore.map_or(String::new(), |entity| format!(" past {}", entity.index()));
        self.asked.borrow_mut().push(format!("ray {from:?} {to:?} {mask}{past}"));
        let entity = *self.entities.first()?;
        (mask != 0).then_some(RayHit { entity, x: 3.0, y: 4.0, nx: -1.0, ny: 0.0, fraction: 0.25 })
    }

    fn cast(
        &self,
        centre: (f32, f32),
        size: (f32, f32),
        along: (f32, f32),
        mask: u32,
        ignore: Option<Entity>,
    ) -> Option<RayHit> {
        let past = ignore.map_or(String::new(), |entity| format!(" past {}", entity.index()));
        self.asked.borrow_mut().push(format!("cast {centre:?} {size:?} {along:?} {mask}{past}"));
        let entity = *self.entities.get(1)?;
        Some(RayHit { entity, x: 1.0, y: 2.0, nx: 0.0, ny: 1.0, fraction: 0.5 })
    }

    fn overlap(
        &self,
        centre: (f32, f32),
        size: (f32, f32),
        mask: u32,
        ignore: Option<Entity>,
    ) -> Vec<Entity> {
        let past = ignore.map_or(String::new(), |entity| format!(" past {}", entity.index()));
        self.asked.borrow_mut().push(format!("overlap {centre:?} {size:?} {mask}{past}"));
        self.entities.clone()
    }

    fn ground(&self, mover: Entity) -> Option<Entity> {
        (self.entities.first() == Some(&mover)).then(|| self.entities[2])
    }

    fn mass(&self, entity: Entity) -> Option<Mass> {
        (self.entities.get(1) == Some(&entity)).then_some(Mass { mass: 2.0, turning: 50.0, x: 10.0, y: 20.0 })
    }
}

fn world() -> (World, Vec<Entity>) {
    let mut world = World::new();
    let probe = world.declare(Schema::new("Probe").field("n", Value::F32(0.0))).unwrap();
    let entities: Vec<Entity> = (0..3).map(|_| world.spawn()).collect();
    for entity in &entities {
        world.insert(*entity, probe).unwrap();
    }
    (world, entities)
}

fn step(host: &mut ScriptHost, world: &mut World) -> Result<(), ScriptError> {
    let map = InputMap::new();
    host.step(world, &InputFrame::new(1, &map), &map, 0.5)
}

fn probe(world: &World, entity: Entity) -> f32 {
    match world.get(entity, world.component("Probe").unwrap(), "n") {
        Ok(Value::F32(n)) => n,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_ray_and_an_overlap_hand_back_entities_a_script_can_use() {
    let (mut world, entities) = world();
    let canned = Rc::new(Canned { entities: entities.clone(), asked: RefCell::new(Vec::new()) });
    let mut host = ScriptHost::new();
    host.set_queries(canned.clone());
    let script = r#"
        function step()
            local hit = physics.linecast(0, 1, 12, 1)
            set(hit.entity, "Probe", "n", hit.x + hit.y + hit.nx + hit.ny + hit.fraction)
            assert(physics.linecast(0, 1, 12, 1, 0) == nil)
            local met = physics.cast(1, 2, 3, 4, 5, -6, 2)
            set(met.entity, "Probe", "n", met.x + met.y + met.ny + met.fraction)
            local found = physics.overlap(5, 6, 7, 8, 0b101)
            set(found[#found], "Probe", "n", #found)
            physics.linecast(0, 1, 12, 1, nil, found[2])
            physics.cast(1, 2, 3, 4, 5, -6, 2, found[3])
            physics.overlap(5, 6, 7, 8, nil, found[1])
        end
    "#;
    host.load("test", script).unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(probe(&world, entities[0]), 6.25);
    assert_eq!(probe(&world, entities[1]), 4.5);
    assert_eq!(probe(&world, entities[2]), 3.0);
    assert_eq!(
        *canned.asked.borrow(),
        [
            "ray (0.0, 1.0) (12.0, 1.0) 65535",
            "ray (0.0, 1.0) (12.0, 1.0) 0",
            "cast (1.0, 2.0) (3.0, 4.0) (5.0, -6.0) 2",
            "overlap (5.0, 6.0) (7.0, 8.0) 5",
            "ray (0.0, 1.0) (12.0, 1.0) 65535 past 1",
            "cast (1.0, 2.0) (3.0, 4.0) (5.0, -6.0) 2 past 2",
            "overlap (5.0, 6.0) (7.0, 8.0) 65535 past 0"
        ]
    );

    // What was removed since the physics last looked is not handed out.
    world.despawn(entities[0]);
    world.despawn(entities[2]);
    host.reload(
        "test",
        r#"function step()
            assert(physics.linecast(0, 0, 1, 1) == nil)
            local found = physics.overlap(0, 0, 1, 1)
            set(found[1], "Probe", "n", 10 + #found)
        end"#,
    )
    .unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(probe(&world, entities[1]), 11.0);
}

#[test]
fn a_push_changes_the_body_s_own_fields_by_its_mass_and_ground_and_mass_are_told() {
    let (mut world, entities) = world();
    let fields = Schema::new("Body")
        .field("vx", Value::F32(0.0))
        .field("vy", Value::F32(0.0))
        .field("spin", Value::F32(0.0));
    let body = world.declare(fields).unwrap();
    world.insert(entities[1], body).unwrap();
    let mut host = ScriptHost::new();
    host.set_queries(Rc::new(Canned { entities: entities.clone(), asked: RefCell::new(Vec::new()) }));
    // The stand-in: the first entity stands on the third, and the second has a mass of
    // 2, turns as 50, and has its centre at 10, 20. A step here is half a second.
    let script = r#"
        function step()
            local all = physics.overlap(0, 0, 1, 1)
            local a, b, c = all[1], all[2], all[3]
            assert(physics.ground(a) == c and physics.ground(b) == nil)
            assert(physics.mass(b) == 2 and physics.mass(a) == nil)
            assert(physics.impulse(b, 4, -2) == true)
            assert(physics.impulse(b, 0, 10, 15, 20) == true)
            assert(physics.force(b, 8, 0) == true)
            assert(physics.impulse(a, 1, 1) == false)
        end
    "#;
    host.load("test", script).unwrap();
    step(&mut host, &mut world).unwrap();
    let read = |field: &str| match world.get(entities[1], body, field) {
        Ok(Value::F32(n)) => n,
        other => panic!("{other:?}"),
    };
    // 4 / 2 from the impulse and 8 * 0.5 / 2 from the force; -2 / 2 and 10 / 2; and the
    // push 5 to the right of the centre turns it by 5 * 10 / 50, one radian a second.
    assert_eq!((read("vx"), read("vy")), (4.0, 4.0));
    assert!((read("spin") - 57.29578).abs() < 1e-4, "{}", read("spin"));
}

#[test]
fn a_pause_is_kept_in_the_world_and_only_once_a_script_has_paused() {
    let (mut world, _) = world();
    let mut host = ScriptHost::new();
    host.load("test", "function step() physics.pause(false) assert(not physics.paused()) end").unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.state(PHYSICS_PAUSED), None, "a game that never paused keeps nothing");
    host.reload("test", "function step() physics.pause(true) assert(physics.paused()) end").unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.state(PHYSICS_PAUSED), Some(&Data::Bool(true)));
    host.reload("test", "function step() physics.pause(false) assert(not physics.paused()) end").unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.state(PHYSICS_PAUSED), Some(&Data::Bool(false)));
    host.reload("test", "function step() physics.pause(1) end").unwrap();
    let error = step(&mut host, &mut world).unwrap_err().to_string();
    assert!(error.contains("`physics.pause` needs true or false"), "{error}");
}

#[test]
fn a_wrong_argument_and_a_game_without_physics_are_said_plainly() {
    let said = |script: &str, with: bool| {
        let (mut world, entities) = world();
        let mut host = ScriptHost::new();
        if with {
            host.set_queries(Rc::new(Canned { entities, asked: RefCell::new(Vec::new()) }));
        }
        host.load("test", &format!("function step() {script} end")).unwrap();
        step(&mut host, &mut world).unwrap_err().to_string()
    };
    let error = said("physics.linecast(0, 0, 1, 1, nil, \"hero\")", true);
    assert!(error.contains("`physics.linecast` needs the entity to ignore to be an entity"), "{error}");
    let error = said("physics.impulse(nil, 1, 1)", true);
    assert!(error.contains("`physics.impulse` needs an entity first"), "{error}");
    let error = said("physics.force(physics.overlap(0, 0, 1, 1)[2], 1)", true);
    assert!(error.contains("`physics.force` needs y to be a number"), "{error}");
    let error = said("physics.ground(1)", false);
    assert!(error.contains("no longer exists"), "{error}");
    let error = said("physics.wheels(physics.overlap(0, 0, 1, 1)[1])", true);
    assert!(error.contains("`physics.wheels` is a 3D game's") && error.contains("kind \"wheel\""), "{error}");
    let error = said("physics.linecast(0, 0, 1)", true);
    assert!(error.contains("`physics.linecast` needs y2 to be a number"), "{error}");
    let error = said("physics.overlap(0, 0, 1, 0/0)", true);
    assert!(error.contains("`physics.overlap` needs h to be a number"), "{error}");
    let error = said("physics.cast(0, 0, 1, 1, 5)", true);
    assert!(error.contains("`physics.cast` needs dy to be a number"), "{error}");
    let error = said("physics.linecast(0, 0, 1, 1, 70000)", true);
    assert!(error.contains("mask to be a whole number from 0 to 65535"), "{error}");
    let error = said("physics.overlap(0, 0, 1, 1, \"walls\")", true);
    assert!(error.contains("layer 3 being 4"), "{error}");
    let error = said("physics.linecast(0, 0, 1, 1)", false);
    assert!(
        error.contains("`physics.linecast` needs physics, and this game has none")
            && error.contains("Add `[physics]`"),
        "{error}"
    );
}

#[test]
fn an_event_between_two_entities_gives_a_script_both() {
    let (mut world, entities) = world();
    let contact = world.declare_event("contact_enter");
    world.send_between(contact, entities[1], entities[2]);
    let mut host = ScriptHost::new();
    let script = r#"
        function step()
            for _, event in events("contact_enter") do
                set(event.entity, "Probe", "n", 1)
                set(event.other, "Probe", "n", 2)
            end
        end
    "#;
    host.load("test", script).unwrap();
    step(&mut host, &mut world).unwrap();
    assert_eq!((probe(&world, entities[1]), probe(&world, entities[2])), (1.0, 2.0));
}
