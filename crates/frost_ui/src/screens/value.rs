//! The values a screen's logic works with, as Luau has them where the screens' script
//! ran before (numbers, strings, true and false, tables, functions), and how they are
//! kept in the world: a table becomes [`Data`] by the same rule a script's `state` does
//! (`frost_script`'s `state::capture`), so the screens' state is the same bytes either way.
//!
//! A value is two words and owns nothing: a string, a table or a function is a number of
//! a slot in the screens' one [`Heap`], so a value is copied and forgotten with no count
//! and no drop. A text is made once (interned), so two strings are equal when their
//! numbers are. What lives past a step is what the screens' fixed roots reach
//! (`Screens::collect`); the rest is let go there, all at once.

use std::collections::HashMap;
use std::rc::Rc;

use frost_core::{Data, DataKey, Value};

/// A string: its number among the heap's texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct S(u32);

impl S {
    /// The form's string `at`: the form's strings are the heap's first, in order.
    pub fn of(at: u32) -> S {
        S(at)
    }
}

/// A map by string: a place for each string's number, since the strings are few and
/// numbered from 0. A key is a root of the heap while it is in a map, so its number is
/// not given to another string meanwhile.
pub struct Names<X>(Vec<Option<X>>);

impl<X> Default for Names<X> {
    fn default() -> Self {
        Names(Vec::new())
    }
}

impl<X> Names<X> {
    pub fn get(&self, S(s): &S) -> Option<&X> {
        self.0.get(*s as usize).and_then(Option::as_ref)
    }

    pub fn get_mut(&mut self, S(s): &S) -> Option<&mut X> {
        self.0.get_mut(*s as usize).and_then(Option::as_mut)
    }

    pub fn contains(&self, s: &S) -> bool {
        self.get(s).is_some()
    }

    pub fn insert(&mut self, S(s): S, x: X) {
        let at = s as usize;
        if at >= self.0.len() {
            self.0.resize_with(at + 1, || None);
        }
        self.0[at] = Some(x);
    }

    pub fn take(&mut self, S(s): &S) -> Option<X> {
        self.0.get_mut(*s as usize).and_then(Option::take)
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn iter(&self) -> impl Iterator<Item = (S, &X)> {
        self.0.iter().enumerate().filter_map(|(at, x)| Some((S(at as u32), x.as_ref()?)))
    }
}

/// A table: its number among the heap's tables.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct T(u32);

/// A function: its number among the heap's functions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct F(u32);

/// A key of a table: a number or a string.
#[derive(Clone, Copy, Debug)]
pub enum Key {
    Num(f64),
    Str(S),
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Key::Num(a), Key::Num(b)) => a == b,
            (Key::Str(a), Key::Str(b)) => a == b,
            _ => false,
        }
    }
}

/// A table: its list part (keys 1 to n) and the rest.
#[derive(Clone, Debug, Default)]
pub struct Tab {
    pub list: Vec<V>,
    pub map: Vec<(Key, V)>,
}

/// What a function value is.
#[derive(Debug)]
pub enum Callable {
    /// A function of the screens, with the values it captured.
    Made(u32, Vec<V>),
    /// `useState`'s setter: the slot table and its key.
    Setter(T, Key),
    /// `useField`'s setter: the thing's name, the component and the field.
    Writer(S, S, S),
}

/// A value.
#[derive(Clone, Copy, Debug, Default)]
pub enum V {
    #[default]
    Nil,
    Bool(bool),
    Num(f64),
    Str(S),
    Tab(T),
    Fn(F),
}

impl V {
    pub fn truthy(self) -> bool {
        !matches!(self, V::Nil | V::Bool(false))
    }

    /// Luau's `==`: numbers and strings by value, tables and functions by identity.
    pub fn same(self, other: V) -> bool {
        match (self, other) {
            (V::Nil, V::Nil) => true,
            (V::Bool(a), V::Bool(b)) => a == b,
            (V::Num(a), V::Num(b)) => a == b,
            (V::Str(a), V::Str(b)) => a == b,
            (V::Tab(a), V::Tab(b)) => a == b,
            (V::Fn(a), V::Fn(b)) => a == b,
            _ => false,
        }
    }

    pub fn type_name(self) -> &'static str {
        match self {
            V::Nil => "nil",
            V::Bool(_) => "boolean",
            V::Num(_) => "number",
            V::Str(_) => "string",
            V::Tab(_) => "table",
            V::Fn(_) => "function",
        }
    }
}

impl Key {
    pub fn of(v: V) -> Option<Key> {
        match v {
            V::Num(n) if !n.is_nan() => Some(Key::Num(n)),
            V::Str(s) => Some(Key::Str(s)),
            _ => None,
        }
    }
}

impl Tab {
    /// A list of `items`.
    pub fn listing(list: Vec<V>) -> Tab {
        Tab { list, map: Vec::new() }
    }

    /// The list part's place of a key, when it is there.
    fn listed(&self, key: Key) -> Option<usize> {
        match key {
            Key::Num(n) if n.fract() == 0.0 && n >= 1.0 && n <= self.list.len() as f64 => {
                Some(n as usize - 1)
            }
            _ => None,
        }
    }

    pub fn get(&self, key: Key) -> V {
        if let Some(at) = self.listed(key) {
            return self.list[at];
        }
        self.map.iter().find(|(k, _)| *k == key).map_or(V::Nil, |(_, v)| *v)
    }

    pub fn set(&mut self, key: Key, value: V) {
        if let Some(at) = self.listed(key) {
            if matches!(value, V::Nil) && at + 1 == self.list.len() {
                self.list.pop();
            } else {
                self.list[at] = value;
            }
            return;
        }
        if let (Key::Num(n), false) = (key, matches!(value, V::Nil)) {
            if n == self.list.len() as f64 + 1.0 && !self.map.iter().any(|(k, _)| *k == key) {
                self.list.push(value);
                // What followed in the map joins the list.
                loop {
                    let next = Key::Num(self.list.len() as f64 + 1.0);
                    let Some(at) = self.map.iter().position(|(k, _)| *k == next) else { break };
                    let (_, v) = self.map.remove(at);
                    self.list.push(v);
                }
                return;
            }
        }
        match self.map.iter().position(|(k, _)| *k == key) {
            Some(at) if matches!(value, V::Nil) => {
                self.map.remove(at);
            }
            Some(at) => self.map[at].1 = value,
            None if matches!(value, V::Nil) => {}
            None => self.map.push((key, value)),
        }
    }

    /// `#t`.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Every key and value, the list's keys first: what is compared by contents.
    pub fn pairs(&self) -> impl Iterator<Item = (Key, V)> + '_ {
        let list = self.list.iter().enumerate().map(|(i, v)| (Key::Num(i as f64 + 1.0), *v));
        list.chain(self.map.iter().copied())
    }
}

/// Every string, table and function of a set of screens. A slot let go is `None` until it
/// is made again, so a number kept past its life fails where it is read.
#[derive(Default)]
pub struct Heap {
    strs: Vec<Option<Rc<str>>>,
    names: HashMap<Rc<str>, u32>,
    tabs: Vec<Option<Tab>>,
    fns: Vec<Option<Callable>>,
    free: [Vec<u32>; 3],
    /// Tables and lists let go, emptied, their memory kept to be made again: a step in
    /// the steady state makes what the one before let go, and asks the system for none.
    spare: Vec<Tab>,
    spare_lists: Vec<Vec<V>>,
    /// A text being made, before it is interned: its memory kept too.
    pub scratch: String,
    /// The texts below this are the form's and the runtime's own, never let go.
    lasting: usize,
    /// Slots made since the last collection, and what lived after it.
    pub made: usize,
    pub live: usize,
}

/// What a collection keeps: everything the roots reach.
pub struct Marks {
    /// The strings, tables and functions kept, by slot.
    kept: [Vec<bool>; 3],
    work: Vec<V>,
}

impl Marks {
    /// One function, called from every root (it is not worth a copy at each).
    #[inline(never)]
    pub fn v(&mut self, v: V) {
        let (kind, at) = match v {
            V::Str(S(s)) => (0, s),
            V::Tab(T(t)) => (1, t),
            V::Fn(F(f)) => (2, f),
            _ => return,
        };
        let kept = &mut self.kept[kind][at as usize];
        if !*kept {
            *kept = true;
            if kind > 0 {
                self.work.push(v);
            }
        }
    }

    pub fn s(&mut self, s: S) {
        self.v(V::Str(s));
    }

    pub fn key(&mut self, key: Key) {
        if let Key::Str(s) = key {
            self.s(s);
        }
    }
}

/// A value read after it was let go: a root `Screens::collect` does not mark (one place
/// for every read, so each costs a call and no message of its own).
#[cold]
#[inline(never)]
fn gone() -> ! {
    panic!("a value of the screens was read after it was let go: mark it in Screens::collect")
}

fn take<X>(slots: &mut Vec<Option<X>>, free: &mut Vec<u32>, x: X) -> u32 {
    match free.pop() {
        Some(at) => {
            slots[at as usize] = Some(x);
            at
        }
        None => {
            slots.push(Some(x));
            slots.len() as u32 - 1
        }
    }
}

impl Heap {
    /// The string `text` is, made once.
    pub fn intern(&mut self, text: &str) -> S {
        if let Some(at) = self.names.get(text) {
            return S(*at);
        }
        self.made += 1;
        let text: Rc<str> = text.into();
        let at = take(&mut self.strs, &mut self.free[0], text.clone());
        self.names.insert(text, at);
        S(at)
    }

    /// The string `text` is, if it was made.
    pub fn find(&self, text: &str) -> Option<S> {
        self.names.get(text).map(|at| S(*at))
    }

    /// The texts made so far are kept for good: the form's and the runtime's own names.
    pub fn last(&mut self) {
        self.lasting = self.strs.len();
    }

    pub fn str(&self, S(s): S) -> &str {
        self.strs.get(s as usize).and_then(Option::as_deref).unwrap_or_else(|| gone())
    }

    /// A new table: the evaluator's garbage, counted (`screens.tables`) where a profile
    /// keeps counts, which is how a step that makes none is told from one that does.
    /// An empty table, made of one let go where there is one.
    pub fn fresh(&mut self) -> Tab {
        self.spare.pop().unwrap_or_default()
    }

    /// An empty list, likewise.
    pub fn fresh_list(&mut self) -> Vec<V> {
        self.spare_lists.pop().unwrap_or_default()
    }

    /// The string of the text made in `scratch`, which is left empty.
    pub fn intern_scratch(&mut self) -> S {
        let text = std::mem::take(&mut self.scratch);
        let s = self.intern(&text);
        self.scratch = text;
        self.scratch.clear();
        s
    }

    pub fn table(&mut self, tab: Tab) -> V {
        frost_profile::count("screens.tables", 1);
        self.made += 1;
        V::Tab(T(take(&mut self.tabs, &mut self.free[1], tab)))
    }

    pub fn tab(&self, T(t): T) -> &Tab {
        self.tabs.get(t as usize).and_then(Option::as_ref).unwrap_or_else(|| gone())
    }

    pub fn tab_mut(&mut self, T(t): T) -> &mut Tab {
        self.tabs.get_mut(t as usize).and_then(Option::as_mut).unwrap_or_else(|| gone())
    }

    pub fn func(&mut self, callable: Callable) -> V {
        self.made += 1;
        V::Fn(F(take(&mut self.fns, &mut self.free[2], callable)))
    }

    pub fn callable(&self, F(f): F) -> &Callable {
        self.fns.get(f as usize).and_then(Option::as_ref).unwrap_or_else(|| gone())
    }

    /// Marks for a collection, with nothing marked yet but the lasting texts.
    pub fn marks(&self) -> Marks {
        let mut strs = vec![false; self.strs.len()];
        strs[..self.lasting].fill(true);
        Marks { kept: [strs, vec![false; self.tabs.len()], vec![false; self.fns.len()]], work: Vec::new() }
    }

    /// Lets go of everything the marked roots do not reach.
    pub fn sweep(&mut self, mut marks: Marks) {
        while let Some(v) = marks.work.pop() {
            match v {
                V::Tab(t) => {
                    let tab = self.tab(t);
                    for v in &tab.list {
                        marks.v(*v);
                    }
                    for (k, v) in &tab.map {
                        marks.key(*k);
                        marks.v(*v);
                    }
                }
                V::Fn(f) => match self.callable(f) {
                    Callable::Made(_, captured) => captured.iter().for_each(|v| marks.v(*v)),
                    Callable::Setter(t, k) => {
                        marks.v(V::Tab(*t));
                        marks.key(*k);
                    }
                    Callable::Writer(a, b, c) => [a, b, c].into_iter().for_each(|s| marks.s(*s)),
                },
                _ => {}
            }
        }
        let [strs, tabs, fns] = &mut self.free;
        let names = &mut self.names;
        let mut live = sweep(&mut self.strs, &marks.kept[0], strs, |text| {
            names.remove(&text);
        });
        let (spare, spare_lists) = (&mut self.spare, &mut self.spare_lists);
        live += sweep(&mut self.tabs, &marks.kept[1], tabs, |mut tab| {
            if spare.len() < SPARE {
                tab.list.clear();
                tab.map.clear();
                spare.push(tab);
            }
        });
        live += sweep(&mut self.fns, &marks.kept[2], fns, |made| {
            if let Callable::Made(_, mut list) = made {
                if spare_lists.len() < SPARE {
                    list.clear();
                    spare_lists.push(list);
                }
            }
        });
        self.live = live;
        self.made = 0;
    }

    /// The table as the world keeps it, as a script's `state` is kept.
    pub fn capture(&self, t: T, depth: usize) -> Result<Data, String> {
        if depth > 32 {
            return Err("a table nested too deep, or holding itself".into());
        }
        let tab = self.tab(t);
        let mut entries = Vec::with_capacity(tab.list.len() + tab.map.len());
        for (key, value) in tab.pairs() {
            let value = match value {
                V::Nil => continue,
                V::Bool(b) => Data::Bool(b),
                V::Num(n) => Data::Number(n),
                V::Str(s) => Data::Text(self.str(s).to_owned()),
                V::Tab(t) => self.capture(t, depth + 1)?,
                V::Fn(_) => return Err("a function cannot be kept".into()),
            };
            let key = match key {
                Key::Num(n) => DataKey::Number(n),
                Key::Str(s) => DataKey::Text(self.str(s).to_owned()),
            };
            entries.push((key, value));
        }
        Ok(Data::table(entries))
    }

    /// The value that holds what `data` holds.
    pub fn fill(&mut self, data: &Data) -> V {
        match data {
            Data::Bool(b) => V::Bool(*b),
            Data::Number(n) => V::Num(*n),
            Data::Text(s) => V::Str(self.intern(s)),
            Data::Table(entries) => {
                let mut tab = Tab::default();
                for (key, value) in entries {
                    let key = match key {
                        DataKey::Number(n) => Key::Num(*n),
                        DataKey::Text(s) => Key::Str(self.intern(s)),
                    };
                    let value = self.fill(value);
                    tab.set(key, value);
                }
                self.table(tab)
            }
            // Kept numbers are a C# script's; a screen keeps none.
            _ => V::Nil,
        }
    }

    /// A field's value as a script reads it.
    pub fn of_field(&mut self, value: &Value) -> V {
        match value {
            Value::F32(x) => V::Num(f64::from(*x)),
            Value::F64(x) => V::Num(*x),
            Value::I32(x) => V::Num(f64::from(*x)),
            Value::U32(x) => V::Num(f64::from(*x)),
            Value::Bool(x) => V::Bool(*x),
            Value::Str(x) => V::Str(self.intern(x)),
        }
    }

    /// Whether a field's value is `kept`, as a script would read it.
    pub fn is_field(&self, value: &Value, kept: V) -> bool {
        match (value, kept) {
            (Value::F32(x), V::Num(k)) => f64::from(*x) == k,
            (Value::F64(x), V::Num(k)) => *x == k,
            (Value::I32(x), V::Num(k)) => f64::from(*x) == k,
            (Value::U32(x), V::Num(k)) => f64::from(*x) == k,
            (Value::Bool(x), V::Bool(k)) => *x == k,
            (Value::Str(x), V::Str(k)) => x.as_str() == self.str(k),
            _ => false,
        }
    }

    /// A value written to a field like `like`, as a script's `set` takes it.
    pub fn to_field(&self, written: V, like: &Value) -> Option<Value> {
        match (like, written) {
            (Value::F32(_), V::Num(x)) => Some(Value::F32(x as f32)),
            (Value::F64(_), V::Num(x)) => Some(Value::F64(x)),
            (Value::U32(_), V::Num(x)) if x.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&x) => {
                Some(Value::U32(x as u32))
            }
            (Value::I32(_), V::Num(x)) if x.fract() == 0.0 && x.abs() <= f64::from(i32::MAX) => {
                Some(Value::I32(x as i32))
            }
            (Value::Bool(_), V::Bool(x)) => Some(Value::Bool(x)),
            (Value::Str(_), V::Str(x)) => Some(Value::Str(self.str(x).to_owned())),
            _ => None,
        }
    }
}

/// How many tables, and how many lists, are kept let go to be made again.
const SPARE: usize = 4096;

fn sweep<X>(slots: &mut [Option<X>], kept: &[bool], free: &mut Vec<u32>, mut spare: impl FnMut(X)) -> usize {
    let mut live = 0;
    for (at, slot) in slots.iter_mut().enumerate() {
        if kept[at] {
            live += 1;
        } else if let Some(gone) = slot.take() {
            free.push(at as u32);
            spare(gone);
        }
    }
    live
}

/// A number as Luau writes it in `..` and `tostring`: a whole number in digits, any
/// other in the shortest form that reads back to it.
pub fn number_text(n: f64) -> String {
    let mut out = String::new();
    write_number(&mut out, n);
    out
}

/// [`number_text`], written at the end of `out`.
pub fn write_number(out: &mut String, n: f64) {
    use std::fmt::Write as _;
    let _ = if n.fract() == 0.0 && n.abs() < 1e15 {
        write!(out, "{}", n as i64)
    } else if n.is_nan() {
        write!(out, "nan")
    } else if n.is_infinite() {
        write!(out, "{}", if n > 0.0 { "inf" } else { "-inf" })
    } else {
        write!(out, "{n}")
    };
}
