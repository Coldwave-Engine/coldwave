//! A module's structs by their names. A value's place in memory is worked out from its
//! struct's fields wherever it is read or written, and a big game's module has thousands
//! of structs: looked for one by one, they were two thirds of emitting 300 scripts.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use super::tree::{Module, Struct};

/// Where each struct of a module is, by its name. Worked out again whenever a lookup finds
/// it does not fit the structs as they are (one added, renamed or moved since), so a
/// lookup answers what a search of them in order answers: the first of that name.
#[derive(Default)]
pub struct Named(Mutex<HashMap<String, usize>>);

impl Module {
    /// The struct called `name`, if the module has one.
    pub fn structure(&self, name: &str) -> Option<&Struct> {
        let mut by = self.named.0.lock().unwrap_or_else(PoisonError::into_inner);
        // Every name once (no two structs of a name), and this one where it says.
        let fits = |by: &HashMap<String, usize>| {
            by.len() == self.structs.len()
                && by.get(name).is_some_and(|at| self.structs.get(*at).is_some_and(|one| one.name == name))
        };
        if !fits(&by) {
            *by = self.structs.iter().enumerate().rev().map(|(at, one)| (one.name.clone(), at)).collect();
        }
        by.get(name).map(|at| &self.structs[*at]).filter(|one| one.name == name)
    }
}

/// A module made again from another is looked up afresh.
impl Clone for Named {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// What two modules are does not depend on what was looked up in them.
impl PartialEq for Named {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for Named {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Named")
    }
}

#[cfg(test)]
mod tests {
    use crate::fusion::{read, text};

    #[test]
    fn a_struct_is_found_by_its_name_after_any_change_to_the_structs() {
        let mut module = read::read(&text::parse("(struct A (X i32)) (struct B (Y f64))").unwrap()).unwrap();
        assert_eq!(module.structure("B").unwrap().fields[0].0, "Y");
        assert!(module.structure("C").is_none());
        // Renamed, added to and turned round: each lookup sees the structs as they are.
        module.structs[1].name = "C".to_owned();
        assert!(module.structure("B").is_none());
        assert_eq!(module.structure("C").unwrap().fields[0].0, "Y");
        let mut more = read::read(&text::parse("(struct B (Z i32))").unwrap()).unwrap();
        module.structs.append(&mut more.structs);
        assert_eq!(module.structure("B").unwrap().fields[0].0, "Z");
        module.structs.reverse();
        assert_eq!(module.structure("A").unwrap().fields[0].0, "X");
        // Two of one name: the first, as a search in order finds.
        module.structs.push(module.structs[0].clone());
        module.structs[3].fields[0].0 = "W".to_owned();
        assert_eq!(module.structure("B").unwrap().fields[0].0, "Z");
    }
}
