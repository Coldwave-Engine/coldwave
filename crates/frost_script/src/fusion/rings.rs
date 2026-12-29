//! Which types can come to hold one another round and round: a class with a field of its own
//! type, two classes that name each other, a class whose list, array, struct or dictionary
//! holds it. Objects of such types hold one another as deep as a game likes to go. What walks
//! them (`kept.rs`, `collect.rs`) has one function for each type, and on such a ring those
//! would call one another as deep as the objects go; there it keeps what is still to be
//! walked itself (`kept/deep.rs`, `collect/deep.rs`), and every other type, which can only
//! lead as deep as the types themselves do, is walked by plain calls.
use std::collections::HashMap;

use super::kept::{word, Kinds};
use super::tree::{Module, Type};

/// The types on a ring, as the trees write them, each with the number of its ring.
#[derive(Default)]
pub(super) struct Rings(HashMap<String, usize>);

/// What finds them: Tarjan's strongly connected components, over what each type holds.
struct Finder<'a> {
    module: &'a Module,
    kinds: &'a dyn Fn(&str) -> Kinds,
    /// Each type met: its place in the order met, and the earliest it leads back to.
    met: HashMap<String, (usize, usize)>,
    /// The types met whose ring is not known yet.
    open: Vec<String>,
    rings: Rings,
    count: usize,
}

impl Rings {
    /// The rings among the types these come to hold; `kinds` the numbered classes an object
    /// of a class above or below another may be of.
    pub(super) fn of<'a>(
        module: &Module,
        roots: impl Iterator<Item = &'a Type>,
        kinds: &dyn Fn(&str) -> Kinds,
    ) -> Self {
        let (met, open) = (HashMap::new(), Vec::new());
        let mut finder = Finder { module, kinds, met, open, rings: Rings::default(), count: 0 };
        for root in roots {
            finder.visit(root);
        }
        finder.rings
    }

    /// The ring a type is on.
    pub(super) fn ring(&self, of: &Type) -> Option<usize> {
        if self.0.is_empty() || matches!(of, Type::Scalar(_) | Type::Str) {
            return None;
        }
        self.0.get(&word(of)).copied()
    }

    pub(super) fn any(&self) -> bool {
        !self.0.is_empty()
    }
}

impl Finder<'_> {
    /// Meets a type and what it holds, and says the earliest type met it leads back to.
    fn visit(&mut self, of: &Type) -> usize {
        let key = word(of);
        if let Some((_, back)) = self.met.get(&key) {
            return if self.open.contains(&key) { *back } else { usize::MAX };
        }
        let at = self.met.len();
        self.met.insert(key.clone(), (at, at));
        self.open.push(key.clone());
        let (mut back, mut itself) = (at, false);
        for held in self.held(of) {
            itself |= held == *of;
            back = back.min(self.visit(&held));
            self.met.insert(key.clone(), (at, back));
        }
        if back == at {
            let from = self.open.iter().position(|open| *open == key).expect("opened above");
            let ring = self.open.split_off(from);
            if ring.len() > 1 || itself {
                self.count += 1;
                self.rings.0.extend(ring.into_iter().map(|of| (of, self.count)));
            }
        }
        back
    }

    /// The types a value of this one holds.
    fn held(&self, of: &Type) -> Vec<Type> {
        let fields = |name: &str| {
            let held = self.module.structure(name).into_iter().flat_map(|one| &one.fields);
            held.map(|(_, of)| of.clone()).filter(|of| !matches!(of, Type::Scalar(_) | Type::Str))
        };
        match of {
            Type::Scalar(_) | Type::Str => Vec::new(),
            Type::Array(of) | Type::List(of) | Type::Span(of) | Type::Ref(of) => vec![(**of).clone()],
            Type::Object(name) if numbered(self.module, name) => {
                (self.kinds)(name).iter().flat_map(|(class, _)| fields(class)).collect()
            }
            Type::Struct(name) | Type::Object(name) => fields(name).collect(),
        }
    }
}

/// Whether an object keeps the number of its class in its first field.
pub(super) fn numbered(module: &Module, name: &str) -> bool {
    module.structure(name).is_some_and(|one| one.fields.first().is_some_and(|(field, _)| field == "class.id"))
}

#[cfg(test)]
mod tests {
    use super::{HashMap, Kinds, Module, Rings, Type};
    use crate::fusion::{collect, fold, kept, read, text};

    /// A room through its walls and a table, a node through itself, and a line of classes:
    /// each leads back to itself, and so do its array and its struct; nothing else does.
    const TREES: &str = "(struct Pt (X f32))
(struct Pair (Left Room) (At Pt))
(class Room (Id i32) (Walls Pair[]) (Name str))
(class Node (Next Node))
(class Shop (Rooms Room[+]) (First Node) (Prices i32[]))
(class Up (class.id i32))
(class Low (class.id i32) (Above Up))
(static S.shop Shop)
(static S.up Up)
";

    fn module() -> (Module, Kinds) {
        let mut module = read::read(&text::parse(TREES).unwrap()).unwrap();
        let own = read::read(&text::parse(TREES).unwrap()).unwrap();
        fold::objects_of(&mut module, &own);
        (module, vec![("Up".to_owned(), 0), ("Low".to_owned(), 1)])
    }

    #[test]
    fn a_type_that_can_come_to_hold_itself_is_on_a_ring_and_no_other_is() {
        let (module, kinds) = module();
        let rings = Rings::of(&module, module.statics.iter().map(|(_, of)| of), &|_| kinds.clone());
        let object = |name: &str| rings.ring(&Type::Object(name.to_owned()));
        let pair = Type::Struct("Pair".to_owned());
        let room = object("Room").expect("through its walls");
        assert_eq!(rings.ring(&pair), Some(room));
        assert_eq!(rings.ring(&Type::Array(Box::new(pair))), Some(room));
        let node = object("Node").expect("through itself");
        // An `Up` may be a `Low`, which holds an `Up`.
        let up = object("Up").expect("through the class below it");
        assert!(room != node && node != up && up != room);
        assert_eq!((object("Shop"), rings.ring(&Type::Struct("Pt".to_owned()))), (None, None));
        assert_eq!(rings.ring(&Type::List(Box::new(Type::Object("Room".to_owned())))), None);
    }

    /// What hands the static fields out, makes them again and collects them comes to no call
    /// of itself, whatever their types: how deep a game's objects go is no depth of calls.
    #[test]
    fn no_function_of_the_walks_comes_to_call_itself() {
        let (mut module, kinds) = module();
        let statics = module.statics.clone();
        assert!(kept::add(&mut module, "", &statics, &kinds, (1, &[])).unwrap().is_some());
        assert!(collect::add(&mut module, &[(String::new(), kinds)]).unwrap());
        let calls: HashMap<_, _> =
            module.functions.iter().map(|one| (one.name.as_str(), fold::calls(one))).collect();
        assert!(calls.len() > 20, "{calls:?}");
        for from in calls.keys() {
            let (mut met, mut next) = (vec![], calls[from].clone());
            while let Some(name) = next.pop() {
                assert_ne!(name, *from, "it comes to call itself");
                if !met.contains(&name) {
                    met.push(name);
                    next.extend(calls.get(name).into_iter().flatten());
                }
            }
        }
    }
}
