//! The input a game was given so far, as runs of equal steps.
//!
//! A rollback keeps a moment of the game every step, and the input so far is part of one.
//! A mouse that looks changes the input every step, so an hour's match is 216,000 runs: a
//! moment shares the whole blocks of them with every other and copies only the last, so it
//! costs the same at the end of a match as at its start.

use std::sync::Arc;

use frost_core::Marks;

/// A run of equal input: its steps, every player's values, and what it says beside them.
pub(crate) type InputRun = (u64, Vec<f32>, Marks);

/// The runs of a block, once it is whole.
const BLOCK: usize = 64;

/// See the top of this file.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Runs {
    whole: Arc<Vec<Arc<[InputRun]>>>,
    last: Vec<InputRun>,
}

impl Runs {
    pub(crate) fn push(&mut self, run: InputRun) {
        if self.last.len() == BLOCK {
            Arc::make_mut(&mut self.whole).push(std::mem::take(&mut self.last).into());
        }
        self.last.push(run);
    }

    #[cfg(any(feature = "net", feature = "protocol", test))]
    pub(crate) fn last(&self) -> Option<&InputRun> {
        self.last.last()
    }

    pub(crate) fn last_mut(&mut self) -> Option<&mut InputRun> {
        self.last.last_mut()
    }

    #[cfg(any(feature = "net", feature = "protocol", test))]
    pub(crate) fn len(&self) -> usize {
        self.whole.len() * BLOCK + self.last.len()
    }

    /// Oldest first.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &InputRun> {
        self.whole.iter().flat_map(|block| block.iter()).chain(&self.last)
    }
}

impl FromIterator<InputRun> for Runs {
    fn from_iter<T: IntoIterator<Item = InputRun>>(runs: T) -> Self {
        let mut all = Self::default();
        runs.into_iter().for_each(|run| all.push(run));
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_shares_the_whole_blocks_and_goes_its_own_way() {
        let run = |step: u64| (step, vec![step as f32], Marks::default());
        let mut runs: Runs = (0..1000).map(run).collect();
        let kept = runs.clone();
        assert!(Arc::ptr_eq(&runs.whole, &kept.whole) && kept.last.len() <= BLOCK);
        (1000..1200).for_each(|step| runs.push(run(step)));
        assert!(Arc::ptr_eq(&runs.whole[0], &kept.whole[0]), "a block is never copied");
        runs.last_mut().unwrap().0 += 1;
        assert_eq!((kept.len(), kept.last()), (1000, Some(&run(999))));
        assert_eq!(runs.iter().map(|run| run.0).collect::<Vec<_>>(), {
            let mut steps: Vec<u64> = (0..1200).collect();
            steps[1199] += 1;
            steps
        });
    }
}
