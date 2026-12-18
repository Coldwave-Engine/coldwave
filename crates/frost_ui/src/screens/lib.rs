//! The engine's functions a screen calls (`form::Lib`): one small function each, found by
//! the call's number in one table (`Lib::run`), each taking its arguments as a borrowed
//! slice of values.

use frost_core::Value;

use super::form::Lib;
use super::memo::{Item, Read};
use super::run::{fail, listed, num, said as run_said, shown, text, Cx, Res};
use super::value::{number_text, Callable, Key, Tab, S, T, V};
use super::{Made, Screens};

/// A function of the engine's, as the table holds it.
pub type Builtin = fn(&mut Screens, &mut Cx, Lib, &[V]) -> Res<V>;

fn arg(a: &[V], i: usize) -> V {
    a.get(i).copied().unwrap_or_default()
}

/// A string argument: a string as it is, anything else as `R.str` writes it.
fn name(s: &mut Screens, lib: Lib, a: &[V], i: usize) -> Res<S> {
    match a.get(i) {
        Some(v) => Ok(as_name(s, *v)),
        None => fail(&[lib.name(), " is short"]),
    }
}

/// A value as `R.str` writes it, as a string.
fn as_name(s: &mut Screens, v: V) -> S {
    match v {
        V::Str(x) => x,
        other => {
            let mut text = std::mem::take(&mut s.heap.scratch);
            shown_into(&s.heap, other, &mut text);
            s.heap.scratch = text;
            s.heap.intern_scratch()
        }
    }
}

/// `R.str`'s text of a value, written at the end of `out`.
fn shown_into(h: &super::value::Heap, v: V, out: &mut String) {
    match v {
        V::Str(x) => out.push_str(h.str(x)),
        V::Num(n) if n.fract() == 0.0 && n.abs() < 1e15 => {
            use std::fmt::Write as _;
            let _ = write!(out, "{}", n as i64);
        }
        other => out.push_str(&shown(h, other)),
    }
}

fn slot(lib: Lib, a: &[V], i: usize) -> Res<T> {
    match a.get(i) {
        Some(V::Tab(t)) => Ok(*t),
        _ => fail(&[lib.name(), ": a component's slot was wanted"]),
    }
}

fn n(lib: Lib, a: &[V], i: usize) -> Res<f64> {
    match a.get(i) {
        Some(V::Num(n)) => Ok(*n),
        _ => fail(&[lib.name(), ": a number was wanted"]),
    }
}

fn string(s: &mut Screens, text: &str) -> V {
    V::Str(s.heap.intern(text))
}

fn list(s: &mut Screens, items: Vec<V>) -> V {
    s.heap.table(Tab::listing(items))
}

/// Calls `f` for each item of the list `a[0]` with its place from 0 (and `sum` before
/// them, for `reduce`), as the array methods do, the items on the stack meanwhile:
/// `then` says what each answer does and whether to go on.
fn each(
    s: &mut Screens,
    cx: &mut Cx,
    a: &[V],
    mut sum: Option<V>,
    mut then: impl FnMut(&mut Screens, usize, V, V) -> bool,
) -> Res<Option<V>> {
    let (from, n) = s.spread(arg(a, 0))?;
    let mut done = Ok(());
    for i in 0..n {
        let item = s.stack[from + i];
        let called = match sum {
            Some(before) => s.call(cx, arg(a, 1), &[before, item, V::Num(i as f64)]),
            None => s.call(cx, arg(a, 1), &[item, V::Num(i as f64)]),
        };
        match called {
            Ok(r) if sum.is_some() => sum = Some(r),
            Ok(r) => {
                if !then(s, i, item, r) {
                    break;
                }
            }
            Err(e) => {
                done = Err(e);
                break;
            }
        }
    }
    s.stack.truncate(from);
    done.map(|()| sum)
}

pub fn floor(_: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    Ok(V::Num(num(arg(a, 0), "math.floor")?.floor()))
}

pub fn ceil(_: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    Ok(V::Num(num(arg(a, 0), "math.ceil")?.ceil()))
}

pub fn abs(_: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    Ok(V::Num(num(arg(a, 0), "math.abs")?.abs()))
}

pub fn sqrt(_: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    Ok(V::Num(num(arg(a, 0), "math.sqrt")?.sqrt()))
}

pub fn most(_: &mut Screens, _: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let mut best = num(arg(a, 0), "math.max")?;
    for v in a.iter().skip(1) {
        let n = num(*v, "math.max")?;
        if (lib == Lib::Max && n > best) || (lib == Lib::Min && n < best) {
            best = n;
        }
    }
    Ok(V::Num(best))
}

pub fn fmod(_: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    Ok(V::Num(num(arg(a, 0), "math.fmod")? % num(arg(a, 1), "math.fmod")?))
}

pub fn case(s: &mut Screens, _: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let t = text(&s.heap, arg(a, 0))?;
    let changed = if lib == Lib::Upper { t.to_uppercase() } else { t.to_lowercase() };
    Ok(string(s, &changed))
}

pub fn format(s: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    // Only `%.Nf`, which `toFixed` lowers to.
    let pattern = text(&s.heap, arg(a, 0))?;
    let Some(digits) =
        pattern.strip_prefix("%.").and_then(|p| p.strip_suffix('f')).and_then(|d| d.parse::<usize>().ok())
    else {
        return fail(&["string.format(\"", &pattern, "\") is not taken"]);
    };
    let out = format!("{:.*}", digits, num(arg(a, 1), "toFixed")?);
    Ok(string(s, &out))
}

pub fn to_number(s: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    Ok(match arg(a, 0) {
        V::Num(n) => V::Num(n),
        V::Str(t) => s.heap.str(t).trim().parse().map_or(V::Nil, V::Num),
        _ => V::Nil,
    })
}

pub fn str(s: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    match arg(a, 0) {
        V::Str(t) => Ok(V::Str(t)),
        V::Num(n) => {
            super::numbers::text_into(&mut s.heap.scratch, n);
            Ok(V::Str(s.heap.intern_scratch()))
        }
        v => {
            let shown = shown(&s.heap, v).into_owned();
            Ok(string(s, &shown))
        }
    }
}

pub fn index_in(s: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    let value = arg(a, 1);
    let at = listed(&s.heap, arg(a, 0))?.list.iter().position(|v| v.same(value));
    Ok(V::Num(at.map_or(0.0, |at| at as f64)))
}

pub fn cat(s: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    let mut out = s.heap.fresh();
    for v in a {
        out.list.extend_from_slice(&listed(&s.heap, *v)?.list);
    }
    Ok(s.heap.table(out))
}

pub fn merge(s: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    let mut tab = s.heap.fresh();
    if let V::Tab(t) = arg(a, 0) {
        let from = s.heap.tab(t);
        tab.list.extend_from_slice(&from.list);
        tab.map.extend_from_slice(&from.map);
    }
    if let V::Tab(over) = arg(a, 1) {
        let over = s.heap.tab(over);
        for (k, v) in over.pairs() {
            tab.set(k, v);
        }
    }
    Ok(s.heap.table(tab))
}

pub fn map(s: &mut Screens, cx: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    let mut out = s.heap.fresh();
    each(s, cx, a, None, |_, _, _, r| {
        out.list.push(r);
        true
    })?;
    Ok(s.heap.table(out))
}

pub fn filter(s: &mut Screens, cx: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    let mut out = s.heap.fresh();
    each(s, cx, a, None, |_, _, item, r| {
        if r.truthy() {
            out.list.push(item);
        }
        true
    })?;
    Ok(s.heap.table(out))
}

pub fn find(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let mut found = -1.0;
    let mut every = true;
    each(s, cx, a, None, |_, i, _, r| {
        let r = r.truthy();
        if lib == Lib::Every && !r {
            every = false;
            return false;
        }
        if lib != Lib::Every && r {
            found = i as f64;
            return false;
        }
        true
    })?;
    Ok(match lib {
        Lib::FindIndex => V::Num(found),
        Lib::Some => V::Bool(found >= 0.0),
        _ => V::Bool(every),
    })
}

pub fn index_of(s: &mut Screens, _: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let h = &s.heap;
    let at = match (arg(a, 0), arg(a, 1)) {
        (V::Str(t), v) => h.str(t).find(&*text(h, v)?).map_or(-1.0, |at| at as f64),
        (items, v) => listed(h, items)?.list.iter().position(|x| x.same(v)).map_or(-1.0, |at| at as f64),
    };
    Ok(if lib == Lib::IndexOf { V::Num(at) } else { V::Bool(at >= 0.0) })
}

pub fn slice(s: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    let whole = arg(a, 0);
    let n = match whole {
        V::Str(t) => s.heap.str(t).len() as f64,
        other => listed(&s.heap, other)?.list.len() as f64,
    };
    let from = match arg(a, 1) {
        V::Nil => 0.0,
        v => num(v, "slice")?,
    };
    let to = match arg(a, 2) {
        V::Nil => n,
        v => num(v, "slice")?,
    };
    let from = if from < 0.0 { (n + from).max(0.0) } else { from };
    let to = if to < 0.0 { (n + to).max(0.0) } else { to };
    let (i, j) = (from as usize, to.min(n) as usize);
    match whole {
        V::Str(t) => {
            // string.sub(s, from + 1, to), by bytes as Luau's.
            let part = if i < j { s.heap.str(t).get(i..j).unwrap_or("").to_owned() } else { String::new() };
            Ok(string(s, &part))
        }
        other => {
            let mut part = s.heap.fresh();
            if i < j {
                part.list.extend_from_slice(&listed(&s.heap, other)?.list[i..j]);
            }
            Ok(s.heap.table(part))
        }
    }
}

pub fn join(s: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    let h = &s.heap;
    let sep = match arg(a, 1) {
        V::Nil => ",".into(),
        v => text(h, v)?,
    };
    let mut out = String::new();
    for (at, v) in listed(h, arg(a, 0))?.list.iter().enumerate() {
        if at > 0 {
            out.push_str(&sep);
        }
        out.push_str(&shown(h, *v));
    }
    Ok(string(s, &out))
}

pub fn reduce(s: &mut Screens, cx: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    Ok(each(s, cx, a, Some(arg(a, 2)), |_, _, _, _| true)?.unwrap_or_default())
}

pub fn number(s: &mut Screens, _: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let h = &s.heap;
    Ok(V::Num(match (lib, arg(a, 0)) {
        (Lib::Num, V::Num(n)) => n,
        (Lib::Num, V::Bool(b)) => f64::from(u8::from(b)),
        (Lib::Num, v) => super::numbers::num(&shown(h, v)),
        (Lib::Float, v) => super::numbers::float(&shown(h, v)),
        (_, v) => {
            let radix = match arg(a, 1) {
                V::Num(r) => Some(r as u32),
                _ => None,
            };
            super::numbers::int(&shown(h, v), radix)
        }
    }))
}

pub fn round(_: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    Ok(V::Num(super::numbers::round(num(arg(a, 0), "Math.round")?)))
}

pub fn fixed(s: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    let out = super::numbers::fixed(num(arg(a, 0), "toFixed")?, num(arg(a, 1), "toFixed")? as usize);
    Ok(string(s, &out))
}

pub fn ends(s: &mut Screens, _: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let (whole, part) = (text(&s.heap, arg(a, 0))?, text(&s.heap, arg(a, 1))?);
    Ok(V::Bool(if lib == Lib::Starts { whole.starts_with(&*part) } else { whole.ends_with(&*part) }))
}

pub fn pad(s: &mut Screens, _: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let mut out = std::mem::take(&mut s.heap.scratch);
    let h = &s.heap;
    let whole = text(h, arg(a, 0))?;
    let size = num(arg(a, 1), "pad")? as usize;
    let with = match arg(a, 2) {
        V::Nil => " ".into(),
        v => text(h, v)?,
    };
    // `with` whole, as often as it takes to reach `size` (an empty one pads nothing).
    let mut len = whole.len();
    if lib == Lib::PadEnd {
        out.push_str(&whole);
    }
    while len < size && !with.is_empty() {
        out.push_str(&with);
        len += with.len();
    }
    if lib == Lib::PadStart {
        out.push_str(&whole);
    }
    s.heap.scratch = out;
    Ok(V::Str(s.heap.intern_scratch()))
}

pub fn trim(s: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    let out = text(&s.heap, arg(a, 0))?.trim().to_owned();
    Ok(string(s, &out))
}

// The runtime's own: those that keep state or touch the world.

pub fn slot_of(s: &mut Screens, _: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let path = name(s, lib, a, 0)?;
    let ui = s.table("ui");
    let slot = match s.heap.tab(ui).get(Key::Str(path)) {
        V::Tab(t) => t,
        _ => {
            let V::Tab(t) = s.heap.table(Tab::default()) else { unreachable!() };
            s.heap.tab_mut(ui).set(Key::Str(path), V::Tab(t));
            s.touched = true;
            t
        }
    };
    s.trace(Item::Seen(path));
    s.c.seen.insert(path, ());
    Ok(V::Tab(slot))
}

pub fn state(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let (t, i) = (slot(lib, a, 0)?, Key::Num(n(lib, a, 1)?));
    if matches!(s.heap.tab(t).get(i), V::Nil) {
        let mut init = arg(a, 2);
        if matches!(init, V::Fn(_)) {
            init = s.call(cx, init, &[])?;
        }
        s.heap.tab_mut(t).set(i, init);
        s.touched = true;
    }
    let (Key::Num(n), v) = (i, s.heap.tab(t).get(i)) else { unreachable!() };
    s.record(Read::Cell(t, n, v));
    Ok(v)
}

/// A value the runtime makes once and gives again while what it is made of is the same: a
/// setter is the same function at every render, as React's is, and so is a frame of one size
/// (no screen's code can change a table it was given).
fn kept(s: &mut Screens, what: Made, make: impl FnOnce(&mut Screens) -> V) -> V {
    if let Some((_, v)) = s.c.made.iter().find(|(m, _)| *m == what) {
        return *v;
    }
    let v = make(s);
    s.c.made.push((what, v));
    v
}

pub fn setter(s: &mut Screens, _: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let (t, i) = (slot(lib, a, 0)?, n(lib, a, 1)?);
    Ok(kept(s, Made::Setter(t, i), |s| s.heap.func(Callable::Setter(t, Key::Num(i)))))
}

pub fn get(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let thing = name(s, lib, a, 0)?;
    let Some(e) = s.node(cx.world, thing) else {
        return fail(&[
            "useField: the scene has no thing named `",
            s.heap.str(thing),
            "`; name one in a scene the screen is in",
        ]);
    };
    let (component, field) = (name(s, lib, a, 1)?, name(s, lib, a, 2)?);
    let v = s.read(cx.world, e, component, field)?;
    s.record(Read::Field(thing, component, field, v));
    Ok(v)
}

pub fn writer(s: &mut Screens, _: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let (e, c, f) = (name(s, lib, a, 0)?, name(s, lib, a, 1)?, name(s, lib, a, 2)?);
    Ok(kept(s, Made::Writer(e, c, f), |s| s.heap.func(Callable::Writer(e, c, f))))
}

pub fn on(s: &mut Screens, _: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let (event, f, press) = (name(s, lib, a, 0)?, arg(a, 1), lib == Lib::Press);
    s.trace(Item::Listener(event, f, press));
    s.c.listeners.push((event, f, press));
    Ok(V::Nil)
}

pub fn effect(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let (t, i, deps, f) = (slot(lib, a, 0)?, n(lib, a, 1)?, arg(a, 2), arg(a, 3));
    let prefix = if lib == Lib::Effect { "d" } else { "m" };
    s.heap.scratch.push_str(prefix);
    super::value::write_number(&mut s.heap.scratch, i);
    let key = Key::Str(s.heap.intern_scratch());
    let kept = s.heap.tab(t).get(key);
    let same = match (kept, deps) {
        (V::Tab(x), V::Tab(y)) => {
            let (x, y) = (s.heap.tab(x), s.heap.tab(y));
            x.len() == y.len() && x.list.iter().zip(&y.list).all(|(p, q)| s.alike(*p, *q))
        }
        _ => false,
    };
    if lib == Lib::Effect && matches!(deps, V::Nil) {
        s.record(Read::Always);
    }
    if !same {
        s.touched = true;
    }
    if lib == Lib::Effect {
        if matches!(deps, V::Nil) || !same {
            let deps = if matches!(deps, V::Nil) { s.heap.table(Tab::default()) } else { deps };
            s.heap.tab_mut(t).set(key, deps);
            s.c.effects.push((t, i, f));
        }
        return Ok(V::Nil);
    }
    if !same {
        s.heap.tab_mut(t).set(key, deps);
        let v = s.call(cx, f, &[])?;
        s.heap.tab_mut(t).set(Key::Num(i), v);
    }
    Ok(s.heap.tab(t).get(Key::Num(i)))
}

pub fn timer(s: &mut Screens, _: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let key = name(s, lib, a, 0)?;
    s.c.fns.insert(key, arg(a, 1));
    Ok(V::Nil)
}

pub fn start(s: &mut Screens, _: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let (key, ms) = (name(s, lib, a, 0)?, n(lib, a, 1)?);
    let at = s.clock() + (ms * 60.0 / 1000.0).ceil().max(1.0);
    let timers = s.table("timers");
    s.heap.tab_mut(timers).set(Key::Str(key), V::Num(at));
    s.touched = true;
    Ok(V::Str(key))
}

pub fn stop(s: &mut Screens, _: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    s.touched = true;
    s.stop(arg(a, 0));
    Ok(V::Nil)
}

pub fn send(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let value = match arg(a, 1) {
        V::Nil => None,
        V::Bool(b) => Some(Value::Bool(b)),
        V::Str(t) => Some(Value::Str(s.heap.str(t).to_owned())),
        V::Num(x) => Some(Value::F32(x as f32)),
        other => {
            return fail(&[
                "an event carries a number, true or false, a string or nothing, but was given a ",
                other.type_name(),
                ".",
            ])
        }
    };
    let event = name(s, lib, a, 0)?;
    s.mark(|s| format!("send {} {}", s.heap.str(event), shown(&s.heap, arg(a, 1))));
    let id = cx.world.declare_event(s.heap.str(event));
    cx.world.send(id, None, value);
    Ok(V::Nil)
}

pub fn rows(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let (most, prefix) = (n(lib, a, 1)?, name(s, lib, a, 2)?);
    let count = match arg(a, 0) {
        V::Tab(t) => s.heap.tab(t).len(),
        _ => 0,
    };
    if count as f64 > most {
        let (count, most) = (count.to_string(), number_text(most));
        return fail(&["a list rendered ", &count, " rows, and a list here renders at most ", &most]);
    }
    let V::Tab(roots) = arg(a, 3) else { return Ok(V::Nil) };
    let (node, shown_) = (s.heap.intern("Node"), s.heap.intern("shown"));
    for at in count + 1..=most as usize {
        for i in 0..s.heap.tab(roots).list.len() {
            // `PREFIX` `AT` `-` `ROOT`, made in place.
            let mut thing = std::mem::take(&mut s.heap.scratch);
            thing.push_str(s.heap.str(prefix));
            super::value::write_number(&mut thing, at as f64);
            thing.push('-');
            shown_into(&s.heap, s.heap.tab(roots).list[i], &mut thing);
            s.heap.scratch = thing;
            let thing = s.heap.intern_scratch();
            s.put(cx.world, (thing, node, shown_), V::Bool(false))?;
        }
    }
    Ok(V::Nil)
}

pub fn put(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let place = (name(s, lib, a, 0)?, name(s, lib, a, 1)?, name(s, lib, a, 2)?);
    s.put(cx.world, place, arg(a, 3))?;
    Ok(V::Nil)
}

pub fn control(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let (thing, component, field, value) =
        (name(s, lib, a, 0)?, name(s, lib, a, 1)?, name(s, lib, a, 2)?, arg(a, 3));
    if let Some(e) = s.node(cx.world, thing) {
        // Compared as the field keeps it: a slider's 0.8 is 0.800000011920929 in its 32
        // bits, and writing it again would change nothing but make the interface lay
        // itself out again.
        let Some(id) = cx.world.component(s.heap.str(component)) else {
            return fail(&["no component `", s.heap.str(component), "`"]);
        };
        let now = cx.world.get(e, id, s.heap.str(field)).map_err(run_said)?;
        if s.heap.to_field(value, &now).is_none_or(|kept| kept != now) {
            s.write(cx.world, e, component, field, value)?;
        }
        let now = s.read(cx.world, e, component, field)?;
        s.record(Read::Field(thing, component, field, now));
    }
    Ok(V::Nil)
}

pub fn tween(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let place = (name(s, lib, a, 0)?, name(s, lib, a, 1)?, name(s, lib, a, 2)?);
    let (ms, ease) = (n(lib, a, 4)?, name(s, lib, a, 5)?);
    s.tween(cx, place, arg(a, 3), ms, ease)?;
    Ok(V::Nil)
}

pub fn look(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let (thing, key) = (name(s, lib, a, 0)?, arg(a, 1));
    let V::Tab(looks) = arg(a, 2) else { return fail(&["R.look takes its looks"]) };
    let look = Key::of(key).map_or(V::Nil, |k| s.heap.tab(looks).get(k));
    let V::Tab(look) = look else { return fail(&["no look for `", &shown(&s.heap, key), "`"]) };
    // Each write read in place, by its place in the look: nothing of them is copied.
    for at in 0..s.heap.tab(look).len() {
        let V::Tab(w) = s.heap.tab(look).list[at] else { continue };
        let get = |s: &Screens, i: usize| s.heap.tab(w).list.get(i).copied().unwrap_or_default();
        let mut target = std::mem::take(&mut s.heap.scratch);
        target.push_str(s.heap.str(thing));
        shown_into(&s.heap, get(s, 0), &mut target);
        s.heap.scratch = target;
        let target = s.heap.intern_scratch();
        let place = (target, as_name(s, get(s, 1)), as_name(s, get(s, 2)));
        if let V::Num(ms) = get(s, 4) {
            let ease = as_name(s, get(s, 5));
            s.tween(cx, place, get(s, 3), ms, ease)?;
        } else {
            s.put(cx.world, place, get(s, 3))?;
        }
    }
    Ok(V::Nil)
}

pub fn hide(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let (prefix, component) = (name(s, lib, a, 0)?, name(s, lib, a, 1)?);
    let (node, shown_) = (s.heap.intern("Node"), s.heap.intern("shown"));
    for root in s.roots.get(&component).cloned().unwrap_or_default() {
        let thing = [s.heap.str(prefix), "-", s.heap.str(root)].concat();
        let thing = s.heap.intern(&thing);
        s.put(cx.world, (thing, node, shown_), V::Bool(false))?;
    }
    Ok(V::Nil)
}

pub fn focused(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    // The interface's own focus, found among the screens' controls by name.
    let node = frost_core::Focused::focused(&crate::FocusRead, cx.world);
    s.record(Read::Focus(node));
    let prefix = name(s, lib, a, 0)?;
    let mut found = String::new();
    if let Some(node) = node {
        'look: for at in 0..s.screens.len() {
            for i in 0..s.screens[at].controls.len() {
                let control = s.screens[at].controls[i];
                if s.node(cx.world, control) == Some(node) {
                    let id = s.heap.str(control).strip_prefix(s.heap.str(prefix));
                    if let Some(id) = id.and_then(|rest| rest.strip_prefix('-')) {
                        found = id.to_owned();
                        break 'look;
                    }
                }
            }
        }
    }
    Ok(string(s, &found))
}

fn keys_of(s: &mut Screens, cx: &mut Cx, action: S) -> V {
    let found = cx.host.keys(s.heap.str(action));
    let list = found.iter().map(|k| V::Str(s.heap.intern(k))).collect();
    // Kept as one text, a key a line, for the replay to compare (`Host::keys_are`).
    let mut lines = std::mem::take(&mut s.heap.scratch);
    for (at, key) in found.iter().enumerate() {
        if at > 0 {
            lines.push('\n');
        }
        lines.push_str(key);
    }
    s.heap.scratch = lines;
    let lines = s.heap.intern_scratch();
    s.record(Read::Keys(action, lines));
    s.heap.table(Tab::listing(list))
}

pub fn keys(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let action = name(s, lib, a, 0)?;
    Ok(keys_of(s, cx, action))
}

pub fn bindings(s: &mut Screens, cx: &mut Cx, _: Lib, a: &[V]) -> Res<V> {
    let actions: Vec<V> = match arg(a, 0) {
        V::Tab(t) => s.heap.tab(t).list.clone(),
        _ => Vec::new(),
    };
    let (action_key, keys_key) = (s.heap.intern("action"), s.heap.intern("keys"));
    let mut rows = Vec::new();
    for action in actions {
        let label = shown(&s.heap, action).into_owned();
        let label = s.heap.intern(&label);
        let keys = keys_of(s, cx, label);
        let mut row = Tab::default();
        row.set(Key::Str(action_key), action);
        row.set(Key::Str(keys_key), keys);
        rows.push(s.heap.table(row));
    }
    Ok(list(s, rows))
}

pub fn frame(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let (w, h) = cx.host.frame();
    s.record(Read::Frame(w, h));
    let fit = n(lib, a, 0)?;
    let (w, h) = if fit > 0.0 && h > 0.0 { (fit * w / h, fit) } else { (w, h) };
    // One frame a fit is kept: the one of the size now.
    s.c.made.retain(|(m, _)| !matches!(*m, Made::Frame(f, x, y) if f == fit && (x, y) != (w, h)));
    Ok(kept(s, Made::Frame(fit, w, h), |s| {
        let mut row = Tab::default();
        row.set(Key::Str(s.heap.intern("width")), V::Num(w));
        row.set(Key::Str(s.heap.intern("height")), V::Num(h));
        s.heap.table(row)
    }))
}

pub fn action(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let action = name(s, lib, a, 0)?;
    let v = cx.host.action(s.heap.str(action));
    s.record(Read::Action(action, v));
    Ok(V::Num(v))
}

pub fn tuning(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let tuning = name(s, lib, a, 0)?;
    let Some(v) = cx.host.tuning(s.heap.str(tuning)) else {
        return fail(&["the game has no tuning value `", s.heap.str(tuning), "`"]);
    };
    s.record(Read::Tuning(tuning, v));
    Ok(V::Num(v))
}

pub fn load(s: &mut Screens, cx: &mut Cx, lib: Lib, a: &[V]) -> Res<V> {
    let scene = name(s, lib, a, 0)?;
    cx.host.load(s.heap.str(scene));
    Ok(V::Nil)
}
