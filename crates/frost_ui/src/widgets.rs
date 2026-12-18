//! The nodes a person uses: what input does to them, and what they show of themselves.

use frost_core::{ComponentId, Entity, Value, World};

use crate::error::UiError;
use crate::focus::{self, id, Id, Kept};
use crate::layout::Placed;
use crate::{called, number, text, whole, write, Ids, Theme, BACK, LOCKED, MOVED};

/// Whether `point` is inside every `Mask` the thing `entity` is under (by `Parent`): the
/// renderer draws it nowhere else (`frost_render`'s `masked.rs`), so the pointer does not
/// find it there. A mask that is a node is its box as laid out; another on the screen is
/// its `Rect`'s or `Sprite`'s box about where it is placed; one in the world, which the
/// camera moves, is not looked at. Its picture's alpha, which the renderer cuts at half,
/// is not read: the interface knows no pictures.
fn unmasked(
    world: &World,
    placed: &[Placed],
    (mask, screen): (ComponentId, Option<ComponentId>),
    entity: Entity,
    point: (f32, f32),
) -> bool {
    let on_screen = |of: Entity| screen.is_some_and(|screen| world.has(of, screen));
    let size = |of: Entity| {
        ["Rect", "Sprite"].into_iter().find_map(|name| {
            let part = world.component(name).filter(|part| world.has(of, *part))?;
            let side = |field| match world.get(of, part, field) {
                Ok(Value::F32(side)) => side.abs(),
                _ => 0.0,
            };
            Some((side("w"), side("h")))
        })
    };
    let mut up = world.parent(entity);
    for _ in 0..frost_core::DEEPEST {
        let Some(above) = up else { return true };
        if world.has(above, mask) {
            let inside = match placed.iter().find(|node| node.entity == above) {
                Some(node) => node.holds(point),
                None if !on_screen(above) => true,
                None => world.place(above).zip(size(above)).is_some_and(|(place, (w, h))| {
                    let (x, y) = (place.at[0] as f32, place.at[1] as f32);
                    (point.0 - x).abs() <= w / 2.0 && (point.1 - y).abs() <= h / 2.0
                }),
            };
            if !inside {
                return false;
            }
        }
        up = world.parent(above);
    }
    true
}

/// Whether the pointer at `point` is on the node `entity`, as `drive`'s own `pointed`
/// says it: only nodes drawn on the screen are, not one that says the pointer goes
/// through it, and not where a mask it is under hides it. `parts` are the world's
/// `Screen` and `Mask`, when it has them. For `Ui::under`, which a player never has:
/// `drive` keeps its closure, so a player's code is the same bytes it was.
#[cfg(feature = "asks")]
#[inline]
pub(crate) fn pointed(
    ids: &Ids,
    world: &World,
    placed: &[Placed],
    (screen, mask): (Option<ComponentId>, Option<ComponentId>),
    entity: Entity,
    point: (f32, f32),
) -> bool {
    screen.is_none_or(|screen| world.has(entity, screen))
        && flag(world, entity, ids.node, "pointer")
        && mask.is_none_or(|mask| unmasked(world, placed, (mask, screen), entity, point))
}

/// Steps a direction is held before it counts again, and then between each time after.
const FIRST: i32 = 24;
const AGAIN: i32 = 7;

/// What player 0 holds this step.
#[derive(Clone, Copy)]
pub(crate) struct Held {
    /// Left or right, down or up: each -1, 0 or 1.
    pub(crate) dir: (i32, i32),
    pub(crate) accept: bool,
    pub(crate) back: bool,
    pub(crate) press: bool,
    /// Where the pointer is, in frame units, when the game has one.
    pub(crate) pointer: Option<(f32, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Button,
    Slider,
    Choice,
    Toggle,
}

/// A node that can be used now: it is shown, and not a button that is off.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Widget {
    /// Its place among the placed nodes.
    pub(crate) at: usize,
    pub(crate) entity: Entity,
    kind: Kind,
    /// Keys and a gamepad can reach it.
    pub(crate) focus: bool,
    /// It takes the focus and refuses to be used.
    locked: bool,
}

/// An event to send: its name, the node it is about, a value.
type Fired = Vec<(String, Entity, Option<Value>)>;

/// What a step works in, kept between steps so that none asks for memory once these
/// have grown: the nodes that can be used, what was remembered of the focus, and the
/// events to send.
#[derive(Default)]
pub(crate) struct Work {
    used: Vec<Widget>,
    seen: Vec<(Id, Id)>,
    pub(crate) fired: Fired,
}

/// What a node is to a person, and the value it stands at.
pub(crate) fn kind(ids: &Ids, world: &World, entity: Entity) -> (&'static str, Option<Value>) {
    let value = |component, field| world.get(entity, component, field).ok();
    match () {
        () if world.has(entity, ids.button) => ("button", None),
        () if world.has(entity, ids.slider) => ("slider", value(ids.slider, "value")),
        () if world.has(entity, ids.choice) => ("choice", value(ids.choice, "index")),
        () if world.has(entity, ids.toggle) => ("toggle", value(ids.toggle, "on")),
        () if world.has(entity, ids.bar) => ("bar", value(ids.bar, "value")),
        () => ("box", None),
    }
}

/// The words a node reads: its own `Text`, or that of the entity its `label` names.
pub(crate) fn reads(ids: &Ids, world: &World, entity: Entity) -> Option<String> {
    let words = world.component("Text")?;
    let own = |entity| world.has(entity, words).then(|| text(world, entity, words, "text"));
    let label = world.has(entity, ids.choice).then(|| text(world, entity, ids.choice, "label"));
    own(entity).or_else(|| own(world.named(label?)?)).map(str::to_owned)
}

/// Whether a field of a node that is true or false is true.
pub(crate) fn flag(world: &World, entity: Entity, component: ComponentId, field: &str) -> bool {
    world.get(entity, component, field) == Ok(Value::Bool(true))
}

/// Gives the focus to the node that should have it, uses nodes as `held` says, and
/// colours them. With no `held` nothing is used: the pass at the end of a step, which
/// gives a menu a script has just shown its focus in that step. Events to send are
/// pushed on `work.fired`. The answer is whether the pointer's press is the interface's
/// this step: it began on a node, or under a modal one.
pub(crate) fn drive(
    ids: &Ids,
    world: &mut World,
    placed: &[Placed],
    held: Option<&Held>,
    theme: &Theme,
    start: &str,
    work: &mut Work,
) -> bool {
    let Work { used, seen, fired } = work;
    let modal = focus::modal(ids, world, placed);
    used.clear();
    for (at, node) in placed.iter().enumerate().filter(|(_, node)| node.shown) {
        let has = |component| world.has(node.entity, component);
        let kind = match (has(ids.button), has(ids.slider), has(ids.choice), has(ids.toggle)) {
            (true, ..) if flag(world, node.entity, ids.button, "off") => continue,
            (true, ..) => Kind::Button,
            (_, true, ..) => Kind::Slider,
            (_, _, true, _) => Kind::Choice,
            (_, _, _, true) => Kind::Toggle,
            _ => continue,
        };
        // One a modal node shuts out is at rest, whatever it was doing when that opened.
        if modal.is_some_and(|modal| !focus::within(placed, at, modal)) {
            if !looked(ids, world, node.entity, State::Normal) {
                paint(world, node.entity, theme.normal);
            }
            continue;
        }
        let of = |field| flag(world, node.entity, ids.node, field);
        used.push(Widget { at, entity: node.entity, kind, focus: of("focus"), locked: of("locked") });
    }
    let kept = Kept::read(world, seen);
    let asked = focus::asked(world);
    // With nothing to use and no press to follow there is nothing to keep.
    if used.is_empty() && kept.is_none() && !held.is_some_and(|held| held.press) {
        return false;
    }
    let before = kept.unwrap_or_default();
    let mut now = before;
    let mut changed = focus::forget(ids, world, placed, seen);
    let find = |entity: Option<Id>| used.iter().position(|widget| Some(id(widget.entity)) == entity);
    let had = find(before.focus).filter(|at| used[*at].focus);
    // A script or a client names the node; one that cannot be used now is not given it.
    let mut focus = find(asked).or(had).or_else(|| focus::begin(world, placed, used, seen, start));
    if had.is_none() {
        now.unread = focus.is_some();
    }
    // The pointer is on the nodes it was on; what was pressed stays pressed.
    let quiet = Held {
        dir: before.dir,
        accept: before.accept,
        back: before.back,
        press: before.press,
        pointer: Some(before.pointer),
    };
    let (live, held) = (held.is_some(), held.copied().unwrap_or(quiet));
    // Only nodes drawn on the screen are under the pointer, not one that says the pointer
    // goes through it, and not where a mask it is under hides it.
    let (screen, mask) = (world.component("Screen"), world.component("Mask"));
    let pointed = |world: &World, entity, pointer| {
        screen.is_none_or(|screen| world.has(entity, screen))
            && flag(world, entity, ids.node, "pointer")
            && mask.is_none_or(|mask| unmasked(world, placed, (mask, screen), entity, pointer))
    };
    let under = held.pointer.and_then(|pointer| {
        used.iter()
            .rposition(|widget| placed[widget.at].holds(pointer) && pointed(world, widget.entity, pointer))
    });
    if live {
        // The focus was given since input was read: what is held now counts as held
        // before, so a button held as a menu opens does not use it and a pointer
        // resting where the menu opens does not take the focus.
        let mut last = before;
        if now.unread {
            let pointer = held.pointer.unwrap_or(before.pointer);
            last = Kept {
                dir: held.dir,
                accept: held.accept,
                back: held.back,
                press: held.press,
                pointer,
                ..before
            };
        }
        now.unread = false;
        let input = Input { held, last, under, modal };
        let over = held.pointer.is_some_and(|pointer| {
            let boxed = |node: &Placed| node.shown && node.w > 0.0 && node.h > 0.0;
            let on =
                |node: &Placed| boxed(node) && node.holds(pointer) && pointed(world, node.entity, pointer);
            modal.is_some() || placed.iter().any(on)
        });
        let pressed = held.press && !last.press;
        now.taken = held.press && (before.taken || (pressed && over));
        focus = read(ids, world, placed, used, seen, &input, focus, &mut now, fired);
        (now.dir, now.accept, now.back, now.press) = (held.dir, held.accept, held.back, held.press);
    }

    for (at, widget) in used.iter().enumerate() {
        let grabbed = now.grab == Some(id(widget.entity)) && under == Some(at);
        let pressed = (held.accept && focus == Some(at)) || (held.press && grabbed);
        let state = match (focus == Some(at), pressed) {
            (_, true) => State::Pressed,
            (true, false) => State::Focus,
            (false, false) if widget.locked => State::Off,
            (false, false) => State::Normal,
        };
        if looked(ids, world, widget.entity, state) || theme == &Theme::default() {
            continue;
        }
        let colour = match state {
            State::Pressed => theme.pressed.or(theme.focus),
            State::Focus => theme.focus,
            State::Off => theme.locked.or(theme.normal),
            State::Normal => theme.normal,
        };
        paint(world, widget.entity, colour);
    }
    if theme != &Theme::default() {
        // A button that is off is not among the nodes in use.
        for node in placed.iter().filter(|node| node.shown) {
            if world.has(node.entity, ids.button) && flag(world, node.entity, ids.button, "off") {
                paint(world, node.entity, theme.off);
            }
        }
    }

    if let Some(at) = focus {
        changed |= focus::remember(ids, world, placed, seen, used[at].at);
    }
    now.focus = focus.map(|at| id(used[at].entity));
    if kept != Some(now) || changed {
        now.keep(world, seen);
    }
    now.taken
}

/// What a pass that reads input knows of it.
struct Input {
    held: Held,
    /// What was held the step before.
    last: Kept,
    /// The node the pointer is on.
    under: Option<usize>,
    modal: Option<usize>,
}

/// What input does this step: directions move the focus or the node that has it, accept
/// uses it, back goes back, and the pointer takes the focus, presses and lets go. The
/// answer is the node that has the focus after it.
#[allow(clippy::too_many_arguments)]
fn read(
    ids: &Ids,
    world: &mut World,
    placed: &[Placed],
    used: &[Widget],
    seen: &[(Id, Id)],
    input: &Input,
    mut focus: Option<usize>,
    now: &mut Kept,
    fired: &mut Fired,
) -> Option<usize> {
    let Input { held, last, under, modal } = input;
    let find = |entity: Option<Id>| used.iter().position(|widget| Some(id(widget.entity)) == entity);
    // A direction counts when it is new, and again and again while it is held.
    let fresh = held.dir != last.dir;
    now.wait = match (held.dir == (0, 0), fresh) {
        (true, _) => 0,
        (false, true) => FIRST,
        (false, false) if last.wait <= 1 => AGAIN,
        (false, false) => last.wait - 1,
    };
    let counts = held.dir != (0, 0) && (fresh || last.wait <= 1);
    if let Some(at) = focus.filter(|_| counts) {
        // The side that was just pressed, when one was; else left and right first.
        let x = held.dir.0 != 0 && (held.dir.0 != last.dir.0 || held.dir.1 == last.dir.1);
        let dir = if x { (held.dir.0, 0) } else { (0, held.dir.1) };
        let widget = &used[at];
        match widget.kind {
            Kind::Slider | Kind::Choice if dir.0 != 0 && widget.locked => refuse(widget, fired),
            Kind::Slider if dir.0 != 0 => nudge(ids, world, widget.entity, dir.0, fired),
            Kind::Choice if dir.0 != 0 => turn(ids, world, widget.entity, dir.0, fired),
            _ => {
                if let Some(next) = focus::toward(ids, world, placed, used, seen, at, dir) {
                    focus = Some(next);
                    fired.push((MOVED.to_owned(), used[next].entity, None));
                }
            }
        }
    }
    if let Some(at) = focus.filter(|_| held.accept && !last.accept) {
        activate(ids, world, &used[at], fired);
    }
    if held.back && !last.back {
        // The nearest node, from the one with the focus outwards, that names an event
        // for going back; with none, the engine's own event about the node with the focus.
        let mut up = focus.map(|at| used[at].at).or(*modal);
        let mut named = None;
        while let Some(at) = up.filter(|_| named.is_none()) {
            let event = text(world, placed[at].entity, ids.node, "back");
            named = (!event.is_empty()).then_some((event, placed[at].entity));
            up = placed[at].parent;
        }
        match (named, focus) {
            (Some((event, node)), _) => fired.push((event.to_owned(), node, None)),
            (None, Some(at)) => fired.push((BACK.to_owned(), used[at].entity, None)),
            (None, None) => {}
        }
    }

    // The pointer: the node it is on takes the focus when it moves or presses, a press
    // takes hold of that node and letting go on it uses it, and a slider follows the
    // pointer from the press until it is let go.
    let Some(pointer) = held.pointer else { return focus };
    let pressed = held.press && !last.press;
    now.grab = last.grab.filter(|_| held.press);
    if let Some(at) = under.filter(|_| pressed || pointer != last.pointer) {
        if used[at].focus && focus != Some(at) {
            focus = Some(at);
            fired.push((MOVED.to_owned(), used[at].entity, None));
        }
        if pressed {
            now.grab = Some(id(used[at].entity));
            if used[at].kind == Kind::Slider && used[at].locked {
                refuse(&used[at], fired);
            }
        }
    }
    if let Some(at) = find(now.grab).filter(|at| used[*at].kind == Kind::Slider && !used[*at].locked) {
        let (node, entity) = (&placed[used[at].at], used[at].entity);
        let along = if node.w > 0.0 { (node.along(pointer) / node.w).clamp(0.0, 1.0) } else { 0.0 };
        let (min, max) = (number(world, entity, ids.slider, "min"), number(world, entity, ids.slider, "max"));
        slide(ids, world, entity, min + (max - min) * along, fired);
    }
    // Let go where it was pressed: used. Slid off first: not.
    let let_go = last.press && !held.press;
    if let Some(at) = find(last.grab).filter(|at| let_go && *under == Some(*at)) {
        if used[at].kind != Kind::Slider {
            activate(ids, world, &used[at], fired);
        }
    }
    now.pointer = pointer;
    focus
}

/// Says that a node that is locked was asked to do what it does.
fn refuse(widget: &Widget, fired: &mut Fired) {
    fired.push((LOCKED.to_owned(), widget.entity, None));
}

/// Uses a node as the accept action and the pointer do.
fn activate(ids: &Ids, world: &mut World, widget: &Widget, fired: &mut Fired) {
    if widget.locked {
        return refuse(widget, fired);
    }
    match widget.kind {
        Kind::Button => {
            let event = text(world, widget.entity, ids.button, "event");
            if !event.is_empty() {
                fired.push((event.to_owned(), widget.entity, None));
            }
        }
        Kind::Choice => turn(ids, world, widget.entity, 1, fired),
        Kind::Toggle => {
            let on = !flag(world, widget.entity, ids.toggle, "on");
            write(world, widget.entity, ids.toggle, "on", Value::Bool(on));
            let event = text(world, widget.entity, ids.toggle, "event");
            if !event.is_empty() {
                fired.push((event.to_owned(), widget.entity, Some(Value::Bool(on))));
            }
        }
        Kind::Slider => {}
    }
}

/// Moves a slider one step along.
fn nudge(ids: &Ids, world: &mut World, slider: Entity, by: i32, fired: &mut Fired) {
    let of = |field| number(world, slider, ids.slider, field);
    // A slider with no step moves a tenth of its length at a time.
    let step = if of("step") > 0.0 { of("step") } else { (of("max") - of("min")) / 10.0 };
    slide(ids, world, slider, of("value") + step * by as f32, fired);
}

/// Sets a slider to the value nearest `to` that it can have, and says so when that is
/// another value.
fn slide(ids: &Ids, world: &mut World, slider: Entity, to: f32, fired: &mut Fired) {
    let of = |field| number(world, slider, ids.slider, field);
    let (min, max, step) = (of("min"), of("max"), of("step"));
    let to = if step > 0.0 { min + ((to - min) / step).round() * step } else { to };
    let to = to.clamp(min.min(max), max.max(min));
    if to != of("value") {
        write(world, slider, ids.slider, "value", Value::F32(to));
        let event = text(world, slider, ids.slider, "event");
        if !event.is_empty() {
            fired.push((event.to_owned(), slider, Some(Value::F32(to))));
        }
    }
}

/// How many options a choice has.
fn options(world: &World, choice: ComponentId, entity: Entity) -> i32 {
    let options = world.row(entity, choice).zip(world.column_str(choice, "options"));
    options.map_or(0, |(row, options)| options[row].split('|').count() as i32)
}

/// Moves a choice on to its next option, or back to the one before, round and round.
fn turn(ids: &Ids, world: &mut World, choice: Entity, by: i32, fired: &mut Fired) {
    let count = options(world, ids.choice, choice);
    let index = (whole(world, choice, ids.choice, "index") + by).rem_euclid(count.max(1));
    write(world, choice, ids.choice, "index", Value::I32(index));
    let event = text(world, choice, ids.choice, "event");
    if !event.is_empty() && count > 1 {
        fired.push((event.to_owned(), choice, Some(Value::I32(index))));
    }
}

/// Gives a node a colour: its rectangle's, else its sprite's tint, else its text's.
/// What a control is doing, for its colours.
#[derive(Clone, Copy)]
enum State {
    Normal,
    Focus,
    Pressed,
    Off,
}

/// Colours a control by its own `Look`, when it has one: its box's colour, then its
/// words' (its own `Text`, or its `label`'s). A colour of -1 is none: the state before it
/// says (pressed, then focus, then normal; off, then normal). Says whether it had one.
fn looked(ids: &Ids, world: &mut World, entity: Entity, state: State) -> bool {
    let Some(look) = ids.look.filter(|look| world.has(entity, *look)) else { return false };
    let colour = |field: &str| match world.get(entity, look, field) {
        Ok(Value::I32(c)) if c >= 0 => Some(c),
        _ => None,
    };
    let pick = |prefix: &str| {
        let named = |state: &str| colour(&format!("{prefix}{state}"));
        let normal = if prefix.is_empty() { colour("normal") } else { colour("text") };
        match state {
            State::Normal => normal,
            State::Focus => named("focus").or(normal),
            State::Pressed => named("pressed").or(named("focus")).or(normal),
            State::Off => named("off").or(normal),
        }
    };
    let (fill, words) = (pick(""), pick("text_"));
    let width = |field: &str| match world.get(entity, look, field) {
        Ok(Value::F32(w)) if w >= 0.0 => Some(w),
        _ => None,
    };
    // A ring a state gives is taken away again at rest.
    let rested = ["ring_focus", "ring_pressed", "ring_off"].iter().any(|field| width(field).is_some());
    let rest = width("ring").or(rested.then_some(0.0));
    let ring = match state {
        State::Normal => rest,
        State::Focus => width("ring_focus").or(rest),
        State::Pressed => width("ring_pressed").or(width("ring_focus")).or(rest),
        State::Off => width("ring_off").or(rest),
    };
    if let (Some(ring), Some(halo)) = (ring, world.component("Halo").filter(|halo| world.has(entity, *halo)))
    {
        write(world, entity, halo, "ring_width", Value::F32(ring));
    }
    if let Some(fill) = fill {
        for (component, field) in [("Rect", "color"), ("Sprite", "tint")] {
            if let Some(component) = world.component(component).filter(|c| world.has(entity, *c)) {
                write(world, entity, component, field, Value::I32(fill));
                break;
            }
        }
    }
    if let (Some(words), Some(text)) = (words, world.component("Text")) {
        let label = match world.get(entity, look, "label") {
            Ok(Value::Str(name)) if !name.is_empty() => world.named(&name),
            _ => Some(entity),
        };
        if let Some(target) = label.filter(|target| world.has(*target, text)) {
            write(world, target, text, "color", Value::I32(words));
        }
    }
    true
}

fn paint(world: &mut World, entity: Entity, colour: Option<i32>) {
    let Some(colour) = colour else { return };
    for (component, field) in [("Rect", "color"), ("Sprite", "tint"), ("Text", "color")] {
        if let Some(component) = world.component(component).filter(|component| world.has(entity, *component))
        {
            write(world, entity, component, field, Value::I32(colour));
            return;
        }
    }
}

/// Makes every slider, bar, choice and toggle show its value, shown or not: a `fill`
/// node is as wide as its slider or bar is full, a choice's `label` reads its option,
/// and a toggle's `mark` is shown while it is on.
pub(crate) fn show(ids: &Ids, world: &mut World, placed: &[Placed]) -> Result<(), UiError> {
    let words = world.component("Text");
    for node in placed {
        let entity = node.entity;
        let missing = |world: &World, field, part: &str, needs| UiError::NoPart {
            node: called(world, entity),
            field,
            part: part.to_owned(),
            needs,
        };
        for (filled, field) in [(ids.slider, "Slider.fill"), (ids.bar, "Bar.fill")] {
            if !world.has(entity, filled) {
                continue;
            }
            let fill = text(world, entity, filled, "fill");
            if !fill.is_empty() {
                let part = world.named(fill).filter(|part| world.has(*part, ids.node));
                let Some(part) = part else { return Err(missing(world, field, fill, "Node")) };
                let of = |field| number(world, entity, filled, field);
                let (min, max) = (of("min"), of("max"));
                let full = if max != min { ((of("value") - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 };
                // The fill's own `Anchor.dx` is kept clear at both ends: a fill inside a frame.
                let clear =
                    if world.has(part, ids.anchor) { number(world, part, ids.anchor, "dx") } else { 0.0 };
                let room = (node.w - 2.0 * clear).max(0.0);
                write(world, part, ids.node, "w", Value::F32(room * full));
                // An empty bar draws nothing: a sliced sprite of no width still has borders.
                write(world, part, ids.node, "shown", Value::Bool(full > 0.0));
            }
        }
        if world.has(entity, ids.slider) {
            let label = text(world, entity, ids.slider, "label");
            if !label.is_empty() {
                let part = world.named(label).zip(words).filter(|(part, words)| world.has(*part, *words));
                let Some((part, words)) = part else {
                    return Err(missing(world, "Slider.label", label, "Text"));
                };
                // As many decimals as its step has, and two for a slider with none.
                let step = number(world, entity, ids.slider, "step");
                let whole = |places: &i32| {
                    let scaled = step * 10f32.powi(*places);
                    (scaled - scaled.round()).abs() < 1e-3
                };
                let places = if step > 0.0 { (0..3).find(whole).unwrap_or(3) } else { 2 };
                let value = number(world, entity, ids.slider, "value");
                write(world, part, words, "text", Value::Str(format!("{value:.*}", places as usize)));
            }
        }
        if world.has(entity, ids.toggle) {
            let mark = text(world, entity, ids.toggle, "mark");
            if !mark.is_empty() {
                let part = world.named(mark).filter(|part| world.has(*part, ids.node));
                let Some(part) = part else { return Err(missing(world, "Toggle.mark", mark, "Node")) };
                let on = world.get(entity, ids.toggle, "on") == Ok(Value::Bool(true));
                write(world, part, ids.node, "shown", Value::Bool(on));
            }
        }
        if world.has(entity, ids.choice) {
            let label = text(world, entity, ids.choice, "label");
            let has_words = |world: &World, entity| words.filter(|words| world.has(entity, *words));
            let part = match label.is_empty() {
                // Its own text, when it has one.
                true => has_words(world, entity).map(|words| (entity, words)),
                false => {
                    let part = world.named(label).and_then(|part| Some((part, has_words(world, part)?)));
                    Some(part.ok_or_else(|| missing(world, "Choice.label", label, "Text"))?)
                }
            };
            if let Some((part, words)) = part {
                let count = options(world, ids.choice, entity);
                let index = whole(world, entity, ids.choice, "index").rem_euclid(count.max(1)) as usize;
                let options = text(world, entity, ids.choice, "options");
                let option = options.split('|').nth(index).unwrap_or_default().to_owned();
                write(world, part, words, "text", Value::Str(option));
            }
        }
    }
    Ok(())
}
