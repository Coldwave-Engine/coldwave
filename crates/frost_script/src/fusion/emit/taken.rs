//! A struct copied out of memory into a name (`let Foe foe = foes[i]`, the name of a
//! `foreach`, the item of a query): only the numbers of it that the method uses are loaded.
//! The C compiler cannot leave the others out, since each load is held to the memory's end.
//!
//! Which are used is what the method's trees say of the name, wherever they say it: a place
//! in it (`foe.At.X`) is that field alone, and the name with no field after it is all of
//! it. What is not loaded no tree names, so nothing can tell what its local holds. The
//! element is still found, so an index outside its array, an object that is none and a list
//! that changed stop the step where they did. Two names spelled alike in one method count
//! as one, which only loads more.
use std::collections::HashMap;

use super::{places::Place, *};
use crate::fusion::rewrite;

/// The places used of each name of a method: the name and the fields after it.
#[derive(Default)]
pub(super) struct Taken(HashMap<String, Vec<Vec<String>>>);

/// The name a place is in and the fields to it, if it is a name or a field of one.
fn path(of: &Expr) -> Option<(&str, Vec<&str>)> {
    match of {
        Expr::Local(name) => Some((name, Vec::new())),
        Expr::Field(of, field) => {
            let (name, mut fields) = path(of)?;
            fields.push(field);
            Some((name, fields))
        }
        _ => None,
    }
}

impl Taken {
    pub(super) fn of(function: &Function) -> Self {
        let mut uses: HashMap<(&str, Vec<&str>), i32> = HashMap::new();
        rewrite::each(&function.body, &mut |seen| {
            let Some((name, fields)) = path(seen) else { return };
            // The walk gave what this is a field of just before: that was no use of all of it.
            if let Some((_, before)) = fields.split_last() {
                *uses.entry((name, before.to_vec())).or_default() -= 1;
            }
            *uses.entry((name, fields)).or_default() += 1;
        });
        let mut taken = Self::default();
        for ((name, fields), _) in uses.into_iter().filter(|(_, times)| *times > 0) {
            let fields = fields.into_iter().map(str::to_owned).collect();
            taken.0.entry(name.to_owned()).or_default().push(fields);
        }
        taken
    }
}

impl Writer<'_> {
    /// Loads `of` into new locals under `name`, and says the first: the used numbers alone
    /// when it is a struct in memory.
    pub(super) fn take(&mut self, name: &str, place: &Place) -> Result<u32, String> {
        let (Place::Locals(_, of) | Place::Memory(_, _, of, _)) = place;
        let (Place::Memory(local, offset, _, reach), Type::Struct(_), true) =
            (place, of, self.passes.scalars)
        else {
            self.read(place)?;
            return self.park(of);
        };
        let all = leaves(self.module, of)?;
        let mut used = vec![false; all.len()];
        for fields in self.taken.0.get(name).into_iter().flatten() {
            let (mut first, mut held) = (0, of.clone());
            for one in fields {
                let Type::Struct(inside) = &held else { break };
                let (before, _, kind) = field(self.module, inside, one)?;
                (first, held) = (first + before as usize, kind);
            }
            let many = leaves(self.module, &held)?.len();
            used[first..first + many].fill(true);
        }
        let first = (self.params.len() + self.locals.len()) as u32;
        for (_, scalar) in &all {
            self.fresh(kind(*scalar));
        }
        for (at, (further, scalar)) in (first..).zip(&all).filter(|(at, _)| used[(at - first) as usize]) {
            self.read(&Place::Memory(*local, offset + further, Type::Scalar(*scalar), reach.clone()))?;
            self.set(at);
        }
        Ok(first)
    }
}
