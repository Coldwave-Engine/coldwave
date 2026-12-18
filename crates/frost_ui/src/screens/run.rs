//! The evaluator: runs the form's code (`form.rs`, read as it is written: words with their
//! children in place) on the world, as the screens' Luau ran. Every value a function has
//! is on one stack the screens keep, so a call allocates nothing of its own; values are
//! copied, never counted or dropped (`value.rs`).

use std::borrow::Cow;

use frost_core::World;

use super::form::{self, Lib, OPS};
use super::value::{number_text, Callable, Heap, Key, Tab, S, V};
use super::{Host, Screens};

pub type Res<X> = Result<X, String>;

/// An error's text, made out of line: the places that fail stay small.
#[cfg(feature = "sentences")]
#[cold]
#[inline(never)]
pub fn fail<X>(parts: &[&str]) -> Res<X> {
    Err(parts.concat())
}

/// In a shipped player an error has no text of its own (none of the sentences is linked):
/// `Screens::said` names the screen that stopped, and `frost`, which plays the same game
/// to the bit, says why.
#[cfg(not(feature = "sentences"))]
#[inline(always)]
pub fn fail<X>(_: &[&str]) -> Res<X> {
    Err(String::new())
}

/// An error of the world's, in words where the tools have the sentences (`fail`).
pub fn said(error: impl std::fmt::Display) -> String {
    #[cfg(feature = "sentences")]
    return error.to_string();
    #[cfg(not(feature = "sentences"))]
    {
        let _ = error;
        String::new()
    }
}

/// What a run of statements came to.
enum Flow {
    Next,
    Back(V),
}

/// What the evaluator works on: the world and the engine around it.
pub struct Cx<'a> {
    pub world: &'a mut World,
    pub host: &'a mut dyn Host,
}

/// The arguments of a call, evaluated: up to eight in place, more on the heap.
pub enum Args {
    Few([V; 8], usize),
    Many(Vec<V>),
}

impl std::ops::Deref for Args {
    type Target = [V];
    fn deref(&self) -> &[V] {
        match self {
            Args::Few(items, n) => &items[..*n],
            Args::Many(items) => items,
        }
    }
}

pub fn num(v: V, what: &str) -> Res<f64> {
    match v {
        V::Num(n) => Ok(n),
        other => fail(&[what, ": a number was wanted, not a ", other.type_name()]),
    }
}

/// A number for arithmetic: Luau's, which takes a string that reads as a number.
fn arith(h: &Heap, v: V) -> Res<f64> {
    match v {
        V::Num(n) => Ok(n),
        V::Str(s) => {
            h.str(s).trim().parse().or_else(|_| fail(&["arithmetic on the string \"", h.str(s), "\""]))
        }
        other => fail(&["arithmetic: a number was wanted, not a ", other.type_name()]),
    }
}

/// A string or a number as Luau's `..` takes it.
pub fn text(h: &Heap, v: V) -> Res<Cow<'_, str>> {
    match v {
        V::Str(s) => Ok(Cow::Borrowed(h.str(s))),
        V::Num(n) => Ok(Cow::Owned(number_text(n))),
        other => fail(&["a string was wanted, not a ", other.type_name()]),
    }
}

/// `R.str`: a number as JavaScript writes it, anything else as `tostring` does.
pub fn shown(h: &Heap, v: V) -> Cow<'_, str> {
    match v {
        V::Nil => Cow::Borrowed("nil"),
        V::Bool(b) => Cow::Borrowed(if b { "true" } else { "false" }),
        V::Num(n) => Cow::Owned(super::numbers::text(n)),
        V::Str(s) => Cow::Borrowed(h.str(s)),
        V::Tab(_) => Cow::Borrowed("table"),
        V::Fn(_) => Cow::Borrowed("function"),
    }
}

/// The table a list is.
pub fn listed(h: &Heap, v: V) -> Res<&Tab> {
    match v {
        V::Tab(t) => Ok(h.tab(t)),
        other => fail(&["a list was wanted, not a ", other.type_name()]),
    }
}

impl Screens {
    /// The word at `pc`, and `pc` past it.
    fn word(&self, pc: &mut usize) -> u32 {
        let word = self.code.code[*pc];
        *pc += 1;
        word
    }

    pub(crate) fn call(&mut self, cx: &mut Cx, f: V, args: &[V]) -> Res<V> {
        let V::Fn(id) = f else { return fail(&["a ", f.type_name(), " was called"]) };
        match self.heap.callable(id) {
            Callable::Made(func, captured) => {
                let func = *func as usize;
                let base = self.stack.len();
                self.stack.extend_from_slice(captured);
                self.enter(cx, base, func, args)
            }
            Callable::Setter(slot, key) => {
                let (slot, key) = (*slot, *key);
                let mut value = args.first().copied().unwrap_or_default();
                if matches!(value, V::Fn(_)) {
                    let old = self.heap.tab(slot).get(key);
                    value = self.call(cx, value, &[old])?;
                }
                if !self.heap.tab(slot).get(key).same(value) {
                    self.heap.tab_mut(slot).set(key, value);
                    self.c.dirty = true;
                    self.touched = true;
                }
                Ok(V::Nil)
            }
            Callable::Writer(name, component, field) => {
                let (name, component, field) = (*name, *component, *field);
                let Some(e) = self.node(cx.world, name) else {
                    return fail(&["useField: the scene has no thing named `", self.heap.str(name), "`"]);
                };
                let mut value = args.first().copied().unwrap_or_default();
                if matches!(value, V::Fn(_)) {
                    let old = self.read(cx.world, e, component, field)?;
                    value = self.call(cx, value, &[old])?;
                }
                self.write(cx.world, e, component, field, value)?;
                self.c.dirty = true;
                Ok(V::Nil)
            }
        }
    }

    /// Runs function `func` with its captured values on the stack from `base`.
    pub(crate) fn enter(&mut self, cx: &mut Cx, base: usize, func: usize, args: &[V]) -> Res<V> {
        let f = &self.code.funcs[func];
        let (params, slots, (start, end)) = (f.params as usize, f.slots as usize, f.body);
        for at in 0..params {
            self.stack.push(args.get(at).copied().unwrap_or_default());
        }
        self.stack.resize(base + slots, V::Nil);
        let flow = self.block(cx, base, start, end);
        self.stack.truncate(base);
        Ok(match flow? {
            Flow::Back(v) => v,
            Flow::Next => V::Nil,
        })
    }

    /// The statements from `pc` to `end` of a function whose slots start at `base`:
    /// whether they returned.
    pub(crate) fn statement(&mut self, cx: &mut Cx, base: usize, pc: usize, end: usize) -> Res<bool> {
        Ok(matches!(self.block(cx, base, pc, end)?, Flow::Back(_)))
    }

    fn block(&mut self, cx: &mut Cx, base: usize, mut pc: usize, end: usize) -> Res<Flow> {
        while pc < end {
            let word = self.word(&mut pc);
            match word & 7 {
                form::ST_LOCAL => {
                    let at = (word >> 3) as usize;
                    let v = self.eval(cx, base, &mut pc)?;
                    self.stack[base + at] = v;
                }
                form::ST_DO => {
                    self.eval(cx, base, &mut pc)?;
                }
                form::ST_RETURN => return Ok(Flow::Back(V::Nil)),
                form::ST_BACK => return Ok(Flow::Back(self.eval(cx, base, &mut pc)?)),
                form::ST_IF => {
                    let c = self.eval(cx, base, &mut pc)?.truthy();
                    let then = self.word(&mut pc) as usize;
                    let (start, other) = (pc + then + 1, self.code.code[pc + then] as usize);
                    let (from, to) = if c { (pc, pc + then) } else { (start, start + other) };
                    pc = start + other;
                    if let Flow::Back(v) = self.block(cx, base, from, to)? {
                        return Ok(Flow::Back(v));
                    }
                }
                _ => {
                    // `ST_EACH`.
                    let (at, item) = ((word >> 3) as usize, self.word(&mut pc) as usize);
                    let items = self.eval(cx, base, &mut pc)?;
                    let (from, n) = self.spread(items)?;
                    let size = self.word(&mut pc) as usize;
                    let body = pc;
                    pc += size;
                    for i in 0..n {
                        self.stack[base + at] = V::Num(i as f64 + 1.0);
                        self.stack[base + item] = self.stack[from + i];
                        if let Flow::Back(v) = self.block(cx, base, body, body + size)? {
                            self.stack.truncate(from);
                            return Ok(Flow::Back(v));
                        }
                    }
                    self.stack.truncate(from);
                }
            }
        }
        Ok(Flow::Next)
    }

    /// The items of a list put on the stack above all a call uses, where they stay while
    /// the screens' functions are called for them: where they start and how many. Whoever
    /// put them there takes them off.
    pub(crate) fn spread(&mut self, list: V) -> Res<(usize, usize)> {
        let from = self.stack.len();
        self.stack.extend_from_slice(&listed(&self.heap, list)?.list);
        Ok((from, self.stack.len() - from))
    }

    /// A count and that many expressions.
    fn args(&mut self, cx: &mut Cx, base: usize, pc: &mut usize) -> Res<Args> {
        let n = self.word(pc) as usize;
        if n > 8 {
            let mut items = Vec::with_capacity(n);
            for _ in 0..n {
                let v = self.eval(cx, base, pc)?;
                items.push(v);
            }
            return Ok(Args::Many(items));
        }
        let mut items = [V::Nil; 8];
        for item in &mut items[..n] {
            *item = self.eval(cx, base, pc)?;
        }
        Ok(Args::Few(items, n))
    }

    /// The expression at `pc`, and `pc` past it.
    pub(crate) fn eval(&mut self, cx: &mut Cx, base: usize, pc: &mut usize) -> Res<V> {
        self.nodes += 1;
        let word = self.word(pc);
        let arg = (word >> 5) as usize;
        Ok(match word & 31 {
            form::X_NIL => V::Nil,
            form::X_TRUE => V::Bool(true),
            form::X_FALSE => V::Bool(false),
            form::X_NUM => V::Num(self.code.nums[arg]),
            form::X_STR => V::Str(S::of(arg as u32)),
            form::X_SLOT => self.stack[base + arg],
            form::X_KONST => self.konsts[arg],
            form::X_INDEX => {
                let t = self.eval(cx, base, pc)?;
                let k = self.eval(cx, base, pc)?;
                match (t, Key::of(k)) {
                    (V::Tab(t), Some(k)) => self.heap.tab(t).get(k),
                    (V::Tab(_), None) => V::Nil,
                    _ => return fail(&["a ", t.type_name(), " was indexed"]),
                }
            }
            form::X_CALL => {
                let f = self.eval(cx, base, pc)?;
                let args = self.args(cx, base, pc)?;
                self.call(cx, f, &args)?
            }
            form::X_COMPONENT => {
                let args = self.args(cx, base, pc)?;
                self.component(cx, arg, &args)?;
                V::Nil
            }
            form::X_LIB => {
                let lib = Lib::of(arg as u32);
                self.calls += 1;
                let args = self.args(cx, base, pc)?;
                (lib.run())(self, cx, lib, &args)?
            }
            form::X_NOT => V::Bool(!self.eval(cx, base, pc)?.truthy()),
            form::X_NEG => {
                let a = self.eval(cx, base, pc)?;
                V::Num(-arith(&self.heap, a)?)
            }
            form::X_LEN => match self.eval(cx, base, pc)? {
                V::Tab(t) => V::Num(self.heap.tab(t).len() as f64),
                V::Str(s) => V::Num(self.heap.str(s).len() as f64),
                other => return fail(&["# of a ", other.type_name()]),
            },
            op @ (form::X_AND | form::X_OR) => {
                let a = self.eval(cx, base, pc)?;
                let size = self.word(pc) as usize;
                if a.truthy() == (op == form::X_AND) {
                    self.eval(cx, base, pc)?
                } else {
                    *pc += size;
                    a
                }
            }
            form::X_BIN => {
                let op = OPS[arg];
                let a = self.eval(cx, base, pc)?;
                let b = self.eval(cx, base, pc)?;
                self.binary(op, a, b)?
            }
            form::X_IF => {
                let c = self.eval(cx, base, pc)?.truthy();
                let size = self.word(pc) as usize;
                if c {
                    let v = self.eval(cx, base, pc)?;
                    let other = self.word(pc) as usize;
                    *pc += other;
                    v
                } else {
                    *pc += size;
                    self.word(pc);
                    self.eval(cx, base, pc)?
                }
            }
            form::X_LIST => {
                let items = self.args(cx, base, pc)?;
                let mut tab = self.heap.fresh();
                tab.list.extend_from_slice(&items);
                self.heap.table(tab)
            }
            form::X_RECORD => {
                let mut tab = self.heap.fresh();
                for _ in 0..arg {
                    let key = S::of(self.word(pc));
                    let value = self.eval(cx, base, pc)?;
                    tab.set(Key::Str(key), value);
                }
                self.heap.table(tab)
            }
            _ => {
                // `X_FUNC`.
                let mut captured = self.heap.fresh_list();
                let (from, n) = self.code.funcs[arg].captures;
                captured
                    .extend(self.code.code[from..from + n].iter().map(|at| self.stack[base + *at as usize]));
                self.heap.func(Callable::Made(arg as u32, captured))
            }
        })
    }

    fn binary(&mut self, op: form::Op, a: V, b: V) -> Res<V> {
        use form::Op;
        let h = &self.heap;
        Ok(match op {
            Op::Eq => V::Bool(a.same(b)),
            Op::Ne => V::Bool(!a.same(b)),
            Op::Concat => {
                let mut out = std::mem::take(&mut self.heap.scratch);
                for v in [a, b] {
                    match v {
                        V::Str(s) => out.push_str(self.heap.str(s)),
                        V::Num(n) => super::value::write_number(&mut out, n),
                        other => return fail(&["a string was wanted, not a ", other.type_name()]),
                    }
                }
                self.heap.scratch = out;
                V::Str(self.heap.intern_scratch())
            }
            Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                let order = match (a, b) {
                    (V::Num(x), V::Num(y)) => x.partial_cmp(&y),
                    (V::Str(x), V::Str(y)) => Some(h.str(x).as_bytes().cmp(h.str(y).as_bytes())),
                    _ => return fail(&["a ", a.type_name(), " compared with a ", b.type_name()]),
                };
                use std::cmp::Ordering::*;
                V::Bool(match (op, order) {
                    (_, None) => false,
                    (Op::Lt, Some(o)) => o == Less,
                    (Op::Le, Some(o)) => o != Greater,
                    (Op::Gt, Some(o)) => o == Greater,
                    (_, Some(o)) => o != Less,
                })
            }
            _ => {
                let (x, y) = (arith(h, a)?, arith(h, b)?);
                V::Num(match op {
                    Op::Add => x + y,
                    Op::Sub => x - y,
                    Op::Mul => x * y,
                    Op::Div => x / y,
                    // Luau's: a - floor(a / b) * b.
                    _ => x - (x / y).floor() * y,
                })
            }
        })
    }
}
