//! Which of the optimiser's passes run (docs/fusion-native.md, "The optimiser"). A game's
//! module has all of them; a test turns each off to hold the module with it to the module
//! without: the same answers and the same stops on the same lines, whatever runs.

/// The passes, each on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Passes {
    /// An index a loop's own bounds keep inside its array, list or span is not compared
    /// with the length again, and an address used once is not compared with none again
    /// (`emit/sure.rs`).
    pub checks: bool,
    /// An object that never leaves its method is its fields, in locals (`scalars.rs`).
    pub scalars: bool,
    /// A static field's array or list a counted loop reads and cannot write is read once,
    /// before the loop (`once.rs`).
    pub once: bool,
    /// A counted loop over a part's rows whose rows do not depend on one another is
    /// written four rows at a time (`emit/wide/`).
    pub wide: bool,
    /// One read of where a four-row loop over arrays ends, before it: its loads and stores
    /// are then marked as reached, and machine code asks nothing at each
    /// (`emit/wide/write.rs`, `csharp/covered.rs`).
    pub covered: bool,
    /// The module is the one machine code is made from (a desktop's or a phone's), not a
    /// page's. A page's engine checks every load and store whatever the module says, so
    /// what only machine code can use goes into this one alone, and a page's module is
    /// byte for byte the one without it (`game::game_for`). Not a pass to turn off: a
    /// route.
    pub machine: bool,
}

/// How many rows a chunk of a loop cut to run on threads has (`emit/wide/chunks.rs`), in
/// machine code's module: fixed, whatever the number of threads.
pub const CHUNK_ROWS: u32 = 4096;

#[cfg(test)]
thread_local! {
    /// A test's chunks of rows: fewer, so that its few rows cross many of them.
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    pub static TEST_CHUNK_ROWS: std::cell::Cell<u32> = const { std::cell::Cell::new(CHUNK_ROWS) };
}

impl Passes {
    pub const ALL: Passes =
        Passes { checks: true, scalars: true, once: true, wide: true, covered: true, machine: false };
    pub const NONE: Passes =
        Passes { checks: false, scalars: false, once: false, wide: false, covered: false, machine: false };
    /// The names `FROST_FUSION_OPT` turns passes off by.
    const NAMES: [&'static str; 5] = ["checks", "scalars", "once", "wide", "covered"];

    fn without(self, name: &str) -> Option<Passes> {
        let mut passes = self;
        match name {
            "checks" => passes.checks = false,
            "scalars" => passes.scalars = false,
            "once" => passes.once = false,
            "wide" => passes.wide = false,
            "covered" => passes.covered = false,
            _ => return None,
        }
        Some(passes)
    }

    /// What `FROST_FUSION_OPT` says to a build with its checks on, a test's: `none`, or
    /// the passes to leave out, `no-checks,no-scalars`. A released `frost` reads nothing:
    /// its modules have every pass. A word that names no pass stops the build that reads
    /// it, so that a test never runs with all of them believing it turned one off.
    pub fn said() -> Self {
        let Some(said) = std::env::var("FROST_FUSION_OPT").ok().filter(|_| cfg!(debug_assertions)) else {
            return Passes::ALL;
        };
        if said == "none" {
            return Passes::NONE;
        }
        said.split(',').filter(|word| !word.is_empty()).fold(Passes::ALL, |passes, word| {
            word.strip_prefix("no-").and_then(|name| passes.without(name)).unwrap_or_else(|| {
                panic!("FROST_FUSION_OPT: `{word}` names no pass; they are {:?}", Passes::NAMES)
            })
        })
    }

    #[cfg(test)]
    /// Every way a test compares: none of them, all, and each one left out.
    pub fn each() -> Vec<(String, Passes)> {
        let mut each = vec![("none".to_owned(), Passes::NONE), ("all".to_owned(), Passes::ALL)];
        each.extend(
            Passes::NAMES.iter().map(|name| (format!("no-{name}"), Passes::ALL.without(name).unwrap())),
        );
        // And machine code's module, run where a page's is: what it adds for machine code
        // (`emit/sure.rs`) gives the same, and stops on the same lines.
        each.push(("machine".to_owned(), Passes { machine: true, ..Passes::ALL }));
        each
    }
}

#[cfg(test)]
mod tests {
    use super::Passes;

    #[test]
    fn every_pass_has_a_name_that_turns_it_and_no_other_off() {
        let each = Passes::each();
        assert_eq!(each.len(), 3 + Passes::NAMES.len());
        assert_eq!(each.last().unwrap().1, Passes { machine: true, ..Passes::ALL });
        assert_eq!((each[0].1, each[1].1), (Passes::NONE, Passes::ALL));
        // Leaving every one of them out, one after another, leaves none.
        let none = Passes::NAMES.iter().fold(Passes::ALL, |passes, name| passes.without(name).unwrap());
        assert_eq!(none, Passes::NONE);
        for (at, name) in Passes::NAMES.iter().enumerate() {
            let (label, passes) = &each[2 + at];
            assert_eq!(label, &format!("no-{name}"));
            assert!(*passes != Passes::ALL && (Passes::NAMES.len() == 1 || *passes != Passes::NONE));
        }
        assert_eq!(Passes::ALL.without("nothing"), None);
    }
}
