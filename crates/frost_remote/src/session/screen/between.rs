//! A live picture between the last two steps (`frost_core::Moment`): the clock that plays
//! the game ([`crate::Play`]) keeps the world's moving numbers before the last step a frame
//! runs, and says how far into the next step real time has gone; the window's picture is
//! drawn that far between them. Only a picture in the window is: a held or driven game,
//! a picture read back and every step stay as they were.

use super::Session;

/// What the next picture in the window is drawn between.
#[derive(Debug, Default)]
pub(crate) struct Between {
    /// The moving numbers before the last step the clock ran, and the step they were of.
    moment: frost_core::Moment,
    step: Option<u64>,
    /// How far into the step after it the clock is, for the next picture alone.
    t: Option<f32>,
}

impl Between {
    /// The moment and how far past it the next picture is drawn, at step `steps`: none
    /// when the clock said nothing since the last picture or the game has stepped since
    /// the moment's next step (a page, a client or a seek moved it).
    pub(crate) fn picture(&mut self, steps: u64) -> Option<(&mut frost_core::Moment, f32)> {
        let t = self.t.take()?;
        (self.step.map(|step| step + 1) == Some(steps)).then_some((&mut self.moment, t))
    }
}

impl Session {
    /// Keeps the world's moving numbers as they are now, before the clock runs a frame's
    /// last step. Nothing without a window, which is all a picture between is drawn in.
    pub(crate) fn keep_moment(&mut self) {
        let steps = self.steps();
        if let Some(screen) = self.screen.as_mut().filter(|screen| screen.surface.is_some()) {
            self.game.world.moment(&mut screen.between.moment);
            screen.between.step = Some(steps);
        }
    }

    /// Draws the next picture in the window `t` (0 to 1) of a step past the moment kept
    /// before the last step: how far real time has gone into the step after it. At 1, or
    /// once anything but the clock moved the game, the picture is of the world as it is,
    /// which is what a page that holds or drives the game, or asks it anything, sees.
    pub fn draw_between(&mut self, t: f32) {
        if let Some(screen) = &mut self.screen {
            screen.between.t = Some(t);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Between;
    use crate::Session;
    use std::path::Path;

    /// Every step of a game's recording, each with a picture drawn between it and the one
    /// before (the world lent at a third of the way, and put back), comes to the same
    /// worlds as the steps alone: a 2D game and a 3D one whose bodies the physics keeps,
    /// and Keepfall, whose castle falls.
    #[test]
    fn a_picture_between_two_steps_changes_no_step() {
        for (game, steps) in
            [("fixtures/physics", 300), ("fixtures/space", 300), ("docs/examples/keepfall", 600)]
        {
            let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(game).join("game.toml");
            let (mut plain, mut drawn) = (Session::load(&path).unwrap(), Session::load(&path).unwrap());
            let mut moment = frost_core::Moment::default();
            for step in 1..=steps {
                plain.step_recorded().unwrap();
                drawn.game.world.moment(&mut moment);
                drawn.step_recorded().unwrap();
                let checksum = drawn.game.world.drawn_between(&mut moment, 0.33, |world| world.checksum());
                if step == steps / 2 && game.contains("keepfall") {
                    assert_ne!(checksum, drawn.checksum(), "{game}: something moved, and was drawn between");
                }
                assert_eq!(drawn.checksum(), plain.checksum(), "{game} at step {step}");
            }
        }
    }

    /// The yaw an eye is drawn with, from its Transform's turn: degrees about up, 0
    /// looking along -z.
    fn yaw(world: &frost_core::World, eye: frost_core::Entity) -> f64 {
        let transform = world.component("Transform").unwrap();
        let q = ["qx", "qy", "qz", "qw"].map(|field| match world.get(eye, transform, field).unwrap() {
            frost_core::Value::F32(n) => f64::from(n),
            other => panic!("{other:?}"),
        });
        // The eye looks along its -z: that vector turned by q, and its heading.
        let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
        let fx = -(2.0 * (x * z + w * y));
        let fz = -(1.0 - 2.0 * (x * x + y * y));
        (-fx).atan2(-fz).to_degrees()
    }

    fn wrap(degrees: f64) -> f64 {
        (degrees + 180.0).rem_euclid(360.0) - 180.0
    }

    /// How far behind the newest step's look a live picture of a mouse-turned camera is drawn
    /// (`fixtures/orbit`: the right button held and the mouse moved, the pointer captured), as
    /// Play's clock paces it (`play/clock.rs`) at 60 and 120 pictures a second from four phases
    /// of the step: the camera's yaw in the picture against the yaw its newest step turned it
    /// to, in steps of the turn that step made. Turned between like any thing (the game's
    /// capture let go for that picture alone), it is 0.625 of a step behind on average and a
    /// whole step at worst; held, as the game holds it, none.
    #[test]
    fn a_live_picture_of_a_looking_eye_is_drawn_at_its_newest_step() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/orbit/game.toml");
        let step = 1.0 / 60.0;
        for hz in [60.0, 120.0] {
            let (mut held, mut between) = (Vec::new(), Vec::new());
            for phase in [0.0, 0.25, 0.5, 0.75] {
                let mut session = Session::load(&path).unwrap();
                let eye = session.game.world.named("camera").unwrap();
                let mut moment = frost_core::Moment::default();
                let mut owed = phase * step;
                let mut before = yaw(&session.game.world, eye);
                while session.steps() < 90 {
                    owed += 1.0 / hz;
                    while owed >= step {
                        owed -= step;
                        if owed < step {
                            before = yaw(&session.game.world, eye);
                            session.game.world.moment(&mut moment);
                        }
                        session.step_recorded().unwrap();
                    }
                    let t = (owed / step) as f32;
                    let newest = yaw(&session.game.world, eye);
                    let turned = wrap(newest - before);
                    if turned.abs() < 0.2 || !session.game.world.captures(frost_core::PlayerId(0)) {
                        continue;
                    }
                    let world = &mut session.game.world;
                    held.push(
                        wrap(newest - world.drawn_between(&mut moment, t, |world| yaw(world, eye))) / turned,
                    );
                    world.capture(frost_core::PlayerId(0), false);
                    between.push(
                        wrap(newest - world.drawn_between(&mut moment, t, |world| yaw(world, eye))) / turned,
                    );
                    world.capture(frost_core::PlayerId(0), true);
                }
            }
            let mean = |lags: &[f64]| lags.iter().sum::<f64>() / lags.len() as f64;
            let worst = |lags: &[f64]| lags.iter().copied().fold(0.0, f64::max);
            println!(
                "{hz} Hz, {} pictures while the camera turned: turned between, {:.3} steps ({:.1} ms) behind its newest step on average, {:.3} at worst; held, {:.3} and {:.3}",
                held.len(),
                mean(&between),
                mean(&between) * 1000.0 / 60.0,
                worst(&between),
                mean(&held),
                worst(&held)
            );
            assert!(
                held.len() > 100 && worst(&held) < 1e-3,
                "{hz} Hz: the look is drawn behind its newest step"
            );
            assert!(mean(&between) > 0.3, "{hz} Hz: turned between, it would lag: the measure sees it");
        }
    }

    #[test]
    fn a_picture_is_drawn_between_only_right_after_the_clock_s_step_and_once() {
        let mut between = Between { step: Some(41), t: Some(0.5), ..Between::default() };
        assert_eq!(between.picture(42).map(|(_, t)| t), Some(0.5));
        assert!(between.picture(42).is_none(), "said for one picture");
        // A page or a client stepped the game since: the step itself.
        between.t = Some(0.5);
        assert!(between.picture(43).is_none());
        // Nothing kept yet.
        let mut fresh = Between { t: Some(0.5), ..Between::default() };
        assert!(fresh.picture(1).is_none());
    }
}
