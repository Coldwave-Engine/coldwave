//! A screen costs what changed. A component is a list of bindings: each statement at the
//! top of its function, which the compiler leads with the statements before it whose
//! values it reads and the props keys it reads (`form::Writer::bindings`). Each run keeps
//! the component's slots as the run left them, and what each statement read (fields, the
//! focus, the frame, keys, actions, tuning, its state's cells) and did (handlers, in order,
//! the state slots it saw, the components it rendered). When the component is rendered
//! again:
//! - nothing it read changed and its props are the same: it is replayed, every
//!   statement's handlers and slots taken as they were, each component it rendered asked
//!   the same in turn;
//! - else only the statements whose reads changed run, with those that read a props key
//!   that changed, a local that changed when it ran again, and the eager ones (which the
//!   compiler marks: they may do more than their inputs decide); every other statement is
//!   replayed in its place, in order.
//!
//! Why the world is the same either way: a statement's writes are a function of what it
//! reads; with that the same, each write is the value the runtime last wrote (`R.put`,
//! `R.look`, `R.tween` write only a value that differs from that), an effect's or a memo's
//! dependencies are the same so it does nothing, its handlers are the same closures over
//! the same values, and every table or function its code could compare by identity is made
//! by an eager statement, so it is made anew as a full render would. An effect with no
//! dependencies runs at every render, so its statement always runs. Statements run in the
//! order a full run runs them, so effects are queued and handlers listed in the same order.
//! What is kept is a cache outside the world, thrown away when the world is put back, as
//! the runtime's other caches are: the first step after runs everything.

use super::form::ST_LOCAL;
use super::run::{fail, Cx, Res};
use super::value::{Heap, Key, S, T, V};
use super::Screens;

/// Something a run read that is not its props.
#[derive(Clone, Copy)]
pub(crate) enum Read {
    Field(S, S, S, V),
    Focus(Option<frost_core::Entity>),
    Frame(f64, f64),
    /// The keys of an action, a key a line.
    Keys(S, S),
    Action(S, f64),
    Tuning(S, f64),
    /// A state cell (`useState`) and its value.
    Cell(T, f64, V),
    /// An effect with no dependencies: it runs at every render.
    Always,
}

/// What a run did that a replay does again, in order.
#[derive(Clone, Copy)]
pub(crate) enum Item {
    Listener(S, V, bool),
    Seen(S),
    Child(S),
}

/// One component's last run, by its state path; reads and items by the statement that
/// made them.
#[derive(Default)]
pub(crate) struct Rec {
    at: usize,
    args: Vec<V>,
    slots: Vec<V>,
    reads: Vec<(u32, Read)>,
    trace: Vec<(u32, Item)>,
    visited: u64,
    /// The statements the run went through: fewer than all when it returned early.
    end: usize,
}

/// Props as a component compares them: shallow, by value.
fn same_props(h: &Heap, a: V, b: V) -> bool {
    match (a, b) {
        (V::Tab(x), V::Tab(y)) => {
            let (x, y) = (h.tab(x), h.tab(y));
            x.list.len() == y.list.len()
                && x.map.len() == y.map.len()
                && x.list.iter().zip(&y.list).all(|(p, q)| p.same(*q))
                && x.map.iter().all(|(k, v)| y.map.iter().any(|(l, w)| k == l && v.same(*w)))
        }
        (x, y) => x.same(y),
    }
}

/// A props key's value.
fn prop(h: &Heap, props: V, key: S) -> V {
    match props {
        V::Tab(t) => h.tab(t).get(Key::Str(key)),
        _ => V::Nil,
    }
}

/// A statement's flags in a run (`Screens::flags`): what it read changed; its local
/// changed when it ran.
const READ: u8 = 1;
const MOVED: u8 = 2;

impl Screens {
    // The runs under way keep what they read and did on two stacks, by the statement
    // running (`frames`, one a run): a run's own are above where it began, and are its
    // record's when it ends.

    pub(crate) fn record(&mut self, read: Read) {
        if let Some(&stmt) = self.frames.last() {
            self.reads.push((stmt, read));
        }
    }

    pub(crate) fn trace(&mut self, item: Item) {
        if let Some(&stmt) = self.frames.last() {
            self.items.push((stmt, item));
        }
    }

    /// A component rendered by the screens or by another component: `(props, P, H)`.
    pub(crate) fn component(&mut self, cx: &mut Cx, at: usize, args: &[V]) -> Res<()> {
        let Some(V::Str(path)) = args.get(2).copied() else {
            return fail(&["a component is rendered under its state's path"]);
        };
        self.trace(Item::Child(path));
        self.visit(cx, path, Some((at, args)))
    }

    /// A component visited: replayed, run in part, or run whole. `called` is how it was
    /// called now, or nothing when its parent was replayed (then its last call stands).
    fn visit(&mut self, cx: &mut Cx, path: S, called: Option<(usize, &[V])>) -> Res<()> {
        let kept = self.recs.take(&path);
        let whole = match (&kept, called) {
            (None, _) => true,
            (Some(rec), called) => {
                !self.skip
                    || rec.visited + 1 != self.pass
                    || called.is_some_and(|(at, args)| {
                        rec.at != at
                            || args.len() != rec.args.len()
                            || args.iter().zip(&rec.args).skip(1).any(|(a, b)| !a.same(*b))
                    })
            }
        };
        let mut rec = match kept {
            Some(rec) => rec,
            None if called.is_some() => Rec::default(),
            None => return fail(&["a component's last run is not kept"]),
        };
        let at = called.map_or(rec.at, |(at, _)| at);
        let start = self.code.funcs[self.code.components[at] as usize].body.0;
        let n = self.code.code[start] as usize;
        let mark = self.flags.len();
        self.flags.resize(mark + n, 0);
        let mut moved = whole;
        if !whole {
            for (i, read) in &rec.reads {
                if !self.unchanged(cx, read) {
                    self.flags[mark + *i as usize] |= READ;
                    moved = true;
                }
            }
        }
        let props = match called {
            Some((_, args)) if !whole => {
                let (was, now) = (rec.args[0], args[0]);
                let same = same_props(&self.heap, was, now);
                moved |= !same;
                (!same).then_some(was)
            }
            _ => None,
        };
        let done = if moved {
            if let Some((_, args)) = called {
                rec.args.clear();
                rec.args.extend_from_slice(args);
            }
            self.walk(cx, at, &mut rec, whole, props, mark)
        } else {
            self.replay(cx, &rec)
        };
        self.flags.truncate(mark);
        // A run that failed is kept as never visited: the next runs it whole.
        rec.at = at;
        rec.visited = if done.is_ok() { self.pass } else { 0 };
        self.recs.insert(path, rec);
        done
    }

    /// Runs the statements of a component that must run (all of them when `whole`) and
    /// replays the others in place. `props`: the props before, when they changed.
    fn walk(
        &mut self,
        cx: &mut Cx,
        at: usize,
        rec: &mut Rec,
        whole: bool,
        props: Option<V>,
        mark: usize,
    ) -> Res<()> {
        if whole {
            self.runs += 1;
        } else {
            self.partial += 1;
        }
        let f = &self.code.funcs[self.code.components[at] as usize];
        let (slots, (start, _)) = (f.slots as usize, f.body);
        let base = self.stack.len();
        if whole || rec.slots.len() != slots {
            self.stack.extend(rec.args.iter().take(slots).copied());
            self.stack.resize(base + slots, V::Nil);
        } else {
            self.stack.extend_from_slice(&rec.slots);
            for (i, arg) in rec.args.iter().take(slots).enumerate() {
                self.stack[base + i] = *arg;
            }
        }
        let now = rec.args.first().copied().unwrap_or_default();
        let old_end = if whole { 0 } else { rec.end };
        let (reads, trace) = (std::mem::take(&mut rec.reads), std::mem::take(&mut rec.trace));
        let (from_reads, from_items) = (self.reads.len(), self.items.len());
        self.frames.push(0);
        let n = self.code.code[start] as usize;
        let mut pc = start + 1;
        let (mut r, mut t) = (0, 0);
        let mut end = n;
        let mut done = Ok(());
        for i in 0..n {
            let head = self.code.code[pc] as usize;
            let deps = pc + 1..pc + 1 + (head >> 1);
            let size = self.code.code[deps.end] as usize;
            let body = deps.end + 1;
            pc = body + size;
            let mut run = whole || i >= old_end || head & 1 != 0 || self.flags[mark + i] & READ != 0;
            if !run {
                run = deps.into_iter().any(|d| {
                    let dep = self.code.code[d];
                    match dep & 3 {
                        0 => self.flags[mark + (dep >> 2) as usize] & MOVED != 0,
                        1 => props.is_some_and(|was| {
                            let key = S::of(dep >> 2);
                            !prop(&self.heap, was, key).same(prop(&self.heap, now, key))
                        }),
                        _ => props.is_some(),
                    }
                });
            }
            let stmt = i as u32;
            // This statement's reads and items of the last run: kept or made again.
            let (r0, t0) = (r, t);
            while reads.get(r).is_some_and(|(s, _)| *s == stmt) {
                r += 1;
            }
            while trace.get(t).is_some_and(|(s, _)| *s == stmt) {
                t += 1;
            }
            if let Some(at) = self.frames.last_mut() {
                *at = stmt;
            }
            done = if run {
                self.bindings += 1;
                let word = self.code.code[body];
                let local = (word & 7 == ST_LOCAL).then_some(base + (word >> 3) as usize);
                let before = local.map_or(V::Nil, |at| self.stack[at]);
                self.statement(cx, base, body, body + size).map(|back| {
                    if local.is_some_and(|at| whole || !before.same(self.stack[at])) {
                        self.flags[mark + i] |= MOVED;
                    }
                    if back {
                        end = i + 1;
                    }
                })
            } else {
                // The statement that returned last time, not run, returns again.
                if i + 1 == old_end && old_end < n {
                    end = old_end;
                }
                self.reads.extend_from_slice(&reads[r0..r]);
                trace[t0..t].iter().try_for_each(|&(_, item)| {
                    self.items.push((stmt, item));
                    self.redo(cx, item)
                })
            };
            if done.is_err() || end != n {
                break;
            }
        }
        self.frames.pop();
        rec.slots.clear();
        rec.slots.extend_from_slice(&self.stack[base..base + slots]);
        self.stack.truncate(base);
        let (mut reads, mut trace) = (reads, trace);
        reads.clear();
        reads.extend_from_slice(&self.reads[from_reads..]);
        trace.clear();
        trace.extend_from_slice(&self.items[from_items..]);
        self.reads.truncate(from_reads);
        self.items.truncate(from_items);
        (rec.reads, rec.trace) = (reads, trace);
        rec.end = end;
        done
    }

    /// An item of a statement not run, done again.
    fn redo(&mut self, cx: &mut Cx, item: Item) -> Res<()> {
        match item {
            Item::Listener(name, f, press) => self.c.listeners.push((name, f, press)),
            Item::Seen(slot) => self.c.seen.insert(slot, ()),
            Item::Child(child) => return self.visit(cx, child, None),
        }
        Ok(())
    }

    fn replay(&mut self, cx: &mut Cx, rec: &Rec) -> Res<()> {
        self.skipped += 1;
        for (_, item) in &rec.trace {
            self.redo(cx, *item)?;
        }
        Ok(())
    }

    fn unchanged(&mut self, cx: &mut Cx, read: &Read) -> bool {
        match read {
            Read::Field(name, component, field, kept) => {
                let Some(e) = self.node(cx.world, *name) else { return false };
                let Some(id) = cx.world.component(self.heap.str(*component)) else { return false };
                cx.world.get(e, id, self.heap.str(*field)).is_ok_and(|now| self.heap.is_field(&now, *kept))
            }
            Read::Focus(kept) => frost_core::Focused::focused(&crate::FocusRead, cx.world) == *kept,
            Read::Frame(w, h) => cx.host.frame() == (*w, *h),
            Read::Keys(action, kept) => cx.host.keys_are(self.heap.str(*action), self.heap.str(*kept)),
            Read::Action(action, kept) => cx.host.action(self.heap.str(*action)) == *kept,
            Read::Tuning(name, kept) => cx.host.tuning(self.heap.str(*name)) == Some(*kept),
            Read::Cell(t, i, kept) => self.heap.tab(*t).get(Key::Num(*i)).same(*kept),
            Read::Always => false,
        }
    }
}

impl Rec {
    /// What this record holds that must outlive the step (`Screens::collect`).
    pub(crate) fn mark(&self, marks: &mut super::value::Marks) {
        self.args.iter().chain(&self.slots).for_each(|v| marks.v(*v));
        for (_, read) in &self.reads {
            match read {
                Read::Field(a, b, c, v) => {
                    [a, b, c].into_iter().for_each(|s| marks.s(*s));
                    marks.v(*v);
                }
                Read::Keys(a, b) => [a, b].into_iter().for_each(|s| marks.s(*s)),
                Read::Action(s, _) | Read::Tuning(s, _) => marks.s(*s),
                Read::Cell(t, _, v) => {
                    marks.v(V::Tab(*t));
                    marks.v(*v);
                }
                Read::Focus(_) | Read::Frame(..) | Read::Always => {}
            }
        }
        for (_, item) in &self.trace {
            match item {
                Item::Listener(s, v, _) => {
                    marks.s(*s);
                    marks.v(*v);
                }
                Item::Seen(s) | Item::Child(s) => marks.s(*s),
            }
        }
    }
}
