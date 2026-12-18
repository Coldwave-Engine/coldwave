//! Clips and tweens on a bare world: no renderer, no scripts, only the components.

use frost_anim::{AnimError, Animator, Clip, Order, EASES};
use frost_core::{ComponentId, Entity, Schema, Value, World};

const DT: f32 = 1.0 / 60.0;

/// A world with the part of `Sprite` a clip writes, as the renderer declares it.
fn world() -> (World, ComponentId) {
    let mut world = World::new();
    let mut sprite = Schema::new("Sprite")
        .field("image", Value::Str(String::new()))
        .field("frame", Value::Str(String::new()));
    for field in ["src_x", "src_y", "src_w", "src_h"] {
        sprite = sprite.field(field, Value::I32(0));
    }
    let sprite = world.declare(sprite).unwrap();
    (world, sprite)
}

fn run() -> Clip {
    Clip {
        name: "run".into(),
        image: "hero.png".into(),
        frame: (16, 24),
        at: (32, 48),
        count: 4,
        fps: 20.0,
        looped: true,
        events: vec![(0, "push".into()), (2, "footstep".into())],
        end: String::new(),
        frames: Vec::new(),
        order: Order::Forward,
    }
}

fn with(world: &mut World, components: &[ComponentId]) -> Entity {
    let entity = world.spawn();
    components.iter().for_each(|component| world.insert(entity, *component).unwrap());
    entity
}

fn whole(world: &World, entity: Entity, component: ComponentId, field: &str) -> i32 {
    match world.get(entity, component, field).unwrap() {
        Value::I32(value) => value,
        other => panic!("{field} is {other:?}"),
    }
}

fn number(world: &World, entity: Entity, component: ComponentId, field: &str) -> f32 {
    match world.get(entity, component, field).unwrap() {
        Value::F32(value) => value,
        other => panic!("{field} is {other:?}"),
    }
}

/// The names of the events one step sent, with the entity each is about.
fn sent(world: &World) -> Vec<(String, Option<Entity>)> {
    world.new_events().iter().map(|event| (world.event_name(event.id).to_owned(), event.entity)).collect()
}

#[test]
fn the_reference_lists_every_field_and_every_easing() {
    let mut world = World::new();
    Animator::new(&mut world, Vec::new()).unwrap();
    let mut declared = Vec::new();
    for component in world.components() {
        let schema = world.schema(component);
        // A line for what the component is, its field cell empty, then a line a field.
        declared.push(format!("`{}` | | | ", schema.name()));
        for field in schema.fields() {
            let (kind, default) = match &field.default {
                Value::F32(number) => ("number", number.to_string()),
                Value::F64(number) => ("number", number.to_string()),
                Value::I32(number) => ("whole number", number.to_string()),
                Value::U32(number) => ("whole number", number.to_string()),
                Value::Bool(flag) => ("true or false", flag.to_string()),
                Value::Str(text) => ("text", format!("`\"{text}\"`")),
            };
            declared.push(format!("`{}` | `{}` | {kind} | {default}", schema.name(), field.name));
        }
    }
    let cells = |line: &str| line.split('|').take(4).map(str::trim).collect::<Vec<_>>().join(" | ");
    let declared: Vec<String> = declared.iter().map(|line| cells(line)).collect();
    let table: Vec<String> = frost_anim::REFERENCE
        .lines()
        .filter(|line| line.starts_with("| `"))
        .map(|line| cells(&line[1..]))
        .collect();
    assert_eq!(table, declared, "every field, with its type and default, in the order declared");
    for ease in EASES {
        assert!(frost_anim::REFERENCE.contains(&format!("`{ease}`")), "{ease} is not in the reference");
    }
}

#[test]
fn a_clip_shows_its_frames_in_time_and_sends_its_events_as_they_come_up() {
    let (mut world, sprite) = world();
    let mut animator = Animator::new(&mut world, vec![run()]).unwrap();
    let clip = world.component("Clip").unwrap();
    let hero = with(&mut world, &[sprite, clip]);
    let still = with(&mut world, &[sprite, clip]);
    world.set(hero, clip, "name", Value::Str("run".into())).unwrap();

    // 20 frames a second at 60 steps a second: a frame lasts three steps.
    let mut frames = Vec::new();
    let mut events = Vec::new();
    for step in 0..14 {
        world.clear_events();
        animator.step(&mut world, DT).unwrap();
        frames.push(whole(&world, hero, clip, "frame"));
        events.extend(sent(&world).into_iter().map(|(name, about)| (step, name, about)));
    }
    assert_eq!(frames, [0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 0, 0, 0]);
    let about = Some(hero);
    assert_eq!(
        events,
        [(0, "push".to_owned(), about), (5, "footstep".to_owned(), about), (11, "push".to_owned(), about)],
        "each as its frame comes up, the first frame in the step the clip starts"
    );
    // The sprite shows the frame's cell of the clip's picture.
    let part = ["src_x", "src_y", "src_w", "src_h"].map(|field| whole(&world, hero, sprite, field));
    assert_eq!(part, [32, 48, 16, 24], "frame 0 again");
    assert_eq!(world.get(hero, sprite, "image").unwrap(), Value::Str("hero.png".into()));
    // An entity that names no clip is left alone.
    assert_eq!(whole(&world, still, sprite, "src_w"), 0);
    assert_eq!(number(&world, still, clip, "time"), 0.0);

    // Half speed takes twice as long; speed 0 holds the frame.
    world.set(hero, clip, "time", Value::F32(0.0)).unwrap();
    world.set(hero, clip, "speed", Value::F32(0.5)).unwrap();
    (0..8).for_each(|_| animator.step(&mut world, DT).unwrap());
    assert_eq!(whole(&world, hero, clip, "frame"), 1);
    assert_eq!(whole(&world, hero, sprite, "src_x"), 48);
    world.set(hero, clip, "speed", Value::F32(0.0)).unwrap();
    (0..30).for_each(|_| animator.step(&mut world, DT).unwrap());
    assert_eq!(whole(&world, hero, clip, "frame"), 1);
}

#[test]
fn a_clip_that_does_not_loop_stays_on_its_last_frame_and_says_once_that_it_ended() {
    let (mut world, sprite) = world();
    let land = Clip { name: "land".into(), looped: false, end: "landed".into(), events: Vec::new(), ..run() };
    let mut animator = Animator::new(&mut world, vec![run(), land]).unwrap();
    let clip = world.component("Clip").unwrap();
    let hero = with(&mut world, &[sprite, clip]);
    world.set(hero, clip, "name", Value::Str("land".into())).unwrap();
    let mut ended = Vec::new();
    for step in 0..40 {
        world.clear_events();
        animator.step(&mut world, DT).unwrap();
        ended.extend(sent(&world).into_iter().map(|(name, _)| (step, name)));
    }
    assert_eq!(whole(&world, hero, clip, "frame"), 3);
    assert_eq!(ended, [(11, "landed".to_owned())], "four frames of three steps, then once");

    // A name that is no clip stops the step and says which clips there are.
    world.set(hero, clip, "name", Value::Str("fly".into())).unwrap();
    world.name(hero, "hero").unwrap();
    let error = animator.step(&mut world, DT).unwrap_err();
    assert_eq!(error.code(), "E1001");
    assert_eq!(
        error.to_string(),
        "E1001: `hero` plays the clip \"fly\", which is not a clip of this game. Its clips: run, land. Use one of those, or declare \"fly\" under `[clips]` in the project file."
    );
}

/// The frames a clip shows over `steps` steps from its start, and the steps an event of
/// it was sent in.
fn played(clip: Clip, steps: usize) -> (Vec<i32>, Vec<(usize, String)>) {
    let (mut world, sprite) = world();
    let name = clip.name.clone();
    let mut animator = Animator::new(&mut world, vec![clip]).unwrap();
    let component = world.component("Clip").unwrap();
    let hero = with(&mut world, &[sprite, component]);
    world.set(hero, component, "name", Value::Str(name)).unwrap();
    let (mut frames, mut sent_in) = (Vec::new(), Vec::new());
    for step in 0..steps {
        world.clear_events();
        animator.step(&mut world, DT).unwrap();
        frames.push(whole(&world, hero, component, "frame"));
        sent_in.extend(sent(&world).into_iter().map(|(name, _)| (step, name)));
    }
    (frames, sent_in)
}

#[test]
fn a_clip_plays_backwards_there_and_back_and_once_there_and_back() {
    // A frame of three steps, four frames.
    let every_third = |frames: Vec<i32>| frames.into_iter().step_by(3).collect::<Vec<_>>();
    let reverse = Clip { order: Order::Reverse, ..run() };
    assert_eq!(every_third(played(reverse, 27).0), [3, 2, 1, 0, 3, 2, 1, 0, 3]);
    let pingpong = Clip { order: Order::PingPong, events: vec![(3, "top".into())], ..run() };
    let (frames, events) = played(pingpong, 39);
    assert_eq!(every_third(frames), [0, 1, 2, 3, 2, 1, 0, 1, 2, 3, 2, 1, 0], "each end once");
    assert_eq!(events, [(8, "top".to_owned()), (26, "top".to_owned())], "an event as its frame comes up");
    let once =
        Clip { order: Order::PingPong, looped: false, end: "back".into(), events: Vec::new(), ..run() };
    let (frames, events) = played(once, 30);
    assert_eq!(every_third(frames), [0, 1, 2, 3, 2, 1, 0, 0, 0, 0], "there and back, then the first stays");
    assert_eq!(events, [(20, "back".to_owned())], "seven frames of three steps, then once");
    let one = Clip { order: Order::PingPong, count: 1, events: Vec::new(), ..run() };
    assert!(played(one, 10).0.iter().all(|frame| *frame == 0), "one frame there and back is that frame");
}

#[test]
fn a_clip_of_an_atlas_s_frames_writes_the_frame_by_name() {
    let (mut world, sprite) = world();
    let walk = Clip { name: "walk".into(), image: "hero.atlas.toml".into(), events: Vec::new(), ..run() };
    let mut animator = Animator::new(&mut world, vec![walk]).unwrap();
    animator.set_frames("walk", vec!["step_a".into(), "step_b".into(), "step_a".into()]);
    assert_eq!(animator.clips()[0].count, 3, "as many as it names");
    let clip = world.component("Clip").unwrap();
    let hero = with(&mut world, &[sprite, clip]);
    world.set(hero, sprite, "src_x", Value::I32(5)).unwrap();
    world.set(hero, clip, "name", Value::Str("walk".into())).unwrap();
    let mut shown = Vec::new();
    for _ in 0..12 {
        animator.step(&mut world, DT).unwrap();
        shown.push(world.get(hero, sprite, "frame").unwrap());
    }
    let name = |name: &str| Value::Str(name.into());
    // Frames 0, 1, 2 and 0 again, as a clip of cells shows them.
    let names = ["step_a", "step_b", "step_a"];
    let expected: Vec<Value> =
        [0, 0, 1, 1, 1, 2, 2, 2, 0, 0, 0, 1].iter().map(|at| name(names[*at])).collect();
    assert_eq!(shown, expected);
    assert_eq!(world.get(hero, sprite, "image").unwrap(), name("hero.atlas.toml"));
    let part = ["src_x", "src_y", "src_w", "src_h"].map(|field| whole(&world, hero, sprite, field));
    assert_eq!(part, [0; 4], "the whole frame");
}

/// Makes a tween of `target`'s `Place.x` (a number) or `Place.cells` (a whole number).
fn tween(world: &mut World, target: Entity, field: &str, to: f32, seconds: f32) -> Entity {
    let component = world.component("Tween").unwrap();
    let tween = with(world, &[component]);
    let mut set = |field: &str, value: Value| world.set(tween, component, field, value).unwrap();
    set("slot", Value::I32(target.index() as i32));
    set("generation", Value::I32(target.generation() as i32));
    set("component", Value::Str("Place".into()));
    set("field", Value::Str(field.into()));
    set("to", Value::F32(to));
    set("seconds", Value::F32(seconds));
    tween
}

#[test]
fn a_tween_takes_a_field_to_its_end_exactly_says_so_and_goes() {
    let mut world = World::new();
    let place = world
        .declare(Schema::new("Place").field("x", Value::F32(0.0)).field("cells", Value::I32(0)))
        .unwrap();
    let mut animator = Animator::new(&mut world, Vec::new()).unwrap();
    let kind = world.component("Tween").unwrap();
    let door = with(&mut world, &[place]);
    let slide = tween(&mut world, door, "x", 90.0, 0.5);
    world.set(slide, kind, "ease", Value::Str("out_quad".into())).unwrap();
    world.set(slide, kind, "done", Value::Str("open".into())).unwrap();
    let count = tween(&mut world, door, "cells", 10.0, 0.25);

    (0..15).for_each(|_| animator.step(&mut world, DT).unwrap());
    // Half way in time an ease-out is three quarters of the way there.
    assert!((number(&world, door, place, "x") - 67.5).abs() < 1e-3);
    assert_eq!(
        whole(&world, door, place, "cells"),
        10,
        "a whole number gets the nearest, and the end exactly"
    );
    assert!(!world.is_alive(count), "a tween that ended is gone");
    world.clear_events();
    (0..15).for_each(|_| animator.step(&mut world, DT).unwrap());
    assert_eq!(number(&world, door, place, "x"), 90.0);
    assert_eq!(sent(&world), [("open".to_owned(), Some(door))]);
    assert!(!world.is_alive(slide));

    // There and back for ever; and a tween whose entity is gone goes with it.
    let swing = tween(&mut world, door, "x", 100.0, 0.1);
    world.set(swing, kind, "from", Value::F32(90.0)).unwrap();
    world.set(swing, kind, "loop", Value::Str("pingpong".into())).unwrap();
    (0..6).for_each(|_| animator.step(&mut world, DT).unwrap());
    assert_eq!(number(&world, door, place, "x"), 100.0);
    (0..6).for_each(|_| animator.step(&mut world, DT).unwrap());
    assert_eq!(number(&world, door, place, "x"), 90.0);
    assert!(world.is_alive(swing));
    world.despawn(door);
    animator.step(&mut world, DT).unwrap();
    assert!(!world.is_alive(swing));
}

#[test]
fn a_tween_of_what_is_not_a_number_or_by_an_easing_that_is_not_one_stops_the_step() {
    let mut world = World::new();
    let place = world
        .declare(Schema::new("Place").field("x", Value::F32(0.0)).field("label", Value::Str(String::new())))
        .unwrap();
    let mut animator = Animator::new(&mut world, Vec::new()).unwrap();
    let kind = world.component("Tween").unwrap();
    let door = with(&mut world, &[place]);
    let bad = tween(&mut world, door, "label", 1.0, 1.0);
    assert_eq!(
        animator.step(&mut world, DT).unwrap_err().to_string(),
        "E1003: a tween changes `Place.label`, which is not a number. A tween changes a field that holds a number or a whole number."
    );
    world.set(bad, kind, "field", Value::Str("y".into())).unwrap();
    assert!(matches!(animator.step(&mut world, DT), Err(AnimError::NoField { .. })));
    world.set(bad, kind, "field", Value::Str("x".into())).unwrap();
    world.set(bad, kind, "ease", Value::Str("sine".into())).unwrap();
    let error = animator.step(&mut world, DT).unwrap_err();
    assert_eq!(error.code(), "E1002");
    assert!(error.to_string().starts_with(
        "E1002: a tween asks for the easing \"sine\", which is not one. The easings: linear, in_quad,"
    ));
}

#[test]
fn a_tween_pointed_elsewhere_or_eased_otherwise_halfway_moves_as_it_now_says() {
    let mut world = World::new();
    let place = world
        .declare(Schema::new("Place").field("x", Value::F32(0.0)).field("cells", Value::I32(0)))
        .unwrap();
    let mut animator = Animator::new(&mut world, Vec::new()).unwrap();
    let kind = world.component("Tween").unwrap();
    let door = with(&mut world, &[place]);
    let slide = tween(&mut world, door, "x", 60.0, 1.0);
    (0..30).for_each(|_| animator.step(&mut world, DT).unwrap());
    assert!((number(&world, door, place, "x") - 30.0).abs() < 1e-3, "linear, half way");
    // Another easing from here: an ease-in is a quarter of the way at half its time.
    world.set(slide, kind, "ease", Value::Str("in_quad".into())).unwrap();
    animator.step(&mut world, DT).unwrap();
    let t: f32 = 31.0 / 60.0;
    assert!((number(&world, door, place, "x") - 60.0 * t * t).abs() < 1e-3);
    // Another field: the whole number moves, and the number stays where it was.
    let was = number(&world, door, place, "x");
    world.set(slide, kind, "field", Value::Str("cells".into())).unwrap();
    animator.step(&mut world, DT).unwrap();
    assert_eq!(number(&world, door, place, "x"), was);
    assert_eq!(whole(&world, door, place, "cells"), (60.0 * (32.0f32 / 60.0).powi(2)).round() as i32);

    // A tween of a component no one has declared yet stops the step until one is.
    let lamp = with(&mut world, &[]);
    let glow = tween(&mut world, lamp, "x", 1.0, 1.0);
    world.set(glow, kind, "component", Value::Str("Light".into())).unwrap();
    assert!(matches!(animator.step(&mut world, DT), Err(AnimError::NoField { .. })));
    let light = world.declare(Schema::new("Light").field("x", Value::F32(0.0))).unwrap();
    world.insert(lamp, light).unwrap();
    animator.step(&mut world, DT).unwrap();
    assert!(number(&world, lamp, light, "x") > 0.0);
}

#[test]
fn a_tween_that_would_stop_every_step_is_found_before_one() {
    let mut world = World::new();
    let place = world
        .declare(Schema::new("Place").field("x", Value::F32(0.0)).field("label", Value::Str(String::new())))
        .unwrap();
    let animator = Animator::new(&mut world, Vec::new()).unwrap();
    let kind = world.component("Tween").unwrap();
    let door = with(&mut world, &[place]);
    let good = tween(&mut world, door, "x", 1.0, 1.0);
    assert_eq!(animator.check(&world), Ok(()));

    // `Tween = {}` names nothing: every step would stop on it.
    let aimless = with(&mut world, &[kind]);
    world.name(aimless, "pulse").unwrap();
    let error = animator.check(&world).unwrap_err();
    assert_eq!(error.code(), "E1004");
    assert_eq!(
        error.to_string(),
        "E1004: the `Tween` of `pulse` names no field to change: its `component` and its `field` are empty. A tween takes one number field (`component` and `field`, such as \"Transform\" and \"x\") of the entity its `slot` and `generation` name to `to` over `seconds`. A script makes one whole with `tween(entity, \"Transform\", \"x\", 200, 0.5)`; a scene file or an editor gives all four."
    );
    world.set(aimless, kind, "component", Value::Str("Place".into())).unwrap();
    assert!(animator.check(&world).unwrap_err().to_string().contains("its `field` is empty"));
    world.set(aimless, kind, "field", Value::Str("label".into())).unwrap();
    assert_eq!(animator.check(&world).unwrap_err().code(), "E1003", "a field that holds no number");
    world.set(aimless, kind, "field", Value::Str("x".into())).unwrap();
    world.set(aimless, kind, "ease", Value::Str("sine".into())).unwrap();
    assert_eq!(animator.check(&world).unwrap_err().code(), "E1002");
    world.despawn(aimless);
    world.despawn(good);
    assert_eq!(animator.check(&world), Ok(()));
}

/// What animation sends late in a step is still there for the scripts of the next one.
#[test]
fn events_sent_by_animation_outlive_one_clear_and_no_more() {
    let (mut world, sprite) = world();
    let mut animator = Animator::new(&mut world, vec![run()]).unwrap();
    let clip = world.component("Clip").unwrap();
    let hero = with(&mut world, &[sprite, clip]);
    world.set(hero, clip, "name", Value::Str("run".into())).unwrap();
    let early = world.declare_event("early");

    world.clear_events();
    world.send(early, None, None);
    animator.step(&mut world, DT).unwrap();
    assert_eq!(world.events().len(), 2);
    // The next step begins: what was sent before animation goes, what it sent stays.
    world.clear_events();
    let names: Vec<&str> = world.events().iter().map(|event| world.event_name(event.id)).collect();
    assert_eq!(names, ["push"]);
    assert_eq!(world.new_events().len(), 0, "it is not this step's: nobody writes it down twice");
    animator.step(&mut world, DT).unwrap();
    world.clear_events();
    assert_eq!(world.events().len(), 0);
}

/// A timer is a `Tween` of no field that names an event: it writes nothing and sends the
/// event when its time is up, about the thing it names or none, and again with a `loop`.
#[test]
fn a_timer_rings_on_time_and_again_when_it_loops() {
    let mut world = World::new();
    let mut animator = Animator::new(&mut world, Vec::new()).unwrap();
    let kind = world.component("Tween").unwrap();
    let once = with(&mut world, &[kind]);
    for (field, value) in
        [("slot", Value::I32(-1)), ("seconds", Value::F32(0.5)), ("done", Value::Str("once".into()))]
    {
        world.set(once, kind, field, value).unwrap();
    }
    let looped = with(&mut world, &[kind]);
    for (field, value) in [
        ("slot", Value::I32(-1)),
        ("seconds", Value::F32(0.25)),
        ("loop", Value::Str("restart".into())),
        ("done", Value::Str("tick".into())),
    ] {
        world.set(looped, kind, field, value).unwrap();
    }
    assert_eq!(animator.check(&world), Ok(()));
    let (mut rang, mut ticks) = (Vec::new(), 0);
    for step in 1..=60 {
        world.clear_events();
        animator.step(&mut world, DT).unwrap();
        let named = |name: &str| world.new_events().iter().filter(|e| world.event_name(e.id) == name).count();
        if named("once") > 0 {
            rang.push(step);
        }
        ticks += named("tick");
    }
    assert_eq!(rang.len(), 1, "a timer with no loop rings once");
    assert!((30..=31).contains(&rang[0]), "rang at {}", rang[0]);
    assert!(!world.is_alive(once), "and goes");
    assert_eq!(ticks, 4, "a looped timer rings each quarter second");
    assert!(world.is_alive(looped));
}
