//! A game's screens (UI 2) run by the engine: the compiler's tree of each component
//! (`form.rs`) evaluated in Rust on the world, with no script machine, for a game in any
//! language. It keeps its state in the world under the screens' name and in the shape the
//! Luau runtime it replaced kept it, so every run recorded before is the same world to the
//! bit.

pub mod form;
mod lib;
mod memo;
pub mod numbers;
mod run;
mod value;

use frost_core::{Data, Entity, Value, World};

use run::{fail, said as run_said, Cx, Res};
use value::{Heap, Key, Names, Tab, S, T, V};

/// What the screens ask of the engine that is not the world.
pub trait Host {
    /// Whether the action was pressed in this step (`input.just_pressed`).
    fn just_pressed(&self, action: &str) -> bool;
    /// The action's value (`input.get`).
    fn action(&self, action: &str) -> f64;
    /// The keys bound to the action on the device used last (`input.keys`).
    fn keys(&self, action: &str) -> Vec<String>;
    /// Whether those keys are `kept` (a key a line), asked every step a component that read
    /// them is replayed: a host answers it with nothing made where it can.
    fn keys_are(&self, action: &str, kept: &str) -> bool {
        self.keys(action).join("\n") == kept
    }
    /// The frame's size (`frame.size`).
    fn frame(&self) -> (f64, f64);
    /// A tuning value.
    fn tuning(&self, name: &str) -> Option<f64>;
    /// Starts a scene once the step is over (`scene.load`).
    fn load(&mut self, scene: &str);
    /// Takes a field to a value over a time (`tween`).
    fn tween(&mut self, world: &mut World, tween: Tween<'_>) -> Result<(), String>;
}

/// A transition asked of the engine: a thing's field taken to a value over a time.
pub struct Tween<'a> {
    /// The thing.
    pub entity: Entity,
    /// Its component and field.
    pub component: &'a str,
    /// The field.
    pub field: &'a str,
    /// Where the field goes.
    pub to: f64,
    /// How long it takes.
    pub seconds: f64,
    /// The easing's name.
    pub ease: &'a str,
}

/// What the runtime keeps that is not the world's: made again after the world is put
/// back.
/// A node's field, by the node's name: what the runtime last wrote is kept by it.
type Place = (S, S, S);

/// What the runtime keeps that is not the world's: made again after the world is put
/// back.
#[derive(Default)]
struct Cache {
    /// The nodes found by name; one not found is looked for again.
    ent: Names<Entity>,
    /// The start of a scene the caches are of (`state.scenes`).
    scene: f64,
    /// What was last written, by the node's name: each field's value.
    last: Names<Vec<(S, S, V)>>,
    listeners: Vec<(S, V, bool)>,
    fns: Names<V>,
    seen: Names<()>,
    effects: Vec<(T, f64, V)>,
    dirty: bool,
    /// What the runtime makes once (`lib::kept`).
    made: Vec<(Made, V)>,
}

/// What a value kept in `Cache::made` is made of.
#[derive(Clone, Copy, PartialEq)]
enum Made {
    /// `useState`'s setter: its slot table and its number.
    Setter(T, f64),
    /// `useField`'s setter.
    Writer(S, S, S),
    /// The frame: its fit and its size.
    Frame(f64, f64, f64),
}

/// A screen as the evaluator keeps it: its names made strings of the heap.
struct Screen {
    root: S,
    component: usize,
    name: S,
    focus: Vec<S>,
    dialogs: Vec<S>,
    controls: Vec<S>,
    parents: Names<S>,
}

/// The screens of a game, ready to step.
pub struct Screens {
    heap: Heap,
    code: form::Code,
    screens: Vec<Screen>,
    konsts: Vec<V>,
    /// The runtime's `state`, kept in the world under `name`.
    state: T,
    name: String,
    /// The world's version of `name` this table last matched.
    seen: u64,
    c: Cache,
    stack: Vec<V>,
    roots: Names<Vec<S>>,
    /// Each component's last run, the runs under way, and how many renders so far.
    recs: Names<memo::Rec>,
    frames: Vec<u32>,
    reads: Vec<(u32, memo::Read)>,
    items: Vec<(u32, memo::Item)>,
    pass: u64,
    /// Whether a component whose inputs did not change is replayed and not run.
    skip: bool,
    /// Each run's flags by statement (`memo::READ`, `memo::MOVED`), the runs' one above
    /// another.
    flags: Vec<u8>,
    /// Whether anything of `state` but the clock changed since it was last stored.
    touched: bool,
    /// Each screen's arguments to its root component, made once.
    root_args: Vec<[V; 3]>,
    clock_key: Key,
    /// Components run, for a profile and the tests.
    pub runs: u64,
    /// Components replayed, their inputs as they were.
    pub skipped: u64,
    /// Components run in part, their other statements replayed.
    pub partial: u64,
    /// Statements run (bindings), whole runs' and partial runs'.
    pub bindings: u64,
    /// The screen being rendered, which a shipped player's error names.
    now: Option<S>,
    /// Expressions evaluated, for a profile.
    pub nodes: u64,
    /// What the screens did that the world or the game sees, in order, when asked for: the
    /// tools' alone (`Screens::trail`).
    #[cfg(feature = "sentences")]
    trail: Option<Vec<String>>,
    /// The engine's functions called, for a profile.
    pub calls: u64,
}

/// The keys of `state` a scene starts afresh.
const FRESH: [&str; 5] = ["ui", "timers", "focused", "opened", "tweened"];

impl Screens {
    /// The screens of `form`, keeping their state in the world under `name`.
    pub fn new(form: &str, name: &str, world: &mut World, host: &mut dyn Host) -> Result<Screens, String> {
        let mut heap = Heap::default();
        let Some((nums, code)) = form::read(form, &mut heap) else {
            return fail(&["not a form this engine reads: make it again with this `frost`"]);
        };
        // The header, read where it lies: functions, constants, components, screens.
        let mut at = 0;
        let next = |at: &mut usize| {
            *at += 1;
            code.get(*at - 1).copied().unwrap_or(0) as usize
        };
        let names = |at: &mut usize| (0..next(at)).map(|_| S::of(next(at) as u32)).collect::<Vec<_>>();
        let mut funcs = Vec::new();
        for _ in 0..next(&mut at) {
            let n = next(&mut at);
            let captures = (at, n);
            at += n;
            let (params, slots, start) = (next(&mut at) as u32, next(&mut at) as u32, next(&mut at));
            funcs.push(form::Fun { captures, params, slots, body: (start, start + next(&mut at)) });
        }
        let konsts: Vec<usize> = (0..next(&mut at)).map(|_| next(&mut at)).collect();
        let mut roots = Names::default();
        let components = (0..next(&mut at))
            .map(|_| {
                let name = S::of(next(&mut at) as u32);
                roots.insert(name, names(&mut at));
                next(&mut at) as u32
            })
            .collect();
        let screens = (0..next(&mut at))
            .map(|_| {
                let (name, root, component) =
                    (S::of(next(&mut at) as u32), S::of(next(&mut at) as u32), next(&mut at));
                let (focus, dialogs, controls) = (names(&mut at), names(&mut at), names(&mut at));
                let mut parents = Names::default();
                for _ in 0..next(&mut at) {
                    let child = S::of(next(&mut at) as u32);
                    parents.insert(child, S::of(next(&mut at) as u32));
                }
                Screen { name, root, component, focus, dialogs, controls, parents }
            })
            .collect::<Vec<_>>();
        // The code is after the header; where a body starts is said from there.
        let base = at;
        for f in &mut funcs {
            f.body = (f.body.0 + base, f.body.1 + base);
        }
        let code = form::Code { nums, funcs, components, code };
        for key in FRESH.iter().chain(&["clock", "scenes", "Node", "shown"]) {
            heap.intern(key);
        }
        heap.last();
        let mut state = Tab::default();
        for key in &FRESH[..4] {
            let fresh = heap.table(Tab::default());
            state.set(Key::Str(heap.intern(key)), fresh);
        }
        let clock_key = Key::Str(heap.intern("clock"));
        state.set(clock_key, V::Num(0.0));
        let V::Tab(state) = heap.table(state) else { unreachable!() };
        let root_args = screens
            .iter()
            .map(|screen| [heap.table(Tab::default()), V::Str(screen.name), V::Str(screen.name)])
            .collect();
        let mut screens = Screens {
            heap,
            code,
            screens,
            konsts: Vec::new(),
            state,
            name: name.to_owned(),
            seen: 0,
            c: Cache::default(),
            stack: Vec::new(),
            roots,
            recs: Names::default(),
            frames: Vec::new(),
            reads: Vec::new(),
            items: Vec::new(),
            pass: 0,
            skip: true,
            flags: Vec::new(),
            touched: true,
            root_args,
            clock_key,
            runs: 0,
            skipped: 0,
            partial: 0,
            bindings: 0,
            now: None,
            nodes: 0,
            #[cfg(feature = "sentences")]
            trail: None,
            calls: 0,
        };
        // A constant reads only those before it, from `konsts`.
        let mut cx = Cx { world, host };
        for pc in konsts {
            let mut pc = pc + base;
            let v = screens.eval(&mut cx, 0, &mut pc)?;
            screens.konsts.push(v);
        }
        // Made again while the game runs (a saved screen): what the screens kept goes on.
        match cx.world.state(&screens.name) {
            Some(held) => {
                screens.state = screens.filled(held);
                screens.seen = cx.world.state_version(&screens.name);
                screens.c.scene = screens.scenes();
            }
            None => screens.store(cx.world)?,
        }
        Ok(screens)
    }

    /// Whether a component whose inputs did not change is replayed (on unless said).
    pub fn set_skip(&mut self, on: bool) {
        self.skip = on;
    }

    /// Keeps, from now on, a line for each thing the screens do that the world or the game
    /// sees, in the order they do it (each write, transition, effect, handler, timer and
    /// event sent, and the world's checksum after each step), until taken with
    /// [`Screens::take_trail`]: what the test that the two ways of running a screen (in
    /// part and whole) are one compares.
    #[cfg(feature = "sentences")]
    pub fn trail(&mut self) {
        self.trail = Some(Vec::new());
    }

    /// The lines kept since the last time.
    #[cfg(feature = "sentences")]
    pub fn take_trail(&mut self) -> Vec<String> {
        self.trail.as_mut().map(std::mem::take).unwrap_or_default()
    }

    #[cfg(feature = "sentences")]
    pub(crate) fn mark(&mut self, line: impl FnOnce(&Screens) -> String) {
        if self.trail.is_some() {
            let line = line(self);
            if let Some(trail) = &mut self.trail {
                trail.push(line);
            }
        }
    }

    #[cfg(not(feature = "sentences"))]
    #[inline(always)]
    pub(crate) fn mark(&mut self, _: impl FnOnce(&Screens) -> String) {}

    /// A slot table's state path, for the trail.
    fn path_of(&self, slot: T) -> String {
        let ui = match self.heap.tab(self.state).get(Key::Str(self.heap.find("ui").expect("ui"))) {
            V::Tab(t) => t,
            _ => return String::new(),
        };
        let found = self.heap.tab(ui).map.iter().find(|(_, v)| v.same(V::Tab(slot)));
        match found {
            Some((Key::Str(path), _)) => self.heap.str(*path).to_owned(),
            _ => String::new(),
        }
    }

    fn filled(&mut self, held: &Data) -> T {
        match self.heap.fill(held) {
            V::Tab(t) => t,
            _ => match self.heap.table(Tab::default()) {
                V::Tab(t) => t,
                _ => unreachable!(),
            },
        }
    }

    fn forget(&mut self) {
        self.c = Cache::default();
        self.recs.clear();
        self.frames.clear();
        self.reads.clear();
        self.items.clear();
    }

    /// Lets go of what nothing the screens keep reaches, once a step has made enough: the
    /// roots, all of them, are marked here and nowhere else.
    fn collect(&mut self) {
        if self.heap.made < 1024.max(self.heap.live) {
            return;
        }
        let _span = frost_profile::span("screens.collect");
        let mut marks = self.heap.marks();
        marks.v(V::Tab(self.state));
        self.konsts
            .iter()
            .chain(self.root_args.iter().flatten())
            .chain(&self.stack)
            .for_each(|v| marks.v(*v));
        // The handlers and the slots seen are made again by the next render, from the
        // records, before they are used; the effects are run and gone by now.
        let c = &self.c;
        c.ent.iter().for_each(|(s, _)| marks.s(s));
        for (node, row) in c.last.iter() {
            marks.s(node);
            for (b, d, v) in row {
                [b, d].into_iter().for_each(|s| marks.s(*s));
                marks.v(*v);
            }
        }
        for (s, v) in c.fns.iter() {
            marks.s(s);
            marks.v(*v);
        }
        for (m, v) in &c.made {
            match *m {
                Made::Setter(t, _) => marks.v(V::Tab(t)),
                Made::Writer(a, b, d) => [a, b, d].into_iter().for_each(|s| marks.s(s)),
                Made::Frame(..) => {}
            }
            marks.v(*v);
        }
        for (path, rec) in self.recs.iter() {
            marks.s(path);
            rec.mark(&mut marks);
        }
        self.heap.sweep(marks);
    }

    fn table(&mut self, key: &str) -> T {
        let key = self.heap.intern(key);
        match self.heap.tab(self.state).get(Key::Str(key)) {
            V::Tab(t) => t,
            _ => match self.heap.table(Tab::default()) {
                V::Tab(t) => t,
                _ => unreachable!(),
            },
        }
    }

    fn number(&mut self, key: &str) -> f64 {
        let key = self.heap.intern(key);
        match self.heap.tab(self.state).get(Key::Str(key)) {
            V::Num(n) => n,
            _ => 0.0,
        }
    }

    fn scenes(&mut self) -> f64 {
        self.number("scenes")
    }

    fn clock(&mut self) -> f64 {
        self.number("clock")
    }

    // What the Luau host does around every call of a script: the state taken from the
    // world when the world was put back, and stored after.

    fn restore(&mut self, world: &World) -> Res<()> {
        let Some(held) = world.state(&self.name) else { return Ok(()) };
        let version = world.state_version(&self.name);
        if version == self.seen || self.heap.capture(self.state, 0)? == *held {
            self.seen = version;
            return Ok(());
        }
        self.state = self.filled(held);
        self.seen = version;
        // `on_restore`: the caches are made again from the state and the world, but the
        // nodes found by name while the game is in the same start of the same scene.
        let scenes = self.scenes();
        let ent = if self.c.scene == scenes { std::mem::take(&mut self.c.ent) } else { Names::default() };
        self.forget();
        self.c.scene = scenes;
        self.c.ent = ent;
        Ok(())
    }

    fn store(&mut self, world: &mut World) -> Res<()> {
        // Only the clock moved: it is written in place, the rest of the table left.
        if !self.touched && world.state_version(&self.name) == self.seen {
            let clock = self.clock();
            if let Some((Data::Table(entries), version)) = world.state_mut(&self.name) {
                if let Some((_, Data::Number(kept))) = entries
                    .iter_mut()
                    .find(|(k, _)| matches!(k, frost_core::DataKey::Text(t) if t == "clock"))
                {
                    *kept = clock;
                    self.seen = version;
                    return Ok(());
                }
            }
        }
        self.touched = false;
        let now = self.heap.capture(self.state, 0)?;
        if world.state(&self.name) == Some(&now) {
            self.seen = world.state_version(&self.name);
            return Ok(());
        }
        self.seen = world.set_state(&self.name, now);
        Ok(())
    }

    /// A scene started: every screen starts again (`on_scene`).
    pub fn on_scene(&mut self, world: &mut World, host: &mut dyn Host) -> Result<(), String> {
        self.restore(world)?;
        for key in FRESH {
            let (key, fresh) = (self.heap.intern(key), self.heap.table(Tab::default()));
            self.heap.tab_mut(self.state).set(Key::Str(key), fresh);
        }
        let scenes = self.scenes() + 1.0;
        let key = self.heap.intern("scenes");
        self.heap.tab_mut(self.state).set(Key::Str(key), V::Num(scenes));
        self.forget();
        self.c.scene = scenes;
        self.touched = true;
        let mut cx = Cx { world, host };
        self.c.dirty = true;
        let done = self.settle(&mut cx);
        self.store(cx.world)?;
        self.collect();
        done.map_err(|e| self.said(e))
    }

    /// An error as it is said: whole where the tools have the sentences, else the screen
    /// that stopped.
    fn said(&self, error: String) -> String {
        if !error.is_empty() {
            return error;
        }
        let screen = self.now.map_or("", |s| self.heap.str(s));
        ["the screen `", screen, "` stopped: play the game with `frost` to read why"].concat()
    }

    /// One step, after the game's own scripts.
    pub fn step(&mut self, world: &mut World, host: &mut dyn Host) -> Result<(), String> {
        let _span = frost_profile::span("screens");
        self.stack.clear();
        self.restore(world)?;
        // What the screens send outlives the step: the game's scripts read it in the next.
        world.keep_events();
        let mut cx = Cx { world, host };
        let (runs, skipped, nodes, calls, made) =
            (self.runs, self.skipped, self.nodes, self.calls, self.heap.made);
        let (partial, bindings) = (self.partial, self.bindings);
        let done = self.step_in(&mut cx);
        frost_profile::count("screens.runs", self.runs - runs);
        frost_profile::count("screens.replayed", self.skipped - skipped);
        frost_profile::count("screens.partial", self.partial - partial);
        frost_profile::count("screens.bindings", self.bindings - bindings);
        frost_profile::count("screens.nodes", self.nodes - nodes);
        frost_profile::count("screens.calls", self.calls - calls);
        frost_profile::count("screens.made", (self.heap.made - made) as u64);
        self.store(cx.world)?;
        self.collect();
        self.mark(|_| format!("step {:016x}", cx.world.checksum()));
        done.map_err(|e| self.said(e))
    }

    fn step_in(&mut self, cx: &mut Cx) -> Res<()> {
        self.c.dirty = true;
        self.settle(cx)?;
        // The step's events as they stand now: what a handler sends is heard in the next.
        // With none queued for any listener, nothing is made.
        let count = self.c.listeners.len();
        let any = {
            let world = &*cx.world;
            let (listeners, heap) = (&self.c.listeners, &self.heap);
            world.events().iter().any(|e| {
                let name = world.event_name(e.id);
                listeners.iter().any(|(n, _, press)| !press && heap.str(*n) == name)
            })
        };
        let mut heard: Vec<(S, Vec<V>)> = Vec::new();
        if any {
            for at in 0..count {
                let (name, press) = (self.c.listeners[at].0, self.c.listeners[at].2);
                if !press && !heard.iter().any(|(n, _)| *n == name) {
                    let events = self.events(cx.world, name);
                    heard.push((name, events));
                }
            }
        }
        for at in 0..count {
            let (name, f, press) = self.c.listeners[at];
            if press {
                if cx.host.just_pressed(self.heap.str(name)) {
                    self.mark(|s| ["press ", s.heap.str(name)].concat());
                    self.call(cx, f, &[])?;
                }
            } else if let Some((_, events)) = heard.iter().find(|(n, _)| *n == name) {
                for e in events.clone() {
                    self.mark(|s| ["hear ", s.heap.str(name)].concat());
                    self.call(cx, f, &[e])?;
                }
            }
        }
        let clock = self.clock() + 1.0;
        let key = self.clock_key;
        self.heap.tab_mut(self.state).set(key, V::Num(clock));
        let timers = self.table("timers");
        let mut due: Vec<S> = Vec::new();
        for (key, at) in &self.heap.tab(timers).map {
            if let (Key::Str(key), V::Num(at)) = (key, at) {
                if *at <= clock {
                    due.push(*key);
                }
            }
        }
        // In byte order, by insertion: a step has a handful due, and a sort of the
        // library's is kilobytes of the player for them.
        for at in 1..due.len() {
            let mut i = at;
            while i > 0 && self.heap.str(due[i - 1]).as_bytes() > self.heap.str(due[i]).as_bytes() {
                due.swap(i - 1, i);
                i -= 1;
            }
        }
        for key in due {
            self.touched = true;
            self.heap.tab_mut(timers).set(Key::Str(key), V::Nil);
            if let Some(f) = self.c.fns.get(&key).copied() {
                self.mark(|s| ["timer ", s.heap.str(key)].concat());
                self.call(cx, f, &[])?;
            }
        }
        self.settle(cx)
    }

    /// `events(name)` as a script reads it: a table for each.
    fn events(&mut self, world: &World, name: S) -> Vec<V> {
        let mut out = Vec::new();
        let (entity, other, value) =
            (self.heap.intern("entity"), self.heap.intern("other"), self.heap.intern("value"));
        for e in world.events() {
            if world.event_name(e.id) != self.heap.str(name) {
                continue;
            }
            let mut row = Tab::default();
            if let Some(thing) = e.entity {
                row.set(Key::Str(entity), V::Num(encode(thing)));
            }
            if let Some(thing) = e.other {
                row.set(Key::Str(other), V::Num(encode(thing)));
            }
            if let Some(v) = &e.value {
                row.set(Key::Str(value), self.heap.of_field(v));
            }
            out.push(self.heap.table(row));
        }
        out
    }

    fn settle(&mut self, cx: &mut Cx) -> Res<()> {
        let mut passes = 0;
        while self.c.dirty {
            self.c.dirty = false;
            passes += 1;
            if passes > 16 {
                return fail(&["a screen kept changing what it keeps: an effect sets state its own dependencies change by"]);
            }
            self.render(cx)?;
        }
        self.focus(cx.world)
    }

    fn render(&mut self, cx: &mut Cx) -> Res<()> {
        self.pass += 1;
        self.c.listeners.clear();
        self.c.seen.clear();
        self.c.effects.clear();
        for at in 0..self.screens.len() {
            if self.node(cx.world, self.screens[at].root).is_some() {
                let args = self.root_args[at];
                self.now = Some(self.screens[at].name);
                self.component(cx, self.screens[at].component, &args)?;
            }
        }
        let (ui, timers) = (self.table("ui"), self.table("timers"));
        let before = (self.heap.tab(ui).map.len(), self.heap.tab(timers).map.len());
        let seen = &self.c.seen;
        self.heap.tab_mut(ui).map.retain(|(k, _)| matches!(k, Key::Str(path) if seen.contains(path)));
        let mut gone = Vec::new();
        for (k, _) in &self.heap.tab(timers).map {
            let Key::Str(key) = k else { continue };
            // "^(.*):%d+$": the path before the last `:` and digits.
            let kept = match self.heap.str(*key).rsplit_once(':') {
                Some((path, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
                    self.heap.find(path).is_some_and(|path| seen.contains(&path))
                }
                _ => false,
            };
            if !kept {
                gone.push(*k);
            }
        }
        self.heap.tab_mut(timers).map.retain(|(k, _)| !gone.contains(k));
        if before != (self.heap.tab(ui).map.len(), self.heap.tab(timers).map.len()) {
            self.touched = true;
            // A component gone takes its setters.
            let (made, heap) = (&mut self.c.made, &self.heap);
            made.retain(|(m, _)| match m {
                Made::Setter(t, _) => heap.tab(ui).map.iter().any(|(_, v)| v.same(V::Tab(*t))),
                _ => true,
            });
        }
        let effects = std::mem::take(&mut self.c.effects);
        if !effects.is_empty() {
            self.touched = true;
        }
        for (slot, i, f) in effects {
            self.heap.scratch.push('c');
            value::write_number(&mut self.heap.scratch, i);
            let key = Key::Str(self.heap.intern_scratch());
            if let V::Tab(ids) = self.heap.tab(slot).get(key) {
                for id in self.heap.tab(ids).list.clone() {
                    self.stop(id);
                }
            }
            self.mark(|s| format!("effect {} {i}", s.path_of(slot)));
            let r = self.call(cx, f, &[])?;
            self.heap.tab_mut(slot).set(key, r);
        }
        Ok(())
    }

    fn visible(&mut self, world: &World, name: S, at: usize) -> bool {
        let mut here = Some(name);
        while let Some(name) = here {
            let Some(e) = self.node(world, name) else { return false };
            if !matches!(
                world.component("Node").map(|c| world.get(e, c, "shown")),
                Some(Ok(Value::Bool(true)))
            ) {
                return false;
            }
            here = self.screens[at].parents.get(&name).copied();
        }
        true
    }

    fn focus(&mut self, world: &mut World) -> Res<()> {
        // The dialogs first (one that closed gives the focus back), then the nodes
        // `autoFocus` gives it to as they are shown: each kept as shown or not.
        let mut given = false;
        for pass in 0..2 {
            let kept = self.table(if pass == 0 { "opened" } else { "focused" });
            for at in 0..self.screens.len() {
                let n = if pass == 0 { self.screens[at].dialogs.len() } else { self.screens[at].focus.len() };
                for i in 0..n {
                    let name =
                        if pass == 0 { self.screens[at].dialogs[i] } else { self.screens[at].focus[i] };
                    let e = self.node(world, name);
                    let shown = e.is_some() && self.visible(world, name, at);
                    let key = Key::Str(name);
                    let was = self.heap.tab(kept).get(key).truthy();
                    if pass == 0 && was && !shown {
                        given = true;
                    }
                    if pass == 1 && shown && !was && !given {
                        if let Some(e) = e {
                            frost_core::ask_focus(world, e);
                        }
                        given = true;
                    }
                    if was != shown {
                        self.touched = true;
                        self.heap.tab_mut(kept).set(key, if shown { V::Bool(true) } else { V::Nil });
                    }
                }
            }
        }
        Ok(())
    }

    fn node(&mut self, world: &World, name: S) -> Option<Entity> {
        if let Some(e) = self.c.ent.get(&name) {
            return Some(*e);
        }
        let e = world.named(self.heap.str(name))?;
        self.c.ent.insert(name, e);
        Some(e)
    }

    fn component_id(&self, world: &World, component: S) -> Res<frost_core::ComponentId> {
        match world.component(self.heap.str(component)) {
            Some(id) => Ok(id),
            None => fail(&["no component `", self.heap.str(component), "`"]),
        }
    }

    fn read(&mut self, world: &World, e: Entity, component: S, field: S) -> Res<V> {
        let id = self.component_id(world, component)?;
        let value = world.get(e, id, self.heap.str(field)).map_err(run_said)?;
        Ok(self.heap.of_field(&value))
    }

    fn write(&mut self, world: &mut World, e: Entity, component: S, field: S, value: V) -> Res<()> {
        self.mark(|s| {
            let h = &s.heap;
            format!("write {} {}.{} {}", e.index(), h.str(component), h.str(field), run::shown(h, value))
        });
        let id = self.component_id(world, component)?;
        let field = self.heap.str(field);
        let like = world.get(e, id, field).map_err(run_said)?;
        let Some(value) = self.heap.to_field(value, &like) else {
            return fail(&[self.heap.str(component), ".", field, " cannot take a ", value.type_name()]);
        };
        frost_profile::count("screens.writes", 1);
        world.set(e, id, field, value).map_err(run_said)
    }

    fn put(&mut self, world: &mut World, place: Place, value: V) -> Res<()> {
        let (node, component, field) = place;
        let at = |row: &Vec<(S, S, V)>| row.iter().position(|(c, f, _)| *c == component && *f == field);
        if let Some(row) = self.c.last.get(&node) {
            if at(row).is_some_and(|i| row[i].2.same(value)) {
                return Ok(());
            }
        }
        if let Some(e) = self.node(world, node) {
            self.write(world, e, component, field, value)?;
            match self.c.last.get_mut(&node) {
                Some(row) => match at(row) {
                    Some(i) => row[i].2 = value,
                    None => row.push((component, field, value)),
                },
                None => self.c.last.insert(node, vec![(component, field, value)]),
            }
        }
        Ok(())
    }

    fn stop(&mut self, key: V) {
        self.mark(|s| ["stop ", &run::shown(&s.heap, key)].concat());
        if let Some(key) = Key::of(key) {
            let timers = self.table("timers");
            self.heap.tab_mut(timers).set(key, V::Nil);
        }
    }

    fn tween(&mut self, cx: &mut Cx, (name, component, field): Place, value: V, ms: f64, ease: S) -> Res<()> {
        // Where it is going is kept in `state.tweened`, so a game put back eases as the
        // game that went on did.
        let tweened_key = Key::Str(self.heap.intern("tweened"));
        let tweened = match self.heap.tab(self.state).get(tweened_key) {
            V::Tab(t) => t,
            _ => {
                let t = self.heap.table(Tab::default());
                self.heap.tab_mut(self.state).set(tweened_key, t);
                self.touched = true;
                let V::Tab(t) = t else { unreachable!() };
                t
            }
        };
        let mut key = std::mem::take(&mut self.heap.scratch);
        for (at, part) in [name, component, field].into_iter().enumerate() {
            if at > 0 {
                key.push('\0');
            }
            key.push_str(self.heap.str(part));
        }
        self.heap.scratch = key;
        let key = Key::Str(self.heap.intern_scratch());
        let was = self.heap.tab(tweened).get(key);
        if was.same(value) {
            return Ok(());
        }
        if let Some(e) = self.node(cx.world, name) {
            if matches!(was, V::Nil) {
                self.write(cx.world, e, component, field, value)?;
            } else {
                let V::Num(to) = value else { return fail(&["a transition takes a number"]) };
                let h = &self.heap;
                let tween = Tween {
                    entity: e,
                    component: h.str(component),
                    field: h.str(field),
                    to,
                    seconds: ms / 1000.0,
                    ease: h.str(ease),
                };
                cx.host.tween(cx.world, tween)?;
                self.mark(|s| format!("tween {} {} {to} {ms}", s.heap.str(name), s.heap.str(field)));
            }
            self.heap.tab_mut(tweened).set(key, value);
            self.touched = true;
        }
        Ok(())
    }

    /// Two values alike by what they hold, as the runtime compares dependencies: a table
    /// by its keys and values, never by identity.
    fn alike(&self, a: V, b: V) -> bool {
        match (a, b) {
            (V::Tab(a), V::Tab(b)) => {
                let (a, b) = (self.heap.tab(a), self.heap.tab(b));
                let n = |t: &Tab| t.list.len() + t.map.len();
                n(a) == n(b) && a.pairs().all(|(k, v)| b.pairs().any(|(l, w)| k == l && self.alike(v, w)))
            }
            (a, b) => a.same(b),
        }
    }

    /// What the screens keep, as the world holds it (for tests).
    pub fn kept(&self) -> Result<Data, String> {
        self.heap.capture(self.state, 0)
    }
}

/// The number a script sees for an entity.
fn encode(entity: Entity) -> f64 {
    f64::from(entity.generation()) * 4_294_967_296.0 + f64::from(entity.index())
}
