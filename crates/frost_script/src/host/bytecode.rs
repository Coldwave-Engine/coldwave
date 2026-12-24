//! What Luau's compiler made of a game's texts, kept for the game loaded again: a page loads its
//! game again where a match begins, of the same files, and compiled its scripts and libraries
//! once more in the frame that did. The top level of each runs again as ever.

use std::cell::RefCell;
use std::collections::hash_map::{DefaultHasher, Entry, HashMap};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use mlua::chunk::{ChunkMode, Compiler};
use mlua::{Function, Lua, Table};

/// A text's name in the store: its length and two hashes of it.
type Key = (usize, u64, u64);

/// The compiled code of each text. A clone is the
/// same store, so a host after this one goes on with it.
#[derive(Clone, Debug, Default)]
pub struct Bytecode(Rc<RefCell<HashMap<Key, Vec<u8>>>>);

/// Whether two are the same store, whatever is in them.
impl PartialEq for Bytecode {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

fn key(source: &str) -> Key {
    let hash = |salt: u8| {
        let mut hasher = DefaultHasher::new();
        (salt, source).hash(&mut hasher);
        hasher.finish()
    };
    (source.len(), hash(0), hash(1))
}

impl super::ScriptHost {
    /// Keeps in `kept` what is compiled from now on, and takes from it what is there already:
    /// the store of the host before, or an empty one. For a game whose files cannot change. A
    /// debugger attached lets go of it, for it has everything compiled another way.
    pub fn keep_bytecode(&mut self, kept: Bytecode) {
        // Reading the globals only fails when memory runs out, and the next load says so.
        let compiler = crate::math::compiler(&self.globals).ok();
        self.context.borrow_mut().bytecode = compiler.map(|compiler| (kept, compiler));
    }

    /// Where it keeps what it compiles, if it was given a place.
    pub fn bytecode(&self) -> Option<Bytecode> {
        self.context.borrow().bytecode.as_ref().map(|(kept, _)| kept.clone())
    }
}

/// `source` as a function that errors call `name`, in `environment` (none: the globals), which
/// it is loaded in, for Luau looks up there what the text names. Its code is taken from `kept`,
/// or made and kept there. A text that does not compile is Luau's to refuse, in its own words.
pub(crate) fn function(
    lua: &Lua,
    kept: Option<&(Bytecode, Compiler)>,
    (name, source): (&str, &str),
    environment: Option<Table>,
) -> mlua::Result<Function> {
    let mut code = None;
    if let Some((Bytecode(texts), compiler)) = kept {
        code = match texts.borrow_mut().entry(key(source)) {
            Entry::Occupied(kept) => Some(kept.get().clone()),
            Entry::Vacant(new) => compiler.compile(source).ok().map(|code| new.insert(code).clone()),
        };
    }
    let chunk = match code {
        Some(code) => lua.load(code).set_mode(ChunkMode::Binary),
        None => lua.load(source.as_bytes().to_vec()),
    };
    let chunk = chunk.set_name(format!("={name}"));
    match environment {
        Some(environment) => chunk.set_environment(environment).into_function(),
        None => chunk.into_function(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScriptHost;
    use frost_core::World;

    const KIT: &str = "return { twice = function(n) return n * 2 end }";
    const MAIN: &str =
        "local kit = library('kit.luau')\nstate.at = kit.twice(4) + math.floor(2.5)\nfunction step() end";

    fn loaded(kept: Option<Bytecode>) -> ScriptHost {
        let mut host = ScriptHost::new();
        if let Some(kept) = kept {
            host.keep_bytecode(kept);
        }
        host.add_library("kit.luau", KIT).unwrap();
        host.load("main.luau", MAIN).unwrap();
        host
    }

    fn state(host: &mut ScriptHost) -> String {
        let mut world = World::default();
        host.keep(&mut world).unwrap();
        format!("{:?}", world.checksum())
    }

    #[test]
    fn a_host_after_another_runs_what_that_one_compiled() {
        let plain = state(&mut loaded(None));
        let mut first = loaded(Some(Bytecode::default()));
        let kept = first.bytecode().unwrap();
        assert_eq!((kept.0.borrow().len(), state(&mut first)), (2, plain.clone()));
        assert_eq!(state(&mut loaded(Some(kept.clone()))), plain);
        assert_eq!(kept.0.borrow().len(), 2, "nothing was compiled again");
        // Another library's code in the place of this one's is what runs: it is taken from there.
        let other = Compiler::new().compile("return { twice = function() return 0 end }").unwrap();
        kept.0.borrow_mut().insert(key(KIT), other);
        assert_ne!(state(&mut loaded(Some(kept))), plain);
    }

    #[test]
    fn a_mistake_is_told_as_it_is_with_nothing_kept() {
        let told = |kept: bool, text: &str| {
            let mut host = ScriptHost::new();
            if kept {
                host.keep_bytecode(Bytecode::default());
            }
            let again = [host.load("main.luau", text), host.load("main.luau", text)];
            again.map(|told| told.unwrap_err().to_string())
        };
        for text in ["local a =\nfunction (", "local a = 1\nerror('no')", "nothing.at = 1"] {
            assert_eq!(told(true, text), told(false, text));
        }
    }
}
