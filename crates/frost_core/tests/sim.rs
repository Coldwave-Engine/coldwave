//! Headless tests for queries, change detection, events, fixed time and random.

use frost_core::{FixedTime, Rng, Schema, Value, World};

fn world_with_two() -> (World, frost_core::ComponentId, frost_core::ComponentId) {
    let mut world = World::new();
    let pos = world.declare(Schema::new("Position").field("x", Value::F32(0.0))).unwrap();
    let vel = world.declare(Schema::new("Velocity").field("x", Value::F32(1.0))).unwrap();
    (world, pos, vel)
}

#[test]
fn a_query_returns_only_entities_with_every_component() {
    let (mut world, pos, vel) = world_with_two();
    let both = world.spawn();
    let only_pos = world.spawn();
    let only_vel = world.spawn();
    world.insert(both, pos).unwrap();
    world.insert(both, vel).unwrap();
    world.insert(only_pos, pos).unwrap();
    world.insert(only_vel, vel).unwrap();

    assert_eq!(world.query(&[pos, vel]).collect::<Vec<_>>(), [both]);
    assert_eq!(world.query(&[pos]).count(), 2);
    assert_eq!(world.query(&[]).count(), 0);
    world.despawn(both);
    assert_eq!(world.query(&[pos, vel]).count(), 0);
}

#[test]
fn a_movement_system_reads_one_column_and_writes_another() {
    let (mut world, pos, vel) = world_with_two();
    let movers: Vec<_> = (0..3)
        .map(|i| {
            let e = world.spawn();
            world.insert(e, pos).unwrap();
            world.insert(e, vel).unwrap();
            world.set(e, vel, "x", Value::F32(i as f32)).unwrap();
            e
        })
        .collect();
    let still = world.spawn();
    world.insert(still, pos).unwrap();

    let moves: Vec<(usize, f32)> = world
        .query(&[pos, vel])
        .map(|e| {
            let v = world.column_f32(vel, "x").unwrap().at(world.row(e, vel).unwrap());
            (world.row(e, pos).unwrap(), v * 0.5)
        })
        .collect();
    let mut xs = world.column_f32_mut(pos, "x").unwrap();
    for (row, dx) in moves {
        xs.set(row, xs.at(row) + dx);
    }

    assert_eq!(world.get(movers[2], pos, "x"), Ok(Value::F32(1.0)));
    assert_eq!(world.get(still, pos, "x"), Ok(Value::F32(0.0)));
}

#[test]
fn change_detection_reports_only_rows_written_after_a_tick() {
    let (mut world, pos, _) = world_with_two();
    let a = world.spawn();
    let b = world.spawn();
    world.insert(a, pos).unwrap();
    world.insert(b, pos).unwrap();
    assert_eq!(world.changed_since(pos, 0).count(), 2, "new rows count as changed");

    let seen = world.change_tick();
    world.advance_change_tick();
    assert_eq!(world.changed_since(pos, seen).count(), 0);
    world.set(b, pos, "x", Value::F32(3.0)).unwrap();
    assert_eq!(world.changed_since(pos, seen).collect::<Vec<_>>(), [b]);

    world.despawn(a);
    assert_eq!(world.changed_since(pos, seen).collect::<Vec<_>>(), [b], "stamps follow their rows");
}

#[test]
fn events_arrive_in_send_order_and_clear_at_the_end_of_a_step() {
    let mut world = World::new();
    let hit = world.declare_event("hit");
    let died = world.declare_event("died");
    assert_eq!(world.declare_event("hit"), hit);
    assert_eq!(world.event_name(died), "died");
    let e = world.spawn();

    world.send(hit, Some(e), Some(Value::I32(3)));
    world.send(died, Some(e), None);
    let ids: Vec<_> = world.events().iter().map(|ev| ev.id).collect();
    assert_eq!(ids, [hit, died]);
    assert_eq!(world.events()[0].value, Some(Value::I32(3)));
    world.clear_events();
    assert!(world.events().is_empty());
}

#[test]
fn fixed_time_runs_whole_steps_and_caps_a_stall() {
    let mut time = FixedTime::new(60);
    assert_eq!(time.advance(1.0 / 120.0), 0);
    assert!((time.alpha() - 0.5).abs() < 1e-3);
    assert_eq!(time.advance(1.0 / 120.0), 1);
    assert_eq!(time.advance(2.5 / 60.0), 2);
    assert_eq!(time.steps(), 3);

    assert_eq!(time.advance(10.0), 8, "a ten-second stall runs eight steps, not six hundred");
    assert!(time.advance(0.0) <= 1, "the backlog is dropped");
    assert!((time.step_seconds() - 1.0 / 60.0).abs() < 1e-6);
}

#[test]
fn the_same_seed_gives_the_same_sequence() {
    let mut a = Rng::new(1860);
    let mut b = Rng::new(1860);
    let first: Vec<u64> = (0..4).map(|_| a.next_u64()).collect();
    assert_eq!(first, (0..4).map(|_| b.next_u64()).collect::<Vec<_>>());
    assert_ne!(first[0], Rng::new(1861).next_u64());
    // Known answer for SplitMix64 from seed 0, so the sequence can never drift silently.
    assert_eq!(Rng::new(0).next_u64(), 0xE220_A839_7B1D_CDAF);

    let mut r = Rng::new(7);
    for _ in 0..1000 {
        let f = r.next_f32();
        assert!((0.0..1.0).contains(&f));
        assert!(r.below(6) < 6);
    }
    assert_eq!(r.below(0), 0);
}
