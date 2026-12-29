//! What is kept under a name between steps, a script's `state` above all.
//!
//! A state is data, or it is **owed**: its keeper has it in a form of its own and writes it
//! down as data when something first reads it (a checksum, a copy of the world, a save, the
//! protocol). A host whose script changes much in every step owes its state, so that a game
//! nobody asks anything of never pays for the writing. No reader can tell the two apart:
//! every one goes through [`World::state`] or [`World::states`].

use std::collections::BTreeMap;
use std::sync::Arc;

use super::{distrusted, next_version, World};
use crate::data::Data;

/// A state its keeper has not written down: [`World::owe_state`].
pub trait Owed: Send + Sync {
    /// What the state was when it was owed, written down the first time it is asked for and
    /// the same data from then on. A keeper that goes on to another world while somebody
    /// still holds this one writes it down before it does.
    fn data(&self) -> &Data;
}

/// Every state by its name, and the version of the last write of any.
#[derive(Clone, Debug, Default)]
pub(super) struct States {
    kept: BTreeMap<String, State>,
    written: u64,
}

/// One state, and the version of its last write: [`World::state_version`].
#[derive(Clone, Debug)]
struct State {
    held: Held,
    version: u64,
}

enum Held {
    Written(Data),
    Owed(Arc<dyn Owed>),
}

impl Held {
    fn data(&self) -> &Data {
        match self {
            Held::Written(data) => data,
            Held::Owed(owed) => owed.data(),
        }
    }
}

/// A copy holds data: the keeper goes on with the world it plays, and owes a copy nothing.
impl Clone for Held {
    fn clone(&self) -> Self {
        Held::Written(self.data().clone())
    }
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.data().fmt(f)
    }
}

impl States {
    /// Whether anything is kept under `name`.
    pub(super) fn has(&self, name: &str) -> bool {
        self.kept.contains_key(name)
    }

    /// Writes what `held` gives under `name`, once what was there is let go of.
    fn write(&mut self, name: &str, held: impl FnOnce() -> Held) -> u64 {
        let version = next_version();
        self.written = version;
        match self.kept.get_mut(name) {
            Some(state) => {
                state.held = Held::Written(Data::Bool(false));
                *state = State { held: held(), version };
            }
            None => {
                self.kept.insert(name.to_owned(), State { held: held(), version });
            }
        }
        version
    }
}

impl World {
    /// What is kept under `name` between steps: a script's `state`. `None` when nothing
    /// was ever kept under that name.
    pub fn state(&self, name: &str) -> Option<&Data> {
        self.states.kept.get(name).map(|state| state.held.data())
    }

    /// Keeps `data` under `name`, replacing what was there. It is part of every snapshot
    /// and of the checksum from now on. Returns the write's version, which
    /// [`World::state_version`] answers until the next write under `name`.
    pub fn set_state(&mut self, name: &str, data: Data) -> u64 {
        self.states.write(name, || Held::Written(data))
    }

    /// Keeps under `name` what `owed` gives, which its keeper writes down as data only when
    /// something reads it: a write as [`World::set_state`] is, with a version of its own.
    /// What was owed under the name before is let go of first, so a keeper that held on to
    /// it may use it again.
    pub fn owe_state(&mut self, name: &str, owed: impl FnOnce() -> Arc<dyn Owed>) -> u64 {
        self.states.write(name, || Held::Owed(owed()))
    }

    /// What is kept under `name`, to change in place: a write as [`World::set_state`] is,
    /// with a version of its own, for a keeper that changes one value of a large table
    /// (the screens' step clock) without making the table again.
    pub fn state_mut(&mut self, name: &str) -> Option<(&mut Data, u64)> {
        let version = next_version();
        let state = self.states.kept.get_mut(name)?;
        (state.version, self.states.written) = (version, version);
        if let Held::Owed(owed) = &state.held {
            state.held = Held::Written(owed.data().clone());
        }
        match &mut state.held {
            Held::Written(data) => Some((data, version)),
            Held::Owed(_) => None,
        }
    }

    /// The version of the last write under `name` ([`World::set_state`]), 0 when nothing
    /// was kept under it. A copy of the world keeps the versions of its states, and every
    /// write anywhere has a version no other write has, so one equal to a version kept
    /// earlier means the same write, and so the same data. Nothing observable depends on
    /// it (see the versions at the top of `world.rs`).
    pub fn state_version(&self, name: &str) -> u64 {
        if distrusted() {
            return next_version();
        }
        self.states.kept.get(name).map_or(0, |state| state.version)
    }

    /// The version of the last write of any state, under any name: while it is one kept
    /// earlier, every state is as it was then.
    pub fn states_version(&self) -> u64 {
        if distrusted() {
            return next_version();
        }
        self.states.written
    }

    /// Every kept state with its name, in name order.
    pub fn states(&self) -> impl Iterator<Item = (&str, &Data)> {
        self.states.kept.iter().map(|(name, state)| (name.as_str(), state.held.data()))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::OnceLock;

    use super::*;

    /// A keeper that counts how often it had to write its number down.
    struct Counting {
        number: f64,
        written: OnceLock<Data>,
        times: Arc<AtomicU32>,
    }

    impl Owed for Counting {
        fn data(&self) -> &Data {
            self.written.get_or_init(|| {
                self.times.fetch_add(1, Ordering::Relaxed);
                Data::Number(self.number)
            })
        }
    }

    fn owing(world: &mut World, number: f64, times: &Arc<AtomicU32>) -> u64 {
        let times = times.clone();
        world.owe_state("a", || Arc::new(Counting { number, written: OnceLock::new(), times }))
    }

    #[test]
    fn an_owed_state_is_written_once_when_read_and_never_when_nobody_reads_it() {
        let (mut world, times) = (World::new(), Arc::new(AtomicU32::new(0)));
        let versions = [1.0, 2.0, 3.0].map(|number| owing(&mut world, number, &times));
        assert!(versions.is_sorted_by(|one, next| one < next));
        assert_eq!((world.state_version("a"), world.states_version()), (versions[2], versions[2]));
        assert_eq!(times.load(Ordering::Relaxed), 0, "nothing has read it");
        let mut plain = World::new();
        plain.set_state("a", Data::Number(3.0));
        // The checksum, the state, the list of them and the size all read the one writing.
        assert_eq!(world.checksum(), plain.checksum());
        assert_eq!(world.state("a"), Some(&Data::Number(3.0)));
        assert_eq!(world.states().collect::<Vec<_>>(), plain.states().collect::<Vec<_>>());
        assert_eq!(world.bytes(), plain.bytes());
        assert_eq!(times.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_copy_of_the_world_holds_what_was_owed_when_it_was_made() {
        let (mut world, times) = (World::new(), Arc::new(AtomicU32::new(0)));
        let version = owing(&mut world, 1.0, &times);
        let copy = world.clone();
        assert_eq!((copy.state_version("a"), copy.states_version()), (version, version));
        owing(&mut world, 2.0, &times);
        assert_eq!(copy.state("a"), Some(&Data::Number(1.0)));
        assert_eq!(world.state("a"), Some(&Data::Number(2.0)));
        assert_eq!(times.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn an_owed_state_is_changed_in_place_as_a_written_one() {
        let (mut world, times) = (World::new(), Arc::new(AtomicU32::new(0)));
        let owed = owing(&mut world, 1.0, &times);
        let (data, version) = world.state_mut("a").unwrap();
        assert_eq!(*data, Data::Number(1.0));
        *data = Data::Number(5.0);
        assert!(version > owed);
        assert_eq!((world.state("a"), world.state_version("a")), (Some(&Data::Number(5.0)), version));
        assert_eq!(world.states_version(), version);
        assert!(world.state_mut("none").is_none());
    }

    #[test]
    fn a_keeper_has_its_own_back_before_it_owes_again() {
        let (mut world, times) = (World::new(), Arc::new(AtomicU32::new(0)));
        let mut mine = Arc::new(Counting { number: 1.0, written: OnceLock::new(), times });
        let first = Arc::as_ptr(&mine);
        world.owe_state("a", || mine.clone());
        assert_eq!(world.state("a"), Some(&Data::Number(1.0)));
        world.owe_state("a", || {
            let own = Arc::get_mut(&mut mine).expect("the world has let go of it");
            own.number = 2.0;
            own.written.take();
            mine.clone()
        });
        assert_eq!(world.state("a"), Some(&Data::Number(2.0)));
        assert_eq!(Arc::as_ptr(&mine), first);
    }
}
