//! Lanes that look up their row: a loop four rows at a time whose body finds another
//! part's row for each of its own (`int row = transform.Row(critter.Slot(i));`, or by a
//! `Thing`) and reads and writes that part's columns at it.
//!
//! The lookup is a whole number worked out from the counter, numbers the same for every
//! row and the world's own lists (`SlotOfRow`, `RowOfSlot`, `UsesOfSlot`), which nothing a
//! script runs can write. A turn begins with it, lane by lane in the rows' order, by the
//! one-row code, but where an index is outside its list the lane is marked and nothing
//! stops ([`Writer::address`] in `stops.rs`). The turn goes on four rows at a time only
//! when every lane's lookup was whole and every row found is inside every column it
//! reaches, which is when the one-row loop would not stop in these four rows for it;
//! else the loop leaves the four rows, and all after them, to the one-row loop, before
//! anything of the turn was written. That loop does each row whole, in order, and stops
//! on the line and row where .NET throws.
//!
//! The rows' lanes must be independent, as every loop four rows at a time is. The four
//! rows found are compared in every turn: they must be four rows, never one twice (two
//! things a part has once each), else the turn is left to the one-row loop. And the part
//! looked into may be the loop's own under another name ("One part under two names"),
//! seen before the loop as a column of each reached at the same address: then each lane
//! must have found its own row (`row == i + lane`), which the world's lists always say.
//! Neither comparison asks anything of the world being right: a list that was wrong
//! leaves the turn to the one-row loop, which does what .NET does with it.
//!
//! WebAssembly has no gather: four rows of a column at the rows found are four loads and
//! three lane inserts, and four stores of the four lanes.

use super::super::Writer;
use super::shape::{Lane, Node, Step};
use crate::fusion::emit::door::LISTS;
use crate::fusion::fold::{self, Rewrite};
use crate::fusion::tree::{Binary, Expr, Scalar, Stmt, Type};
use crate::fusion::wasm::{I32, V128};
use crate::fusion::Why;

/// What the lookup calls the counter while one lane's row is looked up: no C# name.
const LANE: &str = "#lane";
/// Four lanes each moved on by one: lane `k` takes lane `k + 1`'s, and by two.
const ROUND_ONE: [u8; 16] = [4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3];
const ROUND_TWO: [u8; 16] = [8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7];

/// A loop's lookup: the local it is given, the part looked into, and the locals a turn uses.
pub(in crate::fusion::emit) struct Look {
    name: String,
    /// The engine's own `Row` of a `Slot` or a `Thing` of the loop's part (`aligned.rs`).
    pub(super) shape: Option<super::aligned::Shape>,
    /// The lookup with its counter named [`LANE`].
    value: Expr,
    lane: u32,
    pub(super) rows: [u32; 4],
    /// The four rows as one vector, which is what `row` is in the lanes.
    pub(super) vector: u32,
    /// Set by a lane whose lookup found an index outside its list.
    fail: u32,
    /// What each row found is held below: a part's rows, or a list's own length.
    pub(super) bounds: Vec<u32>,
    /// Set before the loop: a column reached at the loop's rows is one reached at the rows found.
    pub(super) shared: u32,
    /// The columns reached at the rows found, by their address's local.
    reached: Vec<u32>,
    /// What the four-row loop reads the last byte of before it, as `cover_rows` takes them:
    /// the lists the lookup reads and the columns reached at the rows found.
    covers: Vec<(u32, u32, u32)>,
}

/// While a loop is read: its lookup. While one is written: the lane's mark.
#[derive(Default)]
pub(in crate::fusion::emit) struct Looks {
    look: Option<Look>,
    pub(in crate::fusion::emit) probe: Option<u32>,
    /// While a turn's lookup is written: the columns whose last byte the loop read.
    covering: Vec<u32>,
    /// While the twin whose rows are its own moved on is written: the local of how far.
    pub(super) by: Option<u32>,
    /// Each loop that looks up its rows: its line, and the part it looks into.
    pub(in crate::fusion::emit) lines: Vec<(u32, String)>,
    part: Option<String>,
}

impl Looks {
    /// Whether an index is the row a loop looked up.
    pub(super) fn row(&self, index: &Expr) -> bool {
        matches!((index, &self.look), (Expr::Local(at), Some(look)) if *at == look.name)
    }

    /// Whether a lane's lookup reads the column at `pointer` inside what was read before.
    pub(in crate::fusion::emit) fn covers(&self, pointer: u32) -> bool {
        self.covering.contains(&pointer)
    }

    pub(super) fn clear(&mut self) {
        (self.look, self.part) = (None, None);
    }

    /// A loop that went four rows at a time, at its line: the part it looked into, if it did.
    pub(in crate::fusion::emit) fn said(&mut self, line: u32) {
        self.lines.extend(self.part.take().map(|into| (line, into)));
    }
}

/// The counter renamed.
struct Laned<'a>(&'a str);

impl Rewrite for Laned<'_> {
    fn name(&mut self, name: &str) -> String {
        if name == self.0 { LANE } else { name }.to_owned()
    }
}

impl Writer<'_> {
    /// Whether a whole number is a lookup: it reads the world's lists at a place other than
    /// the counter, and is otherwise of numbers the same for every row, the counter, and
    /// what it declares itself (a folded `Row`'s and `Thing`'s locals), with nothing that
    /// can stop but an index into a list. `structs` are its own locals of structs.
    fn lookup(&self, counter: &str, expr: &Expr, structs: &mut Vec<String>) -> bool {
        let pure = |expr: &Expr, structs: &mut Vec<String>| self.lookup(counter, expr, structs);
        match expr {
            Expr::Const(..) | Expr::Len(..) | Expr::Rows(_) => true,
            Expr::Local(name) => {
                name == counter
                    || !self.wide.contains_key(name)
                        && !self.assigned.contains_key(name)
                        && !matches!(self.value(name), Ok((_, Type::Ref(_))))
            }
            Expr::At(_, name, index) => LISTS.contains(&name.as_str()) && pure(index, structs),
            Expr::Field(of, _) => matches!(&**of, Expr::Local(name) if structs.contains(name)),
            Expr::Conv(_, _, of) | Expr::Unary(_, _, of) => pure(of, structs),
            Expr::Binary(Binary::Div | Binary::Rem, ..) => false,
            Expr::Binary(_, _, left, right) | Expr::AndAlso(left, right) | Expr::OrElse(left, right) => {
                pure(left, structs) && pure(right, structs)
            }
            Expr::If(Type::Scalar(_), condition, yes, no) => {
                pure(condition, structs) && pure(yes, structs) && pure(no, structs)
            }
            Expr::New(_, set) => set.iter().all(|(_, value)| pure(value, structs)),
            Expr::Block(body, Some(value), _) => self.looking(counter, body, structs) && pure(value, structs),
            Expr::Body(body, Some(Type::Scalar(_))) => self.looking(counter, body, structs),
            _ => false,
        }
    }

    fn looking(&self, counter: &str, body: &[Stmt], structs: &mut Vec<String>) -> bool {
        body.iter().all(|stmt| match stmt {
            Stmt::Let(_, name, of, value) => {
                if let Type::Struct(_) = of {
                    structs.push(name.clone());
                }
                matches!(of, Type::Scalar(_) | Type::Struct(_)) && self.lookup(counter, value, structs)
            }
            Stmt::Return(_, Some(value)) => self.lookup(counter, value, structs),
            Stmt::If(_, condition, yes, no) => {
                self.lookup(counter, condition, structs)
                    && self.looking(counter, yes, structs)
                    && self.looking(counter, no, structs)
            }
            _ => false,
        })
    }

    /// Whether `value` is a loop's lookup (`lookup`), read at the top of its body.
    pub(super) fn is_lookup(&self, counter: &str, value: &Expr) -> bool {
        let mut found = Lists(counter, false);
        fold::expr(&mut found, value);
        self.under.is_none() && found.1 && self.lookup(counter, value, &mut Vec::new())
    }

    /// `int name = value;`, a loop's lookup: taken, or false with why.
    pub(super) fn looked(&mut self, counter: &str, part: &str, name: &str, value: &Expr) -> bool {
        if self.looks.look.is_some() {
            return self.not(|| Why::Twice.said(&[]));
        }
        if self.assigned.contains_key(name) {
            return self.not(|| Why::LookedWritten.said(&[name]));
        }
        let rows = [(); 4].map(|()| self.fresh(I32));
        let (lane, vector, fail, shared) =
            (self.fresh(I32), self.fresh(V128), self.fresh(I32), self.fresh(I32));
        let value = fold::expr(&mut Laned(counter), value);
        let mut read = Read(Vec::new());
        fold::expr(&mut read, &value);
        let mut covers = Vec::new();
        for (part, list) in read.0 {
            if let (Ok((pointer, element)), Ok(columns)) = (self.column(&part, &list), self.part(&part)) {
                let bound = columns.lengths.get(&list).copied().unwrap_or(columns.rows);
                let cover = (pointer, bound, super::super::shift(element));
                if !covers.contains(&cover) {
                    covers.push(cover);
                }
            }
        }
        let (bounds, reached) = (Vec::new(), Vec::new());
        let shape = self.shape(part, &value);
        self.looks.look = Some(Look {
            name: name.to_owned(),
            shape,
            value,
            lane,
            rows,
            vector,
            fail,
            bounds,
            shared,
            reached,
            covers,
        });
        self.wide.insert(name.to_owned(), (Lane::I32, vector, vector));
        true
    }

    /// A column of another part at the rows looked up: its lanes, and its rows held to it.
    pub(super) fn gathered(&mut self, part: &str, name: &str) -> Result<Option<(Lane, Node)>, String> {
        let (pointer, element) = self.column(part, name)?;
        let lane = match element {
            Scalar::F32 => Lane::F32,
            Scalar::I32 | Scalar::U32 => Lane::I32,
            _ => {
                return Ok(self
                    .no(|| Why::ColumnNoLanes.said(&[&format!("{part}.{name}"), &format!("{element:?}")])))
            }
        };
        let bound = match self.part(part)?.lengths.get(name) {
            Some(length) => *length,
            None => self.part(part)?.rows,
        };
        let look = self.looks.look.as_mut().expect("a row looked up");
        if !look.bounds.contains(&bound) {
            look.bounds.push(bound);
        }
        if !look.reached.contains(&pointer) {
            look.reached.push(pointer);
            look.covers.push((pointer, bound, 2));
        }
        self.looks.part.get_or_insert_with(|| part.to_owned());
        Ok(Some((lane, Node::Gather(pointer, element, look.rows))))
    }

    /// Once a loop's body was read: its lookup first in every turn (it reads nothing the
    /// body writes), and before the loop, whether a column it reaches at its own rows is
    /// one it reaches at the rows found.
    pub(super) fn looked_first(&mut self, part: &str, steps: &mut Vec<Step>) -> Result<(), String> {
        let Some(look) = self.looks.look.take() else { return Ok(()) };
        let mut own = Vec::new();
        steps.iter().for_each(|step| step.loads(&mut own));
        self.whole(0);
        for name in own {
            let at = self.column(part, &name)?.0;
            for reached in &look.reached {
                self.get(at);
                self.get(*reached);
                self.op(0x46);
                self.op(0x72);
            }
        }
        self.set(look.shared);
        steps.insert(0, Step::Look(Box::new(look)));
        Ok(())
    }

    /// The four rows of `rows` as one vector of whole numbers.
    pub(super) fn four_of(&mut self, rows: [u32; 4]) {
        self.get(rows[0]);
        self.simd(0x11);
        for (lane, row) in (1..).zip(&rows[1..]) {
            self.get(*row);
            self.simd(0x1C);
            self.op(lane);
        }
    }

    /// The address of row `row` of the column at `pointer`.
    pub(super) fn row_address(&mut self, pointer: u32, row: u32) {
        self.get(pointer);
        self.get(row);
        self.whole(2);
        self.op(0x74);
        self.op(0x6A);
    }

    /// Before a four-row loop that looks up its rows, once it is known to be entered: the
    /// last byte of every list its lookup reads and every column it reaches at the rows
    /// found, so that each such read inside them is covered (`stops.rs`, `cover_rows`).
    pub(in crate::fusion::emit) fn cover_looked(&mut self, i: u32, last: u32, body: &[Step]) {
        let covers =
            body.iter()
                .find_map(|step| if let Step::Look(look) = step { Some(look.covers.clone()) } else { None });
        if let Some(covers) = covers.filter(|_| self.passes.covered) {
            self.cover_rows(i, last, &covers);
        }
    }

    /// A turn's lookup: each lane's row, in the rows' order, and out of the four-row loop
    /// (to `out`) unless all four are whole, inside what they reach and independent.
    pub(super) fn look(&mut self, i: u32, look: &Look, out: u32) -> Result<(), String> {
        // In the twin: each row's row is its own moved on by `by`, found before the loop.
        if let Some(by) = self.looks.by {
            self.node(i, "", &Node::Counter, false)?;
            self.get(by);
            self.simd(0x11);
            self.simd(0xAE);
            self.set(look.vector);
            return Ok(());
        }
        self.whole(0);
        self.set(look.fail);
        if self.passes.covered {
            self.looks.covering = look.covers.iter().map(|(pointer, ..)| *pointer).collect();
        }
        for (lane, row) in (0..).zip(look.rows) {
            self.get(i);
            self.whole(lane);
            self.op(0x6A);
            self.set(look.lane);
            self.values.insert(LANE.to_owned(), (look.lane, Type::Scalar(Scalar::I32)));
            // What one lane learns is not known of the next, nor after a lookup that did not stop.
            let (known, line) = (self.sure.clone(), self.line);
            self.looks.probe = Some(look.fail);
            let looked = self.expr(&look.value);
            self.looks.probe = None;
            (self.sure, self.line) = (known, line);
            looked?;
            self.set(row);
        }
        self.looks.covering.clear();
        self.values.remove(LANE);
        self.four_of(look.rows);
        self.set(look.vector);
        // A lane is good where its row is inside everything it reaches, and is its own row
        // when the part is the loop's own under another name, or else equals no other
        // lane's (none equals the lane one or two further round). A row that reaches nothing
        // is only a number.
        if look.reached.is_empty() {
            self.get(look.fail);
            self.jump(0x0D, out);
            return Ok(());
        }
        self.get(look.vector);
        self.node(i, "", &Node::Counter, false)?;
        self.simd(0x37);
        for lanes in [ROUND_ONE, ROUND_TWO] {
            self.get(look.vector);
            self.get(look.vector);
            self.get(look.vector);
            self.simd(0x0D);
            self.code.extend_from_slice(&lanes);
            self.simd(0x37);
        }
        self.simd(0x50);
        self.simd(0x4D);
        self.whole(0);
        self.get(look.shared);
        self.op(0x6B);
        self.simd(0x11);
        self.simd(0x52);
        for bound in &look.bounds {
            self.get(look.vector);
            self.get(*bound);
            self.simd(0x11);
            self.simd(0x3A);
            self.simd(0x4E);
        }
        self.simd(0xA3);
        self.op(0x45);
        self.get(look.fail);
        self.op(0x72);
        self.jump(0x0D, out);
        Ok(())
    }
}

/// The lists an expression reads: each part and list.
struct Read(Vec<(String, String)>);

impl Rewrite for Read {
    fn after(&mut self, expr: Expr) -> Expr {
        if let Expr::At(part, name, _) = &expr {
            self.0.push((part.clone(), name.clone()));
        }
        expr
    }
}

/// Whether an expression reads the world's lists at another place than the counter.
struct Lists<'a>(&'a str, bool);

impl Rewrite for Lists<'_> {
    fn after(&mut self, expr: Expr) -> Expr {
        if let Expr::At(_, name, index) = &expr {
            self.1 |= LISTS.contains(&name.as_str()) && !matches!(&**index, Expr::Local(i) if i == self.0);
        }
        expr
    }
}

impl Step {
    /// The columns of the loop's own part it reads or writes at the counter's rows.
    fn loads(&self, own: &mut Vec<String>) {
        match self {
            Step::Hold(_, _, node) | Step::Put(_, node) | Step::Fold(_, _, node, ..) => node.loads(own),
            Step::Store(name, node) => {
                own.push(name.clone());
                node.loads(own);
            }
            Step::Scatter(_, _, _, node) => node.loads(own),
            Step::When(_, steps) => steps.iter().for_each(|step| step.loads(own)),
            Step::Changed(_) | Step::Turns(..) | Step::Look(_) => {}
        }
    }
}

impl Node {
    /// The columns of the loop's own part it reads at the counter's rows.
    fn loads(&self, into: &mut Vec<String>) {
        match self {
            Node::Load(name) => into.push(name.clone()),
            Node::One(_, of) | Node::Shift(_, of, _) | Node::Narrower(_, of, _) | Node::Each(_, of, _) => {
                of.loads(into)
            }
            Node::Two(_, left, right) => {
                left.loads(into);
                right.loads(into);
            }
            Node::Pick(yes, no, truth) => {
                yes.loads(into);
                no.loads(into);
                truth.loads(into);
            }
            Node::Counter | Node::Element(_) | Node::Get(..) | Node::Wider(..) | Node::Gather(..) => {}
        }
    }
}

/// A lookup's trees with each local and part named by its place, and its parts in order.
pub(super) fn shaped(value: &Expr) -> (String, Vec<String>) {
    struct Named(Vec<String>, Vec<String>);
    fn at(names: &mut Vec<String>, name: &str) -> usize {
        names.iter().position(|one| one == name).unwrap_or_else(|| {
            names.push(name.to_owned());
            names.len() - 1
        })
    }
    impl Rewrite for Named {
        fn name(&mut self, name: &str) -> String {
            if name == LANE {
                LANE.to_owned()
            } else {
                format!("l{}", at(&mut self.0, name))
            }
        }
        fn part(&mut self, name: &str) -> String {
            format!("p{}", at(&mut self.1, name))
        }
    }
    let mut named = Named(Vec::new(), Vec::new());
    let said = format!("{:?}", fold::expr(&mut named, value));
    (said, named.1)
}
