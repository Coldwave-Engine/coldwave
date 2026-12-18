//! A game's screens (UI 2) put back at many random moments of their recorded run: each
//! time the game is snapshotted, played on, put back and played on again, and every world
//! on the second way must be the world of the first, and of a run never put back. Run by
//! hand in a release build:
//!
//! ```text
//! cargo test --release -p frost_remote --test screens_restore -- --ignored --nocapture
//! ```

use std::path::Path;

use frost_remote::Session;

/// A small fixed random sequence (xorshift), so the points are the same every run.
struct Points(u64);

impl Points {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
#[ignore = "about a minute in a release build"]
fn screens_put_back_anywhere_go_on_the_same() {
    let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (game, each) in [("fixtures/ui2/game.toml", 16), ("fixtures/flinthud/game.toml", 2)] {
        let path = top.join(game);
        let mut once = Session::load(&path).expect("the game loads");
        let steps = once.replay().map(|replay| replay.steps).expect("a recorded run");
        let mut sums = vec![once.checksum()];
        for _ in 0..steps {
            once.step_recorded().expect("a step");
            sums.push(once.checksum());
        }
        let mut game_run = Session::load(&path).expect("the game loads");
        let mut points = Points(0x9e37_79b9_7f4a_7c15);
        let mut tried = 0;
        for at in 0..steps as usize {
            for _ in 0..each {
                let ahead = 1 + (points.next() % 20) as usize;
                if at + ahead > steps as usize {
                    continue;
                }
                let (id, _) = game_run.snapshot().expect("a snapshot");
                for _ in 0..ahead {
                    game_run.step_recorded().expect("a step");
                }
                let first = game_run.checksum();
                game_run.restore(id).expect("put back");
                for _ in 0..ahead {
                    game_run.step_recorded().expect("a step");
                }
                assert_eq!(game_run.checksum(), first, "{game}: put back at {at}, {ahead} steps on");
                assert_eq!(first, sums[at + ahead], "{game}: at {at}, {ahead} steps on");
                game_run.restore(id).expect("put back");
                game_run.forget(Some(id)).expect("let go");
                tried += 1;
            }
            game_run.step_recorded().expect("a step");
            assert_eq!(game_run.checksum(), sums[at + 1], "{game}: step {}", at + 1);
        }
        println!("{game}: put back at {tried} points, each went on the same");
    }
}
