//! What a host hands the player besides its devices: files that changed since the last
//! frame (a web page's, `frost dev --web`), orders about time, and a page's asks that it
//! waits for the answer to.

use std::time::SystemTime;

use frost_platform::{slashed, Answer, Ask, Devices};
use frost_remote::{Changed, Play, RemoteError, Session, Shape};

use super::{Player, MOST_STEPS, NAME};

impl Player {
    /// Takes in files the host handed over since the last frame: each is a change.
    pub(crate) fn take_changes(&mut self) {
        for (name, contents) in frost_platform::delivered_files() {
            let path = self.session.path_of(&name);
            self.session.put_file(&name, contents);
            match self.session.file_changed(&path, SystemTime::now()) {
                Ok(Changed::Reloaded(script)) => {
                    self.play.resume();
                    say!("{NAME}: reloaded {script} at step {}", self.session.steps());
                }
                Ok(Changed::Redrawn(picture)) => say!("{NAME}: {picture} is shown anew"),
                Ok(Changed::Swapped(file)) => say!("{NAME}: took {file} in at step {}", self.session.steps()),
                Ok(Changed::Restarted) => {
                    self.play.resume();
                    say!("{NAME}: restarted, {name} changed");
                }
                // Only a debugger makes a reload wait, and a player has none.
                Ok(Changed::Waiting(_)) => {}
                Ok(Changed::Ignored) => {
                    tell!("{NAME}: E0802: {name} is not a file of this game, so nothing changed. Its files are: {}.", files(&self.session));
                }
                Err(error) => {
                    tell!("{NAME}: {name} was not taken in; the game runs as it was.\n  {error}")
                }
            }
        }
    }

    /// Does what the host said about time since the last frame: the rate, then steps.
    pub(crate) fn take_time(&mut self) {
        for order in frost_platform::time_orders() {
            if let Some(rate) = order.rate {
                self.session.set_rate(rate);
                say!("{NAME}: rate {} at step {}", self.session.rate(), self.session.steps());
            }
            for _ in 0..order.steps.min(MOST_STEPS) {
                if let Err(error) = self.session.step() {
                    tell!("{NAME}: the step failed at step {}.\n  {error}", self.session.steps());
                    break;
                }
            }
            if order.steps > 0 {
                say!("{NAME}: stepped to step {}", self.session.steps());
            }
        }
    }
}

/// Does what a host page asked and waits for ([`Ask`]), and answers with the step the
/// game stands at and its checksum there. `driven` is whether the page drives the clock;
/// `input` is what the devices hold now and the drawing area's size, which a step on
/// live input reads first, so the keys a page holds when it asks for a step are that
/// step's keys.
///
/// A reset is a fresh start, as a changed scene file makes: a game that saves starts
/// from the saves the person has. A seek stands on the recorded run, which starts from
/// the saves the recording declares; seek to 0 to replay such a game from its start.
///
/// The frame is input too, and a recording says the one it was made in: a seek, and
/// recorded steps asked of a game at step 0, play in that frame and with those insets,
/// whatever screen the player filled (`[window] fit = "fill"`), so a recording comes to
/// one world on a page of any size. `live` keeps the shape the player gave the game
/// meanwhile, which a reset puts back.
pub(crate) fn answer(
    session: &mut Session,
    play: &mut Play,
    (driven, live): (&mut bool, &mut Option<Shape>),
    input: (Devices, (u32, u32)),
    ask: Ask,
) -> Answer {
    let failed = |session: &Session, error: RemoteError| {
        format!("{} at step {}", error.to_string().replace('\n', " "), session.steps())
    };
    let many = |steps: u32| match steps > MOST_STEPS {
        true => Err(format!("{steps} steps are more than the {MOST_STEPS} a page may ask for at once")),
        false => Ok(steps),
    };
    // The game in the frame its recording was made in, loaded again when it has another.
    let recorded = |session: &mut Session, live: &mut Option<Shape>| -> Result<(), String> {
        let shape = session.shape();
        if live.is_some() || shape == Shape::default() {
            return Ok(());
        }
        session.reset_in(Shape::default()).map_err(|error| failed(session, error))?;
        let (width, height) = session.frame_size();
        say!("{NAME}: the recording plays in its own frame, {width} by {height}, until the game is reset");
        *live = Some(shape);
        Ok(())
    };
    match ask {
        Ask::Sum => {}
        Ask::Drive(on) => {
            // The game's own clock starts from now: the time the page drove is not owed.
            if *driven && !on {
                play.start();
            }
            *driven = on;
        }
        Ask::Step(steps) | Ask::Unsummed(steps, false) => {
            let steps = many(steps)?;
            play.input(session, input.0, input.1);
            for _ in 0..steps {
                play.step(session).map_err(|error| failed(session, error))?;
            }
        }
        Ask::Replay(steps) | Ask::Unsummed(steps, true) => {
            let steps = many(steps)?;
            if session.steps() == 0 && steps > 0 {
                recorded(session, live)?;
            }
            for _ in 0..steps {
                session.step_recorded().map_err(|error| failed(session, error))?;
            }
        }
        Ask::Reset | Ask::Seek(_) => {
            let moved = match (ask, live.take()) {
                (Ask::Seek(step), shape) => {
                    *live = shape;
                    recorded(session, live)?;
                    session.seek(step)
                }
                (_, Some(shape)) => session.reset_in(shape),
                (_, None) => session.reset(),
            };
            moved.map_err(|error| failed(session, error))?;
            // A script that had failed runs again in the game that was loaded.
            play.resume();
            play.start();
        }
    }
    // Asked for the step alone, the world is not read through for its checksum.
    let checksum = if matches!(ask, Ask::Unsummed(..)) { 0 } else { session.checksum() };
    Ok((session.steps(), checksum))
}

/// The game's files, as a list for a message.
fn files(session: &Session) -> String {
    let names: Vec<_> = session.files().iter().map(|file| slashed(file)).collect();
    names.join(", ")
}
