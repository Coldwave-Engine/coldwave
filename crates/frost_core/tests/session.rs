//! A two-player loopback session in one process: the base that replays, rollback and
//! network play are built on.

use frost_core::{ActionId, ComponentId, Entity, InputFrame, InputMap, PlayerId, Rng, Schema, Value, World};

struct Pong {
    world: World,
    paddle: ComponentId,
    paddles: [Entity; 2],
    move_y: ActionId,
    map: InputMap,
}

fn pong() -> Pong {
    let mut world = World::new();
    let paddle = world.declare(Schema::new("Paddle").field("y", Value::F32(0.0))).unwrap();
    let paddles = [world.spawn(), world.spawn()];
    for p in paddles {
        world.insert(p, paddle).unwrap();
    }
    let mut map = InputMap::new();
    let move_y = map.declare("move_y");
    Pong { world, paddle, paddles, move_y, map }
}

/// One fixed step. It reads input records only, never a device.
fn step(game: &mut Pong, input: &InputFrame) {
    for (player, entity) in game.paddles.into_iter().enumerate() {
        let dy = input.get(PlayerId(player as u8), game.move_y) * 0.25;
        let Value::F32(y) = game.world.get(entity, game.paddle, "y").unwrap() else { unreachable!() };
        game.world.set(entity, game.paddle, "y", Value::F32((y + dy).clamp(-4.0, 4.0))).unwrap();
    }
}

/// Player 0 is a scripted person; player 1 is a bot driven by a seeded random source.
fn inputs(game: &Pong, steps: usize, bot_seed: u64) -> Vec<InputFrame> {
    let mut bot = Rng::new(bot_seed);
    (0..steps)
        .map(|i| {
            let mut frame = InputFrame::new(2, &game.map);
            frame.set(PlayerId(0), game.move_y, if i % 20 < 10 { 1.0 } else { -1.0 });
            frame.set(PlayerId(1), game.move_y, bot.next_f32() * 2.0 - 1.0);
            frame
        })
        .collect()
}

#[test]
fn two_peers_fed_the_same_inputs_stay_in_sync() {
    let (mut a, mut b) = (pong(), pong());
    let recorded = inputs(&a, 120, 7);
    for frame in &recorded {
        step(&mut a, frame);
        step(&mut b, frame);
        assert_eq!(a.world.checksum(), b.world.checksum());
    }
    assert_ne!(a.world.checksum(), pong().world.checksum(), "the paddles did move");
}

#[test]
fn a_different_input_is_caught_by_the_checksum() {
    let (mut a, mut b) = (pong(), pong());
    let recorded = inputs(&a, 30, 7);
    let mut tampered = recorded.clone();
    tampered[12].set(PlayerId(1), a.move_y, 1.0);
    let first_difference = recorded.iter().zip(&tampered).position(|(x, y)| {
        step(&mut a, x);
        step(&mut b, y);
        a.world.checksum() != b.world.checksum()
    });
    assert_eq!(first_difference, Some(12), "the desync is reported at the step it began");
}

#[test]
fn rollback_restores_a_snapshot_and_resimulates_to_the_same_state() {
    let mut game = pong();
    let recorded = inputs(&game, 60, 7);
    for frame in &recorded[..40] {
        step(&mut game, frame);
    }
    let snapshot = game.world.clone();
    let at_40 = game.world.checksum();

    // Player 1's real inputs for steps 40..60 arrive late; the peer predicted "no input".
    let rest = InputFrame::new(2, &game.map);
    for _ in 40..60 {
        step(&mut game, &rest);
    }
    let predicted = game.world.checksum();

    game.world = snapshot;
    assert_eq!(game.world.checksum(), at_40);
    for frame in &recorded[40..] {
        step(&mut game, frame);
    }

    let mut truth = pong();
    for frame in &recorded {
        step(&mut truth, frame);
    }
    assert_eq!(game.world.checksum(), truth.world.checksum());
    assert_ne!(game.world.checksum(), predicted);
}

#[test]
fn input_outside_the_frame_is_ignored_not_a_panic() {
    let game = pong();
    let mut frame = InputFrame::new(2, &game.map);
    frame.set(PlayerId(9), game.move_y, 1.0);
    assert_eq!(frame.get(PlayerId(9), game.move_y), 0.0);
    assert_eq!(frame.players(), 2);
    frame.set(PlayerId(1), game.move_y, 1.0);
    assert!(frame.held(PlayerId(1), game.move_y));
    assert_eq!(game.map.action("move_y"), Some(game.move_y));
    assert_eq!(game.map.name(game.move_y), "move_y");
}
