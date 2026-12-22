use super::*;
use crate::{pose, pose_schema, ComponentId, Space};

const DT: f32 = 1.0 / 60.0;

/// A knight's acts: it moves (a blend by its speed), jumps on `jump` and lands when the
/// jump is done and it is on the ground, and falls down from any state when it has no hp.
fn knight() -> Acts {
    let go = |to: &str, when: &[&str], fade: f32| Go {
        to: to.into(),
        when: when.iter().map(|w| When::parse(w).unwrap()).collect(),
        fade,
    };
    let state = |name: &str, clip: &str, send: &str, gos: Vec<Go>| State {
        name: name.into(),
        clip: clip.into(),
        speed: 1.0,
        send: send.into(),
        go: gos,
    };
    Acts {
        name: "knight".into(),
        start: "stand".into(),
        states: vec![
            state(
                "stand",
                "idle",
                "",
                vec![go("move", &["Hero.speed > 0.5"], 0.2), go("jump", &["on jump"], 0.1)],
            ),
            state(
                "move",
                "walk",
                "",
                vec![go("stand", &["Hero.speed <= 0.5"], 0.2), go("jump", &["on jump"], 0.1)],
            ),
            state("jump", "jump", "jumped", vec![go("stand", &["done", "Hero.grounded"], 0.25)]),
            state("down", "death", "", vec![]),
        ],
        any: vec![go("down", &["Hero.hp <= 0"], 0.1)],
    }
}

fn said() -> Vec<PoseEvents> {
    let clip =
        |clip: &str, seconds| PoseEvents { clip: clip.into(), seconds, looped: true, ..Default::default() };
    vec![clip("idle", 2.0), clip("walk", 1.0), clip("jump", 0.5)]
}

struct Knight {
    world: World,
    thing: Entity,
    hero: ComponentId,
    pose: ComponentId,
    acts: ComponentId,
}

fn world() -> Knight {
    let mut world = World::new();
    world.declare(Space::Three.transform()).unwrap();
    let pose = world.declare(pose_schema()).unwrap();
    let acts = world.declare(acts_schema()).unwrap();
    world.declare(crate::layer_schema()).unwrap();
    let hero = world
        .declare(
            Schema::new("Hero")
                .field("speed", Value::F32(0.0))
                .field("grounded", Value::Bool(true))
                .field("hp", Value::F32(3.0)),
        )
        .unwrap();
    let thing = world.spawn();
    world.name(thing, "knight").unwrap();
    for component in [pose, acts, hero] {
        world.insert(thing, component).unwrap();
    }
    world.set(thing, acts, "name", Value::Str("knight".into())).unwrap();
    Knight { world, thing, hero, pose, acts }
}

impl Knight {
    fn step(&mut self) {
        self.world.clear_events();
        act(&mut self.world, DT, &[knight()], (&said(), &[]), &[]).unwrap();
        pose(&mut self.world, DT, &said(), &[]);
    }
    fn get(&self, component: ComponentId, field: &str) -> Value {
        self.world.get(self.thing, component, field).unwrap()
    }
    fn text(&self, component: ComponentId, field: &str) -> String {
        match self.get(component, field) {
            Value::Str(text) => text,
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_thing_starts_in_its_first_state_and_goes_where_its_fields_say_with_a_fade() {
    let mut k = world();
    k.step();
    assert_eq!((k.text(k.acts, "state"), k.text(k.pose, "clip")), ("stand".into(), "idle".into()));
    assert_eq!(k.get(k.pose, "blend"), Value::F32(1.0), "the start is at once");
    for _ in 0..30 {
        k.step();
    }
    k.world.set(k.thing, k.hero, "speed", Value::F32(1.0)).unwrap();
    k.step();
    assert_eq!((k.text(k.acts, "state"), k.text(k.pose, "clip")), ("move".into(), "walk".into()));
    assert_eq!(k.text(k.pose, "from"), "idle", "faded from the idle");
    let Value::F32(blend) = k.get(k.pose, "blend") else { panic!() };
    assert!((blend - DT / 0.2).abs() < 1e-6, "the fade began as it was entered and went one step: {blend}");
    let Value::F32(time) = k.get(k.pose, "time") else { panic!() };
    assert!((time - DT).abs() < 1e-7, "from the walk's start: {time}");
    let Value::F32(from) = k.get(k.pose, "from_time") else { panic!() };
    assert!((from - 32.0 * DT).abs() < 1e-5, "the idle goes on under the fade: {from}");
    for _ in 0..20 {
        k.step();
    }
    assert_eq!((k.text(k.pose, "from"), k.get(k.pose, "blend")), (String::new(), Value::F32(1.0)));
    let Value::F32(since) = k.get(k.acts, "since") else { panic!() };
    assert!((since - 20.0 * DT).abs() < 1e-5, "{since}");
}

#[test]
fn an_event_about_the_thing_is_a_trigger_heard_once_and_done_waits_for_the_clip_to_end() {
    let mut k = world();
    k.step();
    let jump = k.world.declare_event("jump");
    k.world.clear_events();
    k.world.send(jump, Some(k.thing), None);
    act(&mut k.world, DT, &[knight()], (&said(), &[]), &[]).unwrap();
    assert_eq!(k.text(k.acts, "state"), "jump");
    let jumped =
        k.world.events().iter().any(|e| k.world.event_name(e.id) == "jumped" && e.entity == Some(k.thing));
    assert!(jumped, "entering the jump sends its event about the thing");
    pose(&mut k.world, DT, &said(), &[]);
    // In the air: done is not enough.
    k.world.set(k.thing, k.hero, "grounded", Value::Bool(false)).unwrap();
    for _ in 0..40 {
        k.step();
    }
    assert_eq!(k.text(k.acts, "state"), "jump", "the jump is done but the knight is in the air");
    k.world.set(k.thing, k.hero, "grounded", Value::Bool(true)).unwrap();
    k.step();
    assert_eq!(k.text(k.acts, "state"), "stand");
    // Half a second of jump at 60 steps a second: landed when the clip's time reached it.
    let mut k = world();
    k.step();
    let jump = k.world.declare_event("jump");
    k.world.send(jump, Some(k.thing), None);
    act(&mut k.world, DT, &[knight()], (&said(), &[]), &[]).unwrap();
    pose(&mut k.world, DT, &said(), &[]);
    let mut steps = 1;
    while k.text(k.acts, "state") == "jump" {
        k.step();
        steps += 1;
        assert!(steps < 100);
    }
    assert!((31..=32).contains(&steps), "done once the jump's time reached its half second: {steps}");
}

#[test]
fn a_transition_from_any_state_comes_first_and_a_script_s_state_is_gone_to_at_once() {
    let mut k = world();
    k.step();
    k.world.set(k.thing, k.hero, "speed", Value::F32(2.0)).unwrap();
    k.world.set(k.thing, k.hero, "hp", Value::F32(0.0)).unwrap();
    k.step();
    assert_eq!(k.text(k.acts, "state"), "down", "the any-state transition is tried first");
    k.step();
    assert_eq!(k.text(k.acts, "state"), "down", "and never to the state it is in");
    k.world.set(k.thing, k.hero, "hp", Value::F32(3.0)).unwrap();
    k.world.set(k.thing, k.acts, "state", Value::Str("move".into())).unwrap();
    k.step();
    assert_eq!((k.text(k.acts, "state"), k.text(k.pose, "clip")), ("move".into(), "walk".into()));
    assert_eq!(k.get(k.pose, "blend"), Value::F32(1.0), "a script's change is at once");
    k.world.set(k.thing, k.acts, "state", Value::Str("swim".into())).unwrap();
    let error = act(&mut k.world, DT, &[knight()], (&said(), &[]), &[]).unwrap_err();
    assert!(error.starts_with("E0606") && error.contains("swim"), "{error}");
    k.world.set(k.thing, k.acts, "name", Value::Str("wizard".into())).unwrap();
    let error = act(&mut k.world, DT, &[knight()], (&said(), &[]), &[]).unwrap_err();
    assert!(error.contains("[acts.wizard]"), "{error}");
}

#[test]
fn a_run_of_acts_is_the_same_world_every_time_and_from_a_snapshot() {
    let run = |snapshot_at: Option<usize>| {
        let mut k = world();
        let jump = k.world.declare_event("jump");
        let mut kept = None;
        for step in 0..240 {
            if Some(step) == snapshot_at {
                kept = Some(k.world.clone());
            }
            k.world.clear_events();
            let speed = (step as f32 * 0.05).sin().abs() * 2.0;
            k.world.set(k.thing, k.hero, "speed", Value::F32(speed)).unwrap();
            if step % 70 == 35 {
                k.world.send(jump, Some(k.thing), None);
            }
            act(&mut k.world, DT, &[knight()], (&said(), &[]), &[]).unwrap();
            pose(&mut k.world, DT, &said(), &[]);
        }
        (k.world.checksum(), kept)
    };
    let (first, _) = run(None);
    assert_eq!(run(None).0, first);
    let (_, kept) = run(Some(100));
    let mut k = world();
    k.world = kept.unwrap();
    let jump = k.world.declare_event("jump");
    for step in 100..240 {
        k.world.clear_events();
        let speed = (step as f32 * 0.05).sin().abs() * 2.0;
        k.world.set(k.thing, k.hero, "speed", Value::F32(speed)).unwrap();
        if step % 70 == 35 {
            k.world.send(jump, Some(k.thing), None);
        }
        act(&mut k.world, DT, &[knight()], (&said(), &[]), &[]).unwrap();
        pose(&mut k.world, DT, &said(), &[]);
    }
    assert_eq!(k.world.checksum(), first, "the snapshot goes on the same way");
}

#[test]
fn conditions_read_as_written_and_say_what_is_wrong() {
    assert_eq!(When::parse("done"), Ok(When::Done));
    assert_eq!(When::parse("on jump"), Ok(When::On("jump".into())));
    let field = |test| When::Field { component: "Hero".into(), field: "speed".into(), test };
    assert_eq!(When::parse("Hero.speed"), Ok(field(Test::True)));
    assert_eq!(When::parse("not Hero.speed"), Ok(field(Test::False)));
    assert_eq!(When::parse("Hero.speed >= 2.5"), Ok(field(Test::Number(Order::AtLeast, 2.5))));
    assert_eq!(When::parse("Hero.speed<1"), Ok(field(Test::Number(Order::Less, 1.0))));
    assert_eq!(When::parse("Hero.speed == \"fast\""), Ok(field(Test::Text(true, "fast".into()))));
    for wrong in [
        "speed > 2",
        "Hero.speed > fast",
        "Hero.speed < \"a\"",
        "not Hero.speed > 1",
        "on",
        "Hero.speed => 2",
    ] {
        assert!(When::parse(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn a_blend_plays_its_clips_in_step_by_the_field_its_by_names_and_sends_its_heaviest_clip_s_events() {
    let mut k = world();
    let blend = Blend {
        name: "move".into(),
        by: vec![("Hero".into(), "speed".into())],
        clips: vec![("idle".into(), [0.0, 0.0]), ("walk".into(), [1.4, 0.0]), ("run".into(), [4.0, 0.0])],
        phase_by: None,
    };
    let mut said = said();
    said.push(PoseEvents {
        clip: "run".into(),
        seconds: 0.6,
        looped: true,
        events: vec![(0.3, "step".into())],
        ..Default::default()
    });
    k.world.set(k.thing, k.pose, "clip", Value::Str("move".into())).unwrap();
    k.world.set(k.thing, k.hero, "speed", Value::F32(2.7)).unwrap();
    let steps = |k: &mut Knight, count: usize| {
        let mut heard = 0;
        for _ in 0..count {
            k.world.clear_events();
            pose(&mut k.world, DT, &said, std::slice::from_ref(&blend));
            heard += k.world.new_events().len();
        }
        heard
    };
    steps(&mut k, 48);
    assert_eq!(k.get(k.pose, "x"), Value::F32(2.7), "the point is the field `by` names");
    // Half walk (1 s) and half run (0.6 s): a round is 0.8 s, and 48 steps are one round.
    let Value::F32(rounds) = k.get(k.pose, "time") else { panic!() };
    assert!((rounds - 1.0).abs() < 1e-4, "{rounds}");
    k.world.set(k.thing, k.hero, "speed", Value::F32(1.6)).unwrap();
    assert_eq!(steps(&mut k, 60), 0, "the walk is heaviest at 1.6, and sends nothing");
    k.world.set(k.thing, k.hero, "speed", Value::F32(3.5)).unwrap();
    // A second at 3.5 is about a round and a half: the run's step once or twice.
    assert!((1..=2).contains(&steps(&mut k, 60)), "the run is heaviest at 3.5, and sends its step");
}

#[test]
fn a_layer_s_pose_fades_in_from_nothing_and_out_to_nothing() {
    let mut k = world();
    let layer = k.world.component(crate::LAYER).unwrap();
    let over = k.world.spawn();
    k.world.insert(over, k.pose).unwrap();
    k.world.insert(over, layer).unwrap();
    k.world.set(over, layer, "of", Value::Str("knight".into())).unwrap();
    k.world.set(over, k.pose, "clip", Value::Str("wave".into())).unwrap();
    k.world.set(over, k.pose, "fade", Value::F32(0.5)).unwrap();
    pose(&mut k.world, DT, &[], &[]);
    let get = |world: &World, field| world.get(over, k.pose, field).unwrap();
    assert_eq!(
        (get(&k.world, "from"), get(&k.world, "was")),
        (Value::Str(String::new()), Value::Str("wave".into()))
    );
    let Value::F32(blend) = get(&k.world, "blend") else { panic!() };
    assert!((blend - DT / 0.5).abs() < 1e-6, "fading in from nothing: {blend}");
    for _ in 0..30 {
        pose(&mut k.world, DT, &[], &[]);
    }
    assert_eq!(get(&k.world, "blend"), Value::F32(1.0));
    k.world.set(over, k.pose, "clip", Value::Str(String::new())).unwrap();
    pose(&mut k.world, DT, &[], &[]);
    assert_eq!(get(&k.world, "from"), Value::Str("wave".into()), "fading out to nothing");
    // A thing that is no layer changes to nothing at once, as before.
    k.world.set(k.thing, k.pose, "clip", Value::Str("idle".into())).unwrap();
    k.world.set(k.thing, k.pose, "fade", Value::F32(0.5)).unwrap();
    pose(&mut k.world, DT, &[], &[]);
    k.world.set(k.thing, k.pose, "clip", Value::Str(String::new())).unwrap();
    pose(&mut k.world, DT, &[], &[]);
    assert_eq!(k.get(k.pose, "blend"), Value::F32(1.0));
}

#[test]
fn a_condition_is_written_as_it_is_read() {
    for text in [
        "done",
        "on jump",
        "Hero.grounded",
        "not Hero.grounded",
        "Hero.vx != 0",
        "Hero.vy <= -2.5",
        "Hero.mood == \"glad\"",
    ] {
        assert_eq!(When::parse(text).unwrap().text(), text);
    }
}
