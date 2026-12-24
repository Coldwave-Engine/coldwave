//! `AtOnce` ([`frost_core::at_once_schema`]) in a session: a press of this machine's player
//! that is given to a step still to be played is shown and heard now, and what the script
//! shows and sounds of it when its step comes goes by, having been seen and heard.

use frost_core::{Entity, PlayerId, SoundRequest};

use super::rollback::Rollback;
use crate::game::Game;
use crate::session::Session;

/// A press shown before its step.
struct Press {
    thing: Entity,
    action: usize,
    player: PlayerId,
    sound: String,
    /// How many steps it is shown, and how long what the script makes of it goes by.
    steps: u64,
    /// The steps played when a picture first showed it.
    from: Option<u64>,
    /// The step it counts in.
    step: u64,
    /// The step in which the script asked for its sound.
    asked: Option<u64>,
    /// Whether it came too late for its step and is still to be given with another.
    lost: bool,
}

/// The presses shown before their steps, while any of them can be played again.
#[derive(Default)]
pub(super) struct Early {
    presses: Vec<Press>,
    /// The newest step whose input was looked at.
    seen: u64,
    /// What a picture lends, its room used again.
    lent: Vec<(Entity, f32)>,
}

impl Early {
    /// A press of `action` counted in `step`, and came too late for it: it is the next step's
    /// if the key is still down then, or the one it is given with in the end.
    #[cfg(any(feature = "relayed", test))]
    pub(super) fn lost(&mut self, action: usize, step: u64) {
        for press in self.presses.iter_mut().filter(|press| press.action == action && press.step == step) {
            (press.step, press.asked, press.lost) = (step + 1, None, true);
        }
    }

    /// The press of `action` that was lost is given with `step`.
    #[cfg(any(feature = "relayed", test))]
    pub(super) fn given(&mut self, action: usize, step: u64) {
        for press in self.presses.iter_mut().filter(|press| press.action == action && press.lost) {
            (press.step, press.lost) = (step, false);
        }
    }

    /// `step` is about to be played: what it asked for before, it may ask for again.
    pub(super) fn plays(&mut self, step: u64) {
        let again = |press: &&mut Press| press.asked.is_some_and(|asked| asked >= step);
        self.presses.iter_mut().filter(again).for_each(|press| press.asked = None);
    }

    /// Whether what `step` asks for is the sound of a press heard already: one for each.
    pub(super) fn heard(&mut self, step: u64, request: &SoundRequest) -> bool {
        let SoundRequest::Play { name, player, .. } = request else { return false };
        let press = self.presses.iter_mut().find(|press| {
            (press.step..press.step + press.steps).contains(&step)
                && press.asked.is_none()
                && press.sound == *name
                && player.is_none_or(|player| player == press.player)
        });
        press.map(|press| press.asked = Some(step)).is_some()
    }
}

impl Rollback {
    /// Shows each press of `me` in a step given and not yet played, once, and answers the
    /// sounds that begin with them. One that is on its way holds the next of the same thing
    /// back: whether that one does anything is not known before the first has.
    pub(super) fn show_at_once(&mut self, game: &Game, me: PlayerId, given: u64) -> Vec<SoundRequest> {
        let (played, confirmed) = (self.played(), self.confirmed());
        let mut early = std::mem::take(&mut self.early);
        early
            .presses
            .retain(|press| confirmed < press.step + press.steps || press.lost && self.owes(press.action));
        let mut sounds = Vec::new();
        for step in early.seen.max(played) + 1..=given {
            let mut before = None;
            for shown in game.world.at_once(Some(me)).filter(|shown| shown.ready) {
                let Some(action) = game.map.names().iter().position(|name| name == shown.action) else {
                    continue;
                };
                let down = |values: &[f32]| values.get(action).is_some_and(|value| *value > 0.5);
                let (was, now) = before
                    .get_or_insert_with(|| (self.input_for(step - 1, me.0), self.input_for(step, me.0)));
                let on_its_way =
                    |press: &Press| press.thing == shown.thing && played < press.step + press.steps;
                if !down(now) || down(was) || early.presses.iter().any(on_its_way) {
                    continue;
                }
                early.presses.push(Press {
                    thing: shown.thing,
                    action,
                    player: me,
                    sound: shown.sound.to_owned(),
                    steps: shown.steps,
                    from: None,
                    step,
                    asked: None,
                    lost: false,
                });
                if !shown.sound.is_empty() {
                    sounds.push(SoundRequest::Play {
                        name: shown.sound.to_owned(),
                        volume: shown.volume,
                        pitch: 1.0,
                        pan: 0.0,
                        player: Some(me),
                    });
                }
            }
        }
        early.seen = early.seen.max(given);
        self.early = early;
        sounds
    }

    /// The things the next picture shows otherwise than the world has them, with the
    /// `Opacity` each has there: in full from its press, and not again when its step comes.
    fn lent_at_once(&mut self) -> Vec<(Entity, f32)> {
        let played = self.played();
        let mut lent = std::mem::take(&mut self.early.lent);
        lent.clear();
        for press in self.early.presses.iter_mut().filter(|press| played < press.step + press.steps) {
            let from = *press.from.get_or_insert(played);
            lent.push((press.thing, f32::from(u8::from(played < from + press.steps))));
        }
        lent
    }
}

impl Session {
    /// Once a turn: shows what the player at this machine pressed, and begins its sounds.
    pub(super) fn net_at_once(&mut self) {
        let Some(net) = &mut self.net else { return };
        let (me, given) = (PlayerId(net.me), net.given);
        let Some(rollback) = &mut net.rollback else { return };
        let sounds = rollback.show_at_once(&self.game, me, given);
        if !sounds.is_empty() {
            let step = self.game.time.steps();
            self.game.sounds.asked.extend(sounds.into_iter().map(|sound| (step, sound)));
            self.hear();
        }
    }

    fn rollback(&mut self) -> Option<&mut Rollback> {
        self.net.as_mut()?.rollback.as_mut()
    }

    /// The things the next picture shows otherwise than the world has them
    /// ([`Rollback::lent_at_once`]), none in a game with nothing given ahead.
    pub(crate) fn lent_at_once(&mut self) -> Vec<(Entity, f32)> {
        self.rollback().map(Rollback::lent_at_once).unwrap_or_default()
    }

    /// Takes their room back once it is drawn.
    pub(crate) fn drew_at_once(&mut self, lent: Vec<(Entity, f32)>) {
        if let Some(rollback) = self.rollback() {
            rollback.early.lent = lent;
        }
    }
}
