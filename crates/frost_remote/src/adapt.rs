//! Quality that adapts (`[tiers] adapt`): a live player draws the game in one of
//! the tiers the project names for it when the card is behind, as its pixel budget draws
//! fewer pixels (`frost_player`'s `budget.rs` decides both, one ladder: the pixels first,
//! then these tiers in the order written).
//!
//! Only the picture follows. The tier is [`Game::adapted`], beside what the game asked
//! ([`Game::display`]): the cap, the scale and the graph are drawn from the tier's keys over
//! what was asked, while a script's `frame.tier()`, `frame.fps()` and `frame.scale()` read
//! back what it asked, and no checksum, snapshot or recording holds it. A tier the game asks
//! for itself (a settings menu, `frame.tier`) always wins and ends the adapting for good.

use frost_core::Display;

use crate::game::Game;
use crate::session::Session;

/// [`Game::adapted`] once the game chose a tier itself: nothing adapts any more.
const STOPPED: u8 = u8::MAX;

impl Game {
    /// What is drawn now: what the game asks, with an adapted tier's keys over it.
    pub(crate) fn drawn(&self) -> Display {
        match (self.adapted, &self.read_as) {
            (0 | STOPPED, _) | (_, None) => self.display,
            _ if self.display.tier != 0 => self.display,
            (tier, Some(project)) => project.over(tier, self.display),
        }
    }

    /// [`Game::show`] while a tier is adapted to or adapting stopped: takes what is asked as
    /// the game's, and draws what follows from it. A tier asked ends the adapting.
    pub(crate) fn show_adapted(&mut self, display: Display) {
        let was = self.drawn();
        if display.tier != 0 {
            self.adapted = STOPPED;
        }
        self.display = display;
        self.scripts.set_display(display);
        self.draw_as(was);
    }

    /// Draws tier `tier` (0: as asked) from the next picture on, unless the game chose a
    /// tier: then false, and nothing adapts again.
    pub(crate) fn adapt(&mut self, tier: u8) -> bool {
        if self.display.tier != 0 || self.adapted == STOPPED {
            self.adapted = STOPPED;
            return false;
        }
        let was = self.drawn();
        self.adapted = tier;
        self.draw_as(was);
        true
    }

    /// Hands what is drawn now to the presenter and the painter, where it differs from
    /// `was`: the cap, the tier's graph (its pipelines made at the switch), the scale.
    fn draw_as(&mut self, was: Display) {
        let now = self.drawn();
        if now.fps != was.fps {
            self.pace.cap(now.fps);
        }
        if now.tier != was.tier {
            if let Some(project) = &self.read_as {
                self.painter.draw_as(&project.tiered(now.tier));
            }
        }
        self.painter.set_scale(now.scale);
        self.painter.set_rate(now.fps);
    }
}

impl Session {
    /// The tiers the project asks a live player to step down through (`[tiers] adapt`),
    /// as [`Display::tier`] counts them, best first: empty when it does not ask, or once
    /// the game chose a tier itself.
    pub fn adapt_tiers(&self) -> &[u8] {
        match (self.game.adapted, self.game.display.tier, &self.game.read_as) {
            (STOPPED, ..) | (_, 1.., _) | (_, _, None) => &[],
            (.., Some(project)) => &project.adapt,
        }
    }

    /// Draws the game in tier `tier` of its project (0: as the game asks) from the next
    /// picture on, as a player adapting to the card does. Only the picture follows: the
    /// world, its checksum and what a script reads back are as they were. False, and
    /// nothing drawn otherwise, once the game chose a tier itself.
    pub fn adapt(&mut self, tier: u8) -> bool {
        self.game.adapt(tier)
    }

    /// What the game is drawn with now: what it asked ([`Session::displayed`]), with the
    /// keys of a tier a player adapted to over it.
    pub fn drawn_as(&self) -> Display {
        self.game.drawn()
    }

    /// The name of tier `tier` of the project file (from 1); none for 0 or one it has not.
    pub fn tier_name(&self, tier: u8) -> Option<&str> {
        let at = usize::from(tier).checked_sub(1)?;
        self.game.read_as.as_ref()?.tiers.get(at).map(|tier| tier.name.as_str())
    }
}
