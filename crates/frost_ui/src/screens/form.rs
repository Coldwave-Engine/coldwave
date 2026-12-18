//! The screens' logic as the compiler hands it to the engine: a small typed tree of
//! statements and expressions (no source language in it), which the compiler writes as a
//! flat text form (below), and which the player reads with one small loop and runs as
//! it is: the tree is the compiler's alone.
//!
//! A function's values live in numbered slots: what it captured first, then its
//! parameters, then its locals. Nothing is ever assigned twice (the TSX subset has no
//! reassignment), so a function captures values, not variables.

use std::rc::Rc;

/// An expression.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// `nil`.
    Nil,
    /// `true` or `false`.
    Bool(bool),
    /// A number.
    Num(f64),
    /// A string.
    Str(Rc<str>),
    /// A slot of the running function.
    Slot(u16),
    /// A value the screen works out once, before any component runs (a top `const`, a
    /// helper function).
    Konst(u16),
    /// `t[k]` (a list from 1, as the lowering writes it).
    Index(Box<Expr>, Box<Expr>),
    /// Calls a function value.
    Call(Box<Expr>, Vec<Expr>),
    /// Calls the engine's own function.
    Lib(Lib, Vec<Expr>),
    /// Renders a component of the screens by its number: `(props, P, H)`.
    Component(u16, Vec<Expr>),
    /// `not a`.
    Not(Box<Expr>),
    /// `-a`.
    Neg(Box<Expr>),
    /// `#a`: a list's length or a string's bytes.
    Len(Box<Expr>),
    /// `a op b`.
    Bin(Op, Box<Expr>, Box<Expr>),
    /// `if c then a else b`.
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    /// A new list.
    List(Vec<Expr>),
    /// A new record of named values.
    Record(Vec<(Rc<str>, Expr)>),
    /// A function, made with the values it captures.
    Func(Rc<Func>),
}

/// A binary operator. `And` and `Or` are Luau's: the first value that decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// `+`.
    Add,
    /// `-`.
    Sub,
    /// `*`.
    Mul,
    /// `/`.
    Div,
    /// `%`, Luau's.
    Mod,
    /// `..`.
    Concat,
    /// `==`.
    Eq,
    /// `~=`.
    Ne,
    /// `<`.
    Lt,
    /// `<=`.
    Le,
    /// `>`.
    Gt,
    /// `>=`.
    Ge,
    /// `and`.
    And,
    /// `or`.
    Or,
}

/// A statement.
#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    /// A slot given its value.
    Local(u16, Expr),
    /// An expression run for what it does.
    Do(Expr),
    /// The function's answer.
    Return(Option<Expr>),
    /// One branch or the other.
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    /// `for at, item in ipairs(list)`: the slots of `at` and `item`.
    Each(u16, u16, Expr, Vec<Stmt>),
}

/// A function: the slots of the function it is made in that it captures (into its own
/// first slots), how many parameters follow, and how many slots it has in all.
#[derive(Clone, Debug, PartialEq)]
pub struct Func {
    /// The slots of the function around it that it captures, in its own order.
    pub captures: Vec<u16>,
    /// How many parameters it takes, after the captures.
    pub params: u16,
    /// How many slots it has in all.
    pub slots: u16,
    /// What it does.
    pub body: Vec<Stmt>,
}

/// What a screen is besides its components: its root node, the nodes `autoFocus` gives
/// the focus, its dialogs, and each node's parent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    /// The node the screen is rendered while it is in the scene.
    pub root: Rc<str>,
    /// The component the screen renders, by number.
    pub component: u16,
    /// The screen's name: its nodes' prefix and its state's path.
    pub name: Rc<str>,
    /// The nodes `autoFocus` gives the focus to as they are shown.
    pub focus: Vec<Rc<str>>,
    /// The dialogs, which give the focus back as they close.
    pub dialogs: Vec<Rc<str>>,
    /// The controls, by which `useFocused` names the focus.
    pub controls: Vec<Rc<str>>,
    /// Each node with the node it is in.
    pub parents: Vec<(Rc<str>, Rc<str>)>,
}

/// A component: its name, its function and the names of its root nodes.
pub type Component = (Rc<str>, Rc<Func>, Vec<Rc<str>>);

/// Every screen of a game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program {
    /// The values worked out once, in order (each may use those before it).
    pub konsts: Vec<Expr>,
    /// Each component's name, its function and the names of its root nodes.
    pub components: Vec<Component>,
    /// The screens, in the order they render.
    pub screens: Vec<Entry>,
}

macro_rules! libs {
    ($($name:ident = $text:literal => $run:ident),* $(,)?) => {
        /// The engine's functions a screen calls: the runtime's, and Luau's few it uses.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[allow(missing_docs)]
        pub enum Lib { $($name),* }
        impl Lib {
            /// The call as the lowering writes it.
            pub fn name(self) -> &'static str {
                const NAMES: &[&str] = &[$($text),*];
                NAMES[self as usize]
            }
            /// The call a written name is.
            pub fn named(name: &str) -> Option<Lib> {
                match name { $($text => Some(Lib::$name),)* _ => None }
            }
            /// The call of a word of the form.
            pub(crate) fn of(word: u32) -> Lib {
                const ALL: &[Lib] = &[$(Lib::$name),*];
                ALL[word as usize]
            }
            /// The engine's function that does it.
            pub(crate) fn run(self) -> super::lib::Builtin {
                const RUN: &[super::lib::Builtin] = &[$(super::lib::$run),*];
                RUN[self as usize]
            }
        }
    };
}

libs! {
    Slot = "R.slot" => slot_of, State = "R.state" => state, Setter = "R.setter" => setter,
    Get = "R.get" => get, Writer = "R.writer" => writer, On = "R.on" => on, Press = "R.press" => on,
    Effect = "R.effect" => effect, Memo = "R.memo" => effect, Timer = "R.timer" => timer,
    Start = "R.start" => start, Stop = "R.stop" => stop, Send = "R.send" => send, Str = "R.str" => str,
    IndexIn = "R.index" => index_in, Rows = "R.rows" => rows, Cat = "R.cat" => cat,
    Merge = "R.merge" => merge, Map = "R.map" => map, Filter = "R.filter" => filter,
    FindIndex = "R.find_index" => find, Some = "R.some" => find, Reduce = "R.reduce" => reduce,
    Every = "R.every" => find, IndexOf = "R.index_of" => index_of, Includes = "R.includes" => index_of,
    Slice = "R.slice" => slice, Join = "R.join" => join, Starts = "R.starts" => ends,
    Ends = "R.ends" => ends, PadStart = "R.pad_start" => pad, PadEnd = "R.pad_end" => pad,
    Trim = "R.trim" => trim, Focused = "R.focused" => focused, Bindings = "R.bindings" => bindings,
    Frame = "R.frame" => frame, Put = "R.put" => put, Control = "R.control" => control,
    Tween = "R.tween" => tween, Look = "R.look" => look, Hide = "R.hide" => hide,
    Floor = "math.floor" => floor, Ceil = "math.ceil" => ceil, Abs = "math.abs" => abs,
    Max = "math.max" => most, Min = "math.min" => most, Sqrt = "math.sqrt" => sqrt,
    Fmod = "math.fmod" => fmod, Upper = "string.upper" => case, Lower = "string.lower" => case,
    Format = "string.format" => format, ToNumber = "tonumber" => to_number,
    Num = "R.num" => number, Float = "R.float" => number, Int = "R.int" => number,
    Round = "R.round" => round, Fixed = "R.fixed" => fixed,
    Keys = "input.keys" => keys, Action = "input.get" => action, Tuning = "tuning" => tuning,
    Load = "scene.load" => load,
}

// The text form, flat: what the player reads with one small loop and runs as it is.
//
//     ;; frost screens form 2 ...      the first line: the form's version
//     "text"                           each string, one a line, quoted (`\"`, `\\`, `\n`)
//     #
//     1.5 0.25 ...                     each number, as Rust writes an f64 (exact)
//     #
//     dbAc...                          the words, five bits a letter (`DIGITS`)
//
// A string is its number among the strings and a number its number among the numbers
// (in the word `X_STR | 3 << 5`, `X_NUM | 0 << 5`). The words are a header, then the code. The header: each function
// (its captures, counted; its parameters; its slots; where its body starts and ends in the
// code and its length), each constant's start, each component (its name, its roots counted, its
// function), each screen (its name, root, component, focus, dialogs and controls counted,
// and its parents' pairs counted). The code: an expression is its word (`X_*`) and what
// it takes, children in place; a statement likewise (`ST_*`); a part that may be passed
// over is preceded by its length in words, so nothing is searched for.

/// The form's version, the first thing its first line says.
const VERSION: &str = ";; frost screens form 3";

/// The digits of the words, five bits each: a word's last digit from the first 32, any
/// before it from the second.
const DIGITS: &[u8; 64] = b"abcdefghijklmnopqrstuvwxyz012345ABCDEFGHIJKLMNOPQRSTUVWXYZ6789+/";

/// Expressions' words: the low five bits, with what they take above them where it is one
/// number.
pub(crate) const X_NIL: u32 = 0;
pub(crate) const X_TRUE: u32 = 1;
pub(crate) const X_FALSE: u32 = 2;
pub(crate) const X_NUM: u32 = 3;
pub(crate) const X_STR: u32 = 4;
pub(crate) const X_SLOT: u32 = 5;
pub(crate) const X_KONST: u32 = 6;
pub(crate) const X_INDEX: u32 = 7;
pub(crate) const X_CALL: u32 = 8;
pub(crate) const X_LIB: u32 = 9;
pub(crate) const X_COMPONENT: u32 = 10;
pub(crate) const X_NOT: u32 = 11;
pub(crate) const X_NEG: u32 = 12;
pub(crate) const X_LEN: u32 = 13;
pub(crate) const X_BIN: u32 = 14;
pub(crate) const X_AND: u32 = 15;
pub(crate) const X_OR: u32 = 16;
pub(crate) const X_IF: u32 = 17;
pub(crate) const X_LIST: u32 = 18;
pub(crate) const X_RECORD: u32 = 19;
pub(crate) const X_FUNC: u32 = 20;

/// Statements' words: the low three bits, a slot above them.
pub(crate) const ST_LOCAL: u32 = 0;
pub(crate) const ST_DO: u32 = 1;
pub(crate) const ST_RETURN: u32 = 2;
pub(crate) const ST_BACK: u32 = 3;
pub(crate) const ST_IF: u32 = 4;
pub(crate) const ST_EACH: u32 = 5;

/// The operators by their words.
pub(crate) const OPS: [Op; 14] = [
    Op::Add,
    Op::Sub,
    Op::Mul,
    Op::Div,
    Op::Mod,
    Op::Concat,
    Op::Eq,
    Op::Ne,
    Op::Lt,
    Op::Le,
    Op::Gt,
    Op::Ge,
    Op::And,
    Op::Or,
];

// The compiler writes each screen's part of the program as a `Piece`, numbered as if it
// were the whole program, and `assemble` puts the pieces together, renumbering each word
// that names a string, number, function, constant or component as the whole program
// numbers it: strings and numbers by their first use, the constants of every screen
// first, then the tables made constants (one for equal tables), then the components,
// then the screens. A screen saved is written again alone, and the form is assembled.

mod assemble;
mod write;
pub use write::*;

// What a component's top statement reads and makes, for the runtime that runs only the
// statements whose inputs changed (`memo.rs`). A statement left out must be one a full run
// would have turned into nothing, so a statement is `eager` (it runs whenever its
// component is not replayed whole, as every statement did before) when it may do
// something besides what its inputs decide:
// - it calls the engine to send, start or stop a timer or load a scene, or calls a
//   function value that is not a helper of the screen that does none of these (a setter,
//   a handler, anything passed in);
// - it makes a table or a function its code can keep and compare by identity (`===`):
//   a list, a record or a function written by the author, or what the engine makes anew
//   (`map`, `filter`, keys...) put in a local or in a child's props (a setter and the
//   frame are the same value while they are the same: `lib::kept`). A
//   full render makes such a value anew every time, so it is made anew every time here
//   too, and what reads it runs again with it.
// The functions a hook keeps and calls later (`R.on`, `R.press`, `R.effect`, `R.memo`,
// `R.timer`, `R.state`'s first value) are not run by the statement: only what they
// capture is read.

/// What the program's helpers and components are, as a statement's reach needs them.
struct Known {
    /// Each constant: whether calling it (a helper) does nothing but work out its answer,
    /// and whether that answer may be a table or function it made.
    pure: Vec<bool>,
    makes: Vec<bool>,
    /// Each component: whether it reads its props as a whole (so its props table is kept).
    whole: Vec<bool>,
}

impl Known {
    fn of(program: &Program) -> Known {
        let mut known = Known { pure: Vec::new(), makes: Vec::new(), whole: Vec::new() };
        for k in &program.konsts {
            let (pure, makes) = match k {
                Expr::Func(f) => {
                    let mut r = Reach::default();
                    f.body.iter().for_each(|s| r.stmt(s, &known, false));
                    let mut makes = false;
                    backs(&f.body, &mut |e| makes |= known.made(e));
                    (!r.eager, makes)
                }
                _ => (true, false),
            };
            known.pure.push(pure);
            known.makes.push(makes);
        }
        for (_, f, _) in &program.components {
            let mut r = Reach::default();
            f.body.iter().for_each(|s| r.stmt(s, &known, true));
            known.whole.push(r.slots.contains(&0) || r.whole);
        }
        known
    }

    /// Whether `e`'s value may be a table or a function made by `e` itself.
    fn made(&self, e: &Expr) -> bool {
        match e {
            Expr::List(_) | Expr::Record(_) | Expr::Func(_) => true,
            Expr::Lib(lib, _) => matches!(
                lib,
                Lib::Map
                    | Lib::Filter
                    | Lib::Cat
                    | Lib::Merge
                    | Lib::Slice
                    | Lib::Reduce
                    | Lib::Keys
                    | Lib::Bindings
            ),
            Expr::Call(f, _) => match **f {
                Expr::Konst(k) => self.makes.get(usize::from(k)).copied().unwrap_or(true),
                _ => true,
            },
            Expr::Index(t, _) => self.made(t),
            Expr::If(_, a, b) => self.made(a) || self.made(b),
            Expr::Bin(Op::And | Op::Or, a, b) => self.made(a) || self.made(b),
            _ => false,
        }
    }
}

/// Each expression a function's body answers with.
fn backs(body: &[Stmt], each: &mut dyn FnMut(&Expr)) {
    for s in body {
        match s {
            Stmt::Return(Some(e)) => each(e),
            Stmt::If(_, a, b) => {
                backs(a, each);
                backs(b, each);
            }
            Stmt::Each(_, _, _, body) => backs(body, each),
            _ => {}
        }
    }
}

/// Whether slot `slot` of a function is read only as `slot["key"]` in `body` (and in the
/// functions made there that capture it), each key put in `keys`.
fn keyed<'a>(body: &'a [Stmt], slot: u16, keys: &mut Vec<&'a Rc<str>>) -> bool {
    fn expr<'a>(e: &'a Expr, slot: u16, keys: &mut Vec<&'a Rc<str>>) -> bool {
        let all = |es: &'a [Expr], keys: &mut Vec<&'a Rc<str>>| es.iter().all(|e| expr(e, slot, keys));
        match e {
            Expr::Slot(s) => *s != slot,
            Expr::Index(t, k) => match (&**t, &**k) {
                (Expr::Slot(s), Expr::Str(key)) if *s == slot => {
                    keys.push(key);
                    true
                }
                _ => expr(t, slot, keys) && expr(k, slot, keys),
            },
            Expr::Call(f, args) => expr(f, slot, keys) && all(args, keys),
            Expr::Lib(_, args) | Expr::Component(_, args) | Expr::List(args) => all(args, keys),
            Expr::Not(a) | Expr::Neg(a) | Expr::Len(a) => expr(a, slot, keys),
            Expr::Bin(_, a, b) => expr(a, slot, keys) && expr(b, slot, keys),
            Expr::If(c, a, b) => expr(c, slot, keys) && expr(a, slot, keys) && expr(b, slot, keys),
            Expr::Record(fields) => fields.iter().all(|(_, v)| expr(v, slot, keys)),
            Expr::Func(f) => f
                .captures
                .iter()
                .enumerate()
                .all(|(inner, outer)| *outer != slot || keyed(&f.body, inner as u16, keys)),
            Expr::Nil | Expr::Bool(_) | Expr::Num(_) | Expr::Str(_) | Expr::Konst(_) => true,
        }
    }
    body.iter().all(|s| match s {
        Stmt::Local(_, e) | Stmt::Do(e) | Stmt::Return(Some(e)) => expr(e, slot, keys),
        Stmt::Return(None) => true,
        Stmt::If(c, a, b) => expr(c, slot, keys) && keyed(a, slot, keys) && keyed(b, slot, keys),
        Stmt::Each(_, _, list, b) => expr(list, slot, keys) && keyed(b, slot, keys),
    })
}

/// What a statement reads of its component's slots (`frame`: in the component's own
/// function), the props keys it reads, and whether it is eager.
#[derive(Default)]
struct Reach<'a> {
    slots: Vec<u16>,
    props: Vec<&'a Rc<str>>,
    whole: bool,
    eager: bool,
}

impl<'a> Reach<'a> {
    /// Empty again, its room kept.
    fn clear(&mut self) {
        self.slots.clear();
        self.props.clear();
        self.whole = false;
        self.eager = false;
    }

    fn stmt(&mut self, s: &'a Stmt, known: &Known, frame: bool) {
        match s {
            Stmt::Local(_, e) => {
                self.eager |= frame && known.made(e);
                self.expr(e, known, frame);
            }
            Stmt::Do(e) | Stmt::Return(Some(e)) => self.expr(e, known, frame),
            Stmt::Return(None) => {}
            Stmt::If(c, a, b) => {
                self.expr(c, known, frame);
                a.iter().chain(b).for_each(|s| self.stmt(s, known, frame));
            }
            Stmt::Each(_, _, list, body) => {
                self.expr(list, known, frame);
                body.iter().for_each(|s| self.stmt(s, known, frame));
            }
        }
    }

    fn func(&mut self, f: &'a Func, known: &Known, frame: bool, runs: bool) {
        if frame {
            for (inner, outer) in f.captures.iter().enumerate() {
                // The props captured and read only by key are those keys.
                if *outer != 0 || !keyed(&f.body, inner as u16, &mut self.props) {
                    self.slots.push(*outer);
                }
            }
        }
        if runs {
            // Run while rendering: what it does is the statement's, its slots its own.
            f.body.iter().for_each(|s| self.stmt(s, known, false));
        }
    }

    fn expr(&mut self, e: &'a Expr, known: &Known, frame: bool) {
        let all = |r: &mut Reach<'a>, es: &'a [Expr]| es.iter().for_each(|e| r.expr(e, known, frame));
        match e {
            Expr::Slot(s) => {
                if frame {
                    self.slots.push(*s);
                }
            }
            Expr::Index(t, k) => match (&**t, &**k) {
                (Expr::Slot(0), Expr::Str(key)) if frame => self.props.push(key),
                _ => {
                    self.expr(t, known, frame);
                    self.expr(k, known, frame);
                }
            },
            Expr::Call(f, args) => {
                let pure = matches!(**f, Expr::Konst(k) if known.pure.get(usize::from(k)) == Some(&true));
                self.eager |= !pure;
                self.expr(f, known, frame);
                all(self, args);
            }
            Expr::Lib(lib, args) => {
                self.eager |= matches!(lib, Lib::Send | Lib::Start | Lib::Stop | Lib::Load);
                let kept =
                    matches!(lib, Lib::On | Lib::Press | Lib::Effect | Lib::Memo | Lib::Timer | Lib::State);
                // A list's method calls the function it is given now: one not written here
                // may do anything.
                let calls = matches!(
                    lib,
                    Lib::Map | Lib::Filter | Lib::FindIndex | Lib::Some | Lib::Every | Lib::Reduce
                );
                self.eager |= calls
                    && !matches!(args.get(1), Some(Expr::Func(_)))
                    && !matches!(args.get(1), Some(Expr::Konst(k)) if known.pure.get(usize::from(*k)) == Some(&true));
                for arg in args {
                    match arg {
                        Expr::Func(f) => self.func(f, known, frame, !kept),
                        // `R.state`'s first value is kept only the first time: what it is
                        // later is the slot's.
                        arg => self.expr(arg, known, frame),
                    }
                }
            }
            Expr::Component(at, args) => {
                let whole = known.whole.get(usize::from(*at)).copied().unwrap_or(true);
                self.eager |= frame
                    && match args.first() {
                        Some(Expr::Record(fields)) => whole || fields.iter().any(|(_, v)| known.made(v)),
                        // `{}` reads as an empty list.
                        Some(Expr::List(items)) if items.is_empty() => whole,
                        _ => true,
                    };
                all(self, args);
            }
            Expr::Not(a) | Expr::Neg(a) | Expr::Len(a) => self.expr(a, known, frame),
            Expr::Bin(_, a, b) => {
                self.expr(a, known, frame);
                self.expr(b, known, frame);
            }
            Expr::If(c, a, b) => {
                self.expr(c, known, frame);
                self.expr(a, known, frame);
                self.expr(b, known, frame);
            }
            Expr::List(items) => all(self, items),
            Expr::Record(fields) => fields.iter().for_each(|(_, v)| self.expr(v, known, frame)),
            Expr::Func(f) => self.func(f, known, frame, false),
            Expr::Nil | Expr::Bool(_) | Expr::Num(_) | Expr::Str(_) | Expr::Konst(_) => {}
        }
    }
}

/// A function as the evaluator keeps it: where its captures' slots are among the words,
/// its parameters, its slots and where its body is.
pub(crate) struct Fun {
    pub captures: (usize, usize),
    pub params: u32,
    pub slots: u32,
    pub body: (usize, usize),
}

/// A program as the player reads it: its numbers and its words, the header first. Its
/// strings are the heap's first (`S::of(k)` is the form's string k); the header's parts
/// are read where they lie, by `Screens::new`.
pub(crate) struct Code {
    pub nums: Vec<f64>,
    pub funcs: Vec<Fun>,
    /// Each component's function.
    pub components: Vec<u32>,
    pub code: Vec<u32>,
}

/// Reads a program from its text form: its strings interned into `heap` in order, its
/// numbers and its words. A form is the engine's own, made by the same `frost` that exports
/// the game: only its version and its letters are checked here (`None`: not a form of this
/// engine's).
pub(crate) fn read(text: &str, heap: &mut super::value::Heap) -> Option<(Vec<f64>, Vec<u32>)> {
    let mut lines = text.lines();
    if !lines.next()?.starts_with(VERSION) {
        return None;
    }
    let mut count = 0;
    for line in lines.by_ref() {
        let Some(quoted) = line.strip_prefix('"').and_then(|l| l.strip_suffix('"')) else { break };
        let mut s = std::mem::take(&mut heap.scratch);
        let mut escaped = false;
        for c in quoted.chars() {
            if !escaped && c == '\\' {
                escaped = true;
                continue;
            }
            s.push(if escaped && c == 'n' { '\n' } else { c });
            escaped = false;
        }
        heap.scratch = s;
        if heap.intern_scratch() != super::value::S::of(count) {
            return None;
        }
        count += 1;
    }
    let nums = lines.next()?.split_whitespace().map(str::parse).collect::<Result<Vec<f64>, _>>().ok()?;
    let _ = lines.next();
    let mut words = Vec::new();
    let (mut word, mut shift) = (0u32, 0);
    for b in lines.next()?.bytes() {
        let digit = DIGITS.iter().position(|d| *d == b)?;
        word |= ((digit & 31) as u32) << shift;
        shift += 5;
        if digit < 32 {
            words.push(word);
            (word, shift) = (0, 0);
        }
    }
    Some((nums, words))
}
