//! Quality that adapts (`[tiers] adapt`, the `adapt` feature): the player's side of it.
//! The budget (`budget.rs`) judges the frames; this hands the tier it comes to to the
//! session, which draws it and nothing else (`frost_remote`'s `adapt.rs`), and says why.

use super::{Player, NAME};

impl Player {
    /// Steps the pixel budget on through the tiers the game names (`[tiers] adapt`), when
    /// it plays live: a recording, a held step or a picture never adapts.
    #[cfg(feature = "adapt")]
    pub(super) fn adapting(mut self, live: bool) -> Self {
        if live {
            let tiers = self.session.adapt_tiers().to_vec();
            self.budget.adapt(&tiers);
        }
        self
    }

    /// After a frame the budget took: the tier it moved to is drawn from the next picture,
    /// and a line says which and why (the profiler's level `adapt.tier` holds it too). A
    /// tier the game chose itself ends the adapting.
    #[cfg(feature = "adapt")]
    pub(super) fn adapted(&mut self) {
        if self.session.adapt_tiers().is_empty() {
            self.budget.stop();
        }
        let Some(why) = self.budget.moved() else { return };
        let tier = self.budget.tier();
        if !self.session.adapt(tier) {
            return;
        }
        frost_profile::level("adapt.tier", u64::from(tier));
        let drawn = match self.session.tier_name(tier) {
            Some(name) => format!("drawn in tier `{name}`"),
            None => "drawn as the game asks".to_owned(),
        };
        let because = match why.due {
            0.0 => "the frames are not the game's own pace".to_owned(),
            due if why.gap > due => format!(
                "the frames came {:.1} ms apart against {due:.1} ms due, {:.1} ms of each the processor's: the card is behind",
                why.gap, why.work
            ),
            due => format!("the frames kept their pace, {:.1} ms apart against {due:.1} ms due", why.gap),
        };
        say!("{NAME}: {drawn}: {because}");
    }
}
