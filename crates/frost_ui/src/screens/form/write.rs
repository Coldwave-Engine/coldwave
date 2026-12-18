//! The form written: each screen's program as a piece numbered alone (`piece`), which
//! `assemble.rs` puts together as the whole program's text form. Tools only: a
//! player reads the form (`form::read`), never writes it.

pub use super::assemble::{assemble, Assembled};
use std::rc::Rc;

use super::{Expr, Func, Known, Lib, Op, Program, Reach, Stmt};
use super::{OPS, ST_BACK, ST_DO, ST_EACH, ST_IF, ST_LOCAL, ST_RETURN};
use super::{
    X_AND, X_BIN, X_CALL, X_COMPONENT, X_FALSE, X_FUNC, X_IF, X_INDEX, X_KONST, X_LEN, X_LIB, X_LIST,
};
use super::{X_NEG, X_NIL, X_NOT, X_NUM, X_OR, X_RECORD, X_SLOT, X_STR, X_TRUE};

/// A hash for the compiler's strings and numbers, eight bytes a step: for tables that are
/// never walked in their order, so no answer depends on it.
#[derive(Default)]
pub struct Quick(u64);

impl std::hash::Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let (chunks, rest) = bytes.as_chunks::<8>();
        for chunk in chunks {
            self.write_u64(u64::from_le_bytes(*chunk));
        }
        let mut last = [0u8; 8];
        last[..rest.len()].copy_from_slice(rest);
        self.write_u64(u64::from_le_bytes(last) ^ (rest.len() as u64) << 59);
    }

    fn write_u8(&mut self, n: u8) {
        self.write_u64(u64::from(n));
    }

    fn write_u16(&mut self, n: u16) {
        self.write_u64(u64::from(n));
    }

    fn write_u32(&mut self, n: u32) {
        self.write_u64(u64::from(n));
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

type Map<K, V> = std::collections::HashMap<K, V, std::hash::BuildHasherDefault<Quick>>;

/// What a word of a piece names, for its renumbering in the whole program.
#[derive(Clone, Copy, Debug)]
pub(super) enum Mark {
    /// A string above an expression's five bits (`X_STR | s << 5`).
    Str,
    /// A string, the whole word.
    StrWord,
    /// A props key among a binding's dependencies (`s << 2 | 1`).
    Dep,
    /// A number above an expression's five bits.
    Num,
    /// A constant above an expression's five bits.
    Konst,
    /// A function above an expression's five bits.
    Func,
    /// A function, the whole word.
    FuncWord,
    /// A component above an expression's five bits.
    Component,
    /// A component, the whole word.
    ComponentWord,
    /// A place in the code, the whole word.
    Code,
    /// The dependencies that follow, this many: sorted again once renumbered.
    Sort(u32),
}

/// Words with what each marked one names.
#[derive(Clone, Debug, Default)]
pub(super) struct Words {
    pub(super) w: Vec<u32>,
    pub(super) marks: Vec<(u32, Mark)>,
}

impl Words {
    fn push(&mut self, word: u32) {
        self.w.push(word);
    }

    fn mark(&mut self, word: u32, mark: Mark) {
        self.marks.push((self.w.len() as u32, mark));
        self.w.push(word);
    }

    /// `other` at the end of these words: where it starts.
    fn append(&mut self, other: &Words) -> u32 {
        let start = self.w.len() as u32;
        self.marks.extend(other.marks.iter().map(|(at, mark)| (at + start, *mark)));
        self.w.extend_from_slice(&other.w);
        start
    }
}

/// A part of a piece written in one go, in the program's order: its code put apart, its
/// functions' headers, its words in the header, and the strings and numbers it uses
/// first (the piece's numbers of them, in order of first use).
#[derive(Clone, Debug, Default)]
pub(super) struct Unit {
    pub(super) out: Words,
    pub(super) funcs: Words,
    pub(super) count: u32,
    pub(super) head: Words,
    pub(super) strs: Vec<u32>,
    pub(super) nums: Vec<u32>,
}

/// A screen's part of a program, written as if it were all of it (`piece`): what
/// `assemble` needs to put it in the whole program's form without writing it again.
#[derive(Clone, Debug, Default)]
pub struct Piece {
    /// Its strings: the text, or the component (by its number among the piece's own
    /// names) whose name in the program it is.
    pub(super) strs: Vec<(Rc<str>, Option<u16>)>,
    pub(super) nums: Vec<f64>,
    /// Its constants, and those of them that are literal tables with their hash.
    pub(super) konsts: Unit,
    pub(super) konst_count: u32,
    pub(super) literals: Vec<(u32, u64, Expr)>,
    /// The tables made constants, each with its hash and its code.
    pub(super) tables: Vec<(u64, Expr, Unit)>,
    pub(super) components: Unit,
    pub(super) component_count: u32,
    pub(super) screens: Unit,
    pub(super) screen_count: u32,
}

struct Writer<'a> {
    strs: Vec<(Rc<str>, Option<u16>)>,
    nums: Vec<f64>,
    /// Where each string and number (by its bits) is in `strs` and `nums`.
    str_at: Map<(&'a str, Option<u16>), u32>,
    num_at: Map<u64, u32>,
    /// The unit each string and number was last used in, to note its first use there.
    str_unit: Vec<u32>,
    num_unit: Vec<u32>,
    unit_number: u32,
    unit: Unit,
    /// What is being written now.
    code: Words,
    /// The piece's own component names: a string that names one is that component's.
    names: &'a [Rc<str>],
    /// Words written apart before, emptied, kept for the next to be written apart.
    spare: Vec<Words>,
}

impl<'a> Writer<'a> {
    fn named(&mut self, text: &'a Rc<str>, component: Option<u16>) -> u32 {
        let at = match self.str_at.get(&(&**text, component)) {
            Some(at) => *at,
            None => {
                let at = self.strs.len() as u32;
                self.strs.push((Rc::clone(text), component));
                self.str_at.insert((text, component), at);
                self.str_unit.push(u32::MAX);
                at
            }
        };
        if self.str_unit[at as usize] != self.unit_number {
            self.str_unit[at as usize] = self.unit_number;
            self.unit.strs.push(at);
        }
        at
    }

    fn s(&mut self, text: &'a Rc<str>) -> u32 {
        self.named(text, None)
    }

    /// A component's name, as the program names it.
    fn component_name(&mut self, text: &'a Rc<str>) -> u32 {
        let own = self.names.iter().position(|name| name == text).map(|at| at as u16);
        self.named(text, own)
    }

    fn n(&mut self, n: f64) -> u32 {
        let at = match self.num_at.get(&n.to_bits()) {
            Some(at) => *at,
            None => {
                let at = self.nums.len() as u32;
                self.nums.push(n);
                self.num_at.insert(n.to_bits(), at);
                self.num_unit.push(u32::MAX);
                at
            }
        };
        if self.num_unit[at as usize] != self.unit_number {
            self.num_unit[at as usize] = self.unit_number;
            self.unit.nums.push(at);
        }
        at
    }

    /// The unit written so far, a new one begun.
    fn next_unit(&mut self) -> Unit {
        self.unit_number += 1;
        std::mem::take(&mut self.unit)
    }

    /// A part that may be passed over: its length first.
    fn sized(&mut self, part: impl FnOnce(&mut Self)) {
        let at = self.code.w.len();
        self.code.push(0);
        part(self);
        self.code.w[at] = (self.code.w.len() - at - 1) as u32;
    }

    fn exprs(&mut self, es: &'a [Expr]) {
        self.code.push(es.len() as u32);
        es.iter().for_each(|e| self.expr(e));
    }

    fn expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Nil => self.code.push(X_NIL),
            Expr::Bool(true) => self.code.push(X_TRUE),
            Expr::Bool(false) => self.code.push(X_FALSE),
            Expr::Num(n) => {
                let n = self.n(*n);
                self.code.mark(X_NUM | n << 5, Mark::Num);
            }
            Expr::Str(s) => {
                let s = self.s(s);
                self.code.mark(X_STR | s << 5, Mark::Str);
            }
            Expr::Slot(at) => self.code.push(X_SLOT | u32::from(*at) << 5),
            Expr::Konst(at) => self.code.mark(X_KONST | u32::from(*at) << 5, Mark::Konst),
            Expr::Index(t, k) => {
                self.code.push(X_INDEX);
                self.expr(t);
                self.expr(k);
            }
            Expr::Call(f, args) => {
                self.code.push(X_CALL);
                self.expr(f);
                self.exprs(args);
            }
            // `R.hide(prefix, "Row")` names a component of the screen.
            Expr::Lib(Lib::Hide, args) if matches!(args.get(1), Some(Expr::Str(_))) => {
                self.code.push(X_LIB | (Lib::Hide as u32) << 5);
                self.code.push(args.len() as u32);
                for (at, arg) in args.iter().enumerate() {
                    match arg {
                        Expr::Str(name) if at == 1 => {
                            let s = self.component_name(name);
                            self.code.mark(X_STR | s << 5, Mark::Str);
                        }
                        arg => self.expr(arg),
                    }
                }
            }
            Expr::Lib(lib, args) => {
                self.code.push(X_LIB | (*lib as u32) << 5);
                self.exprs(args);
            }
            Expr::Component(at, args) => {
                self.code.mark(X_COMPONENT | u32::from(*at) << 5, Mark::Component);
                self.exprs(args);
            }
            Expr::Not(a) => self.one(X_NOT, a),
            Expr::Neg(a) => self.one(X_NEG, a),
            Expr::Len(a) => self.one(X_LEN, a),
            Expr::Bin(op @ (Op::And | Op::Or), a, b) => {
                self.code.push(if *op == Op::And { X_AND } else { X_OR });
                self.expr(a);
                self.sized(|w| w.expr(b));
            }
            Expr::Bin(op, a, b) => {
                let op = OPS.iter().position(|o| o == op).unwrap_or(0) as u32;
                self.code.push(X_BIN | op << 5);
                self.expr(a);
                self.expr(b);
            }
            Expr::If(c, a, b) => {
                self.code.push(X_IF);
                self.expr(c);
                self.sized(|w| w.expr(a));
                self.sized(|w| w.expr(b));
            }
            Expr::List(items) => {
                self.code.push(X_LIST);
                self.exprs(items);
            }
            Expr::Record(fields) => {
                self.code.push(X_RECORD | (fields.len() as u32) << 5);
                for (key, value) in fields {
                    let key = self.s(key);
                    self.code.mark(key, Mark::StrWord);
                    self.expr(value);
                }
            }
            Expr::Func(f) => {
                let f = self.func(f);
                self.code.mark(X_FUNC | f << 5, Mark::Func);
            }
        }
    }

    fn one(&mut self, word: u32, a: &'a Expr) {
        self.code.push(word);
        self.expr(a);
    }

    /// Code written apart and put at the end of the unit's code: where it starts.
    fn apart(&mut self, part: impl FnOnce(&mut Self)) -> u32 {
        let fresh = self.spare.pop().unwrap_or_default();
        let around = std::mem::replace(&mut self.code, fresh);
        part(self);
        let mut made = std::mem::replace(&mut self.code, around);
        let start = self.unit.out.append(&made);
        made.w.clear();
        made.marks.clear();
        self.spare.push(made);
        start
    }

    /// A function's header among the unit's functions, its body in the code: its number.
    fn func(&mut self, f: &'a Func) -> u32 {
        self.header(f, |w| w.stmts(&f.body))
    }

    /// A component's function: its body as bindings (`Writer::bindings`).
    fn component(&mut self, f: &'a Func, known: &Known) -> u32 {
        self.header(f, |w| w.bindings(f, known))
    }

    fn header(&mut self, f: &'a Func, body: impl FnOnce(&mut Self)) -> u32 {
        let start = self.apart(body);
        let end = self.unit.out.w.len() as u32;
        let funcs = &mut self.unit.funcs;
        funcs.push(f.captures.len() as u32);
        funcs.w.extend(f.captures.iter().map(|c| u32::from(*c)));
        funcs.w.extend([u32::from(f.params), u32::from(f.slots)]);
        funcs.mark(start, Mark::Code);
        funcs.push(end - start);
        self.unit.count += 1;
        self.unit.count - 1
    }

    fn stmts(&mut self, body: &'a [Stmt]) {
        for stmt in body {
            match stmt {
                Stmt::Local(at, e) => {
                    self.code.push(ST_LOCAL | u32::from(*at) << 3);
                    self.expr(e);
                }
                Stmt::Do(e) => {
                    self.code.push(ST_DO);
                    self.expr(e);
                }
                Stmt::Return(None) => self.code.push(ST_RETURN),
                Stmt::Return(Some(e)) => {
                    self.code.push(ST_BACK);
                    self.expr(e);
                }
                Stmt::If(c, then, other) => {
                    self.code.push(ST_IF);
                    self.expr(c);
                    self.sized(|w| w.stmts(then));
                    self.sized(|w| w.stmts(other));
                }
                Stmt::Each(at, item, list, body) => {
                    self.code.w.extend([ST_EACH | u32::from(*at) << 3, u32::from(*item)]);
                    self.expr(list);
                    self.sized(|w| w.stmts(body));
                }
            }
        }
    }

    /// A component's body as bindings: how many statements, then each statement of its top
    /// led by what the runtime needs to run it alone (`memo.rs`): a head word (how many
    /// dependencies, above whether it runs whenever its component is not replayed whole),
    /// the dependencies, and the statement, sized.
    fn bindings(&mut self, f: &'a Func, known: &Known) {
        self.code.push(f.body.len() as u32);
        // Which top statement gave each slot its value.
        let mut by_slot: Vec<Option<u32>> = vec![None; usize::from(f.slots)];
        let plain = f.captures.is_empty() && f.params == 3;
        let mut r = Reach::default();
        let mut deps: Vec<u32> = Vec::new();
        for (i, stmt) in f.body.iter().enumerate() {
            r.clear();
            r.stmt(stmt, known, true);
            deps.clear();
            let mut any = r.whole;
            for slot in &r.slots {
                match slot {
                    0 => any = true,
                    1 | 2 => {}
                    s => {
                        if let Some(Some(j)) = by_slot.get(usize::from(*s)) {
                            deps.push(j << 2);
                        }
                    }
                }
            }
            if any {
                deps.push(2);
            } else {
                for key in r.props.iter().copied() {
                    let key = self.s(key);
                    deps.push(key << 2 | 1);
                }
            }
            deps.sort_unstable();
            deps.dedup();
            let eager = r.eager || !plain;
            self.code.push((deps.len() as u32) << 1 | u32::from(eager));
            let keys = deps.iter().filter(|dep| *dep & 3 == 1).count();
            for dep in &deps {
                if dep & 3 == 1 {
                    self.code.mark(*dep, Mark::Dep);
                } else {
                    self.code.push(*dep);
                }
            }
            if keys > 0 {
                // Renumbered keys may stand in another order among the statements' numbers.
                let at = self.code.w.len() - deps.len();
                self.code.marks.push((at as u32, Mark::Sort(deps.len() as u32)));
            }
            self.sized(|w| w.stmts(std::slice::from_ref(stmt)));
            if let Stmt::Local(at, _) = stmt {
                by_slot[usize::from(*at)] = Some(i as u32);
            }
        }
    }

    fn names(&mut self, list: &'a [Rc<str>]) {
        self.unit.head.push(list.len() as u32);
        for name in list {
            let s = self.s(name);
            self.unit.head.mark(s, Mark::StrWord);
        }
    }
}

/// Whether a value is written out whole: no name, call or function in it.
pub fn literal(e: &Expr) -> bool {
    match e {
        Expr::Nil | Expr::Bool(_) | Expr::Num(_) | Expr::Str(_) => true,
        Expr::List(items) => items.iter().all(literal),
        Expr::Record(fields) => fields.iter().all(|(_, v)| literal(v)),
        _ => false,
    }
}

/// A hash of a literal value, the same for any two that are `==` (0 and -0 alike).
fn hash(e: &Expr) -> u64 {
    use std::hash::{Hash, Hasher};
    fn feed(e: &Expr, h: &mut Quick) {
        match e {
            Expr::Nil => 0u8.hash(h),
            Expr::Bool(b) => (1u8, b).hash(h),
            Expr::Num(n) => (2u8, if *n == 0.0 { 0 } else { n.to_bits() }).hash(h),
            Expr::Str(s) => (3u8, &**s).hash(h),
            Expr::List(items) => {
                (4u8, items.len()).hash(h);
                items.iter().for_each(|item| feed(item, h));
            }
            Expr::Record(fields) => {
                (5u8, fields.len()).hash(h);
                for (k, v) in fields {
                    (**k).hash(h);
                    feed(v, h);
                }
            }
            _ => 6u8.hash(h),
        }
    }
    let mut h = Quick::default();
    feed(e, &mut h);
    h.finish()
}

/// What a piece's constants are to its components' bindings (`Known`): worked out once a
/// piece, for each component written alone (`alone`).
pub struct Konsts(Known);

impl std::fmt::Debug for Konsts {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Konsts({} constants)", self.0.pure.len())
    }
}

/// The constants of a piece known for its components' bindings, handed back as they were.
pub fn konsts(konsts: Vec<Expr>) -> (Konsts, Vec<Expr>) {
    let mut program = Program { konsts, ..Program::default() };
    let known = Known::of(&program);
    (Konsts(known), std::mem::take(&mut program.konsts))
}

/// Whether a component reads its props as a whole (`Known::whole`): its own alone.
pub fn whole(f: &Func, konsts: &Konsts) -> bool {
    let mut r = Reach::default();
    f.body.iter().for_each(|s| r.stmt(s, &konsts.0, true));
    r.slots.contains(&0) || r.whole
}

/// A component written alone, numbered as if it were all of its piece: its strings and
/// numbers its own from 0 in order of first use, its components by its own numbers (the
/// caller's `whole` is each one's), its tables after the piece's own constants by its own
/// numbers. `piece` places it among the others, renumbering only its marked words, so a
/// component that did not change is not written again.
#[derive(Debug, Default)]
pub struct Alone {
    unit: Unit,
    strs: Vec<(Rc<str>, Option<u16>)>,
    nums: Vec<f64>,
}

/// A writer of a piece or of one component, with the piece's own component names.
fn writer(names: &[Rc<str>]) -> Writer<'_> {
    Writer {
        strs: Vec::new(),
        nums: Vec::new(),
        str_at: Default::default(),
        num_at: Default::default(),
        str_unit: Vec::new(),
        num_unit: Vec::new(),
        unit_number: 0,
        unit: Unit::default(),
        code: Words::default(),
        names,
        spare: Vec::new(),
    }
}

/// A component written alone (`Alone`): its name, function and root nodes, the piece's
/// constants, whether each component it numbers reads its props whole, and the piece's own
/// component names.
pub fn alone(
    name: &Rc<str>,
    f: &Func,
    roots: &[Rc<str>],
    konsts: &Konsts,
    whole: &[bool],
    names: &[Rc<str>],
) -> Alone {
    let known = Known { pure: konsts.0.pure.clone(), makes: konsts.0.makes.clone(), whole: whole.to_vec() };
    let mut w = writer(names);
    let named = w.component_name(name);
    w.unit.head.mark(named, Mark::StrWord);
    w.names(roots);
    let f = w.component(f, &known);
    w.unit.head.mark(f, Mark::FuncWord);
    let strs = w.strs.iter().map(|(text, own)| (Rc::clone(text), *own)).collect();
    Alone { unit: std::mem::take(&mut w.unit), strs, nums: std::mem::take(&mut w.nums) }
}

/// A component written alone as its piece places it: the piece's number of each of its
/// own components, and how many tables of the piece come before its own.
pub struct Placing<'p> {
    /// The component written alone.
    pub alone: &'p Alone,
    /// The piece's number of each component it numbers.
    pub numbers: &'p [u16],
    /// How many of the piece's tables come before its own.
    pub tables: u32,
}

impl<'a> Writer<'a> {
    /// A component written alone, placed after those placed before it in the unit: its
    /// strings and numbers are the piece's in its own order of first use, as writing it here
    /// would have met them, and each marked word is renumbered.
    fn place(&mut self, at: &Placing<'a>, own: u32) {
        let alone = at.alone;
        let strs: Vec<u32> = alone.strs.iter().map(|(text, of)| self.named(text, *of)).collect();
        let nums: Vec<u32> = alone.nums.iter().map(|n| self.n(*n)).collect();
        let (funcs, code) = (self.unit.count, self.unit.out.w.len() as u32);
        let word = |word: u32, mark: Mark| -> u32 {
            let above = |n: u32| (word & 31) | n << 5;
            match mark {
                Mark::Str => above(strs[(word >> 5) as usize]),
                Mark::StrWord => strs[word as usize],
                Mark::Dep => strs[(word >> 2) as usize] << 2 | 1,
                Mark::Num => above(nums[(word >> 5) as usize]),
                Mark::Konst if word >> 5 >= own => above((word >> 5) + at.tables),
                Mark::Konst | Mark::Sort(_) => word,
                Mark::Func => above(funcs + (word >> 5)),
                Mark::FuncWord => funcs + word,
                Mark::Component => above(u32::from(at.numbers[(word >> 5) as usize])),
                Mark::ComponentWord => u32::from(at.numbers[word as usize]),
                Mark::Code => code + word,
            }
        };
        let unit = &mut self.unit;
        for (from, to) in [
            (&alone.unit.out, &mut unit.out),
            (&alone.unit.funcs, &mut unit.funcs),
            (&alone.unit.head, &mut unit.head),
        ] {
            let start = to.w.len() as u32;
            to.w.extend(&from.w);
            for (at, mark) in &from.marks {
                let i = (start + at) as usize;
                to.w[i] = word(to.w[i], *mark);
                to.marks.push((start + at, *mark));
            }
        }
        unit.count += alone.unit.count;
    }
}

/// A screen's program written as a piece of the whole (`assemble`): its constants
/// (`konsts`, with what they are known to be), the tables its components made constants
/// (equal ones are one in the whole program, and one equal to a literal constant of any
/// screen is that constant), its components each written alone (`alone`) in the order
/// the piece numbers them, and its screens. A string that names a component of `names` (a
/// component's own name, `R.hide`'s component) is named as `assemble` is told.
pub fn piece(
    konsts: &[Expr],
    made: Vec<Expr>,
    components: &[Placing],
    screens: &[super::Entry],
    names: &[Rc<str>],
) -> Piece {
    let mut w = writer(names);
    let mut piece = Piece::default();
    for k in konsts {
        let start = w.apart(|w| w.expr(k));
        w.unit.head.mark(start, Mark::Code);
    }
    piece.konsts = w.next_unit();
    piece.konst_count = konsts.len() as u32;
    piece.literals = konsts
        .iter()
        .enumerate()
        .filter(|(_, k)| literal(k))
        .map(|(at, k)| (at as u32, hash(k), k.clone()))
        .collect();
    let mut tables = Vec::with_capacity(made.len());
    for table in &made {
        w.apart(|w| w.expr(table));
        tables.push(w.next_unit());
    }
    for at in components {
        w.place(at, konsts.len() as u32);
    }
    piece.components = w.next_unit();
    piece.component_count = components.len() as u32;
    for screen in screens {
        let (name, root) = (w.s(&screen.name), w.s(&screen.root));
        w.unit.head.mark(name, Mark::StrWord);
        w.unit.head.mark(root, Mark::StrWord);
        w.unit.head.mark(u32::from(screen.component), Mark::ComponentWord);
        w.names(&screen.focus);
        w.names(&screen.dialogs);
        w.names(&screen.controls);
        w.unit.head.push(screen.parents.len() as u32);
        for (child, parent) in &screen.parents {
            let (child, parent) = (w.s(child), w.s(parent));
            w.unit.head.mark(child, Mark::StrWord);
            w.unit.head.mark(parent, Mark::StrWord);
        }
    }
    piece.screens = w.next_unit();
    piece.screen_count = screens.len() as u32;
    piece.strs = w.strs;
    piece.nums = w.nums;
    piece.tables = made.into_iter().zip(tables).map(|(table, unit)| (hash(&table), table, unit)).collect();
    piece
}
