//! Luau's mathematics is the same on every machine: `fixtures/math` folds every bit of
//! a few thousand results of each function into the world, and its checksum is pinned
//! here. A machine that gives another has a `sin`, a `%` or a `math.lerp` of its own,
//! and its recordings would not replay elsewhere. `crates/frost_cli/tests/web.rs` holds
//! both web builds to the same number.

use std::path::Path;

use frost_remote::Session;

#[test]
fn every_function_of_math_gives_the_bits_it_gives_everywhere() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/math/game.toml");
    let mut session = Session::load(&fixture).unwrap();
    session.step().unwrap();
    session.step().unwrap();
    assert_eq!(format!("{:016x}", session.checksum()), "be453aa9e5d758c6");
}

/// `fixtures/turn` aims an arrow with `math.atan2` and moves a mark with `math.cos` and
/// `math.sin`: the angle it ends at is part of the world.
#[test]
fn a_script_that_aims_and_circles_ends_at_the_same_angle_everywhere() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/turn/game.toml");
    let mut session = Session::load(&fixture).unwrap();
    for _ in 0..40 {
        session.step().unwrap();
    }
    assert_eq!(format!("{:016x}", session.checksum()), "5fa19f6035576c2a");
}
