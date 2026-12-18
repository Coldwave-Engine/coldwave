//! Combine focus, visibility and suspension without duplicate activity notifications.

/// The reasons a window is away are independent: focus returning while still hidden
/// is not a return to the game. This tracks notifications only, never paces the loop.
#[derive(Default)]
pub(crate) struct Activity {
    reasons: u8,
}

pub(crate) const UNFOCUSED: u8 = 1;
#[cfg(any(not(target_os = "android"), test))]
pub(crate) const HIDDEN: u8 = 2;
#[cfg(any(not(target_os = "android"), test))]
pub(crate) const EMPTY: u8 = 4;
pub(crate) const SUSPENDED: u8 = 8;

impl Activity {
    pub(crate) fn set(&mut self, reason: u8, away: bool) -> Option<bool> {
        let before = self.reasons == 0;
        if away {
            self.reasons |= reason;
        } else {
            self.reasons &= !reason;
        }
        let active = self.reasons == 0;
        (before != active).then_some(active)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_hidden_and_suspension_make_one_pair_in_any_return_order() {
        for order in [[UNFOCUSED, HIDDEN, EMPTY, SUSPENDED], [SUSPENDED, EMPTY, HIDDEN, UNFOCUSED]] {
            let mut activity = Activity::default();
            assert_eq!(activity.set(order[0], true), Some(false));
            for reason in order {
                assert_eq!(activity.set(reason, true), None);
            }
            for reason in &order[..3] {
                assert_eq!(activity.set(*reason, false), None);
            }
            assert_eq!(activity.set(order[3], false), Some(true));
            assert_eq!(activity.set(order[3], false), None);
        }
    }
}
