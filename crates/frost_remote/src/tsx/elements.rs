//! One HTML element of a component: its tag and attributes checked, its classes read
//! (all the lists a `?:` between strings can give), and the Luau that keeps its node as
//! the component's values say.

use std::borrow::Cow;
use std::rc::Rc;

use frost_ui::screens::form::{Lib, Op};

use super::classes::Style;
use super::exprs::{Bound, Val};
use super::lowered::{all, bin, chain, func, id, index, lib, name as named, num, text, word, Ls, L};
use super::nodes::{self, Attrs, Field, Made, Spec, Template};
use super::shape::{Def, Render};
use super::tree::*;
use super::{did_you_mean, Fault, Ty};

const TAGS: &[&str] = &[
    "div", "span", "p", "h1", "h2", "h3", "label", "button", "img", "input", "select", "progress", "dialog",
];

/// Attributes every element takes, and those of each tag.
const ANY: &[&str] = &[
    "className",
    "hidden",
    "id",
    "key",
    "autoFocus",
    "data-nav-up",
    "data-nav-down",
    "data-nav-left",
    "data-nav-right",
];

fn takes(tag: &str) -> &'static [&'static str] {
    match tag {
        "div" => &["aria-modal"],
        "button" => &["onClick", "disabled", "type"],
        "range" => &["type", "min", "max", "step", "value", "onChange"],
        "checkbox" => &["type", "checked", "onChange"],
        "select" => &["value", "onChange"],
        "progress" => &["value", "max"],
        "img" => &["src"],
        "dialog" => &["open", "onCancel", "aria-modal"],
        _ => &[],
    }
}

fn refused(at: At, said: impl Into<String>) -> Fault {
    Fault::new(at, "E0493", said)
}

/// A class list that may be one of several, and the value that picks one.
struct Classes<'v> {
    options: Vec<Cow<'v, str>>,
    pick: Option<L>,
}

impl Classes<'_> {
    /// The list it is: the value that picks, or its one option.
    fn picked(&self) -> L {
        self.pick.clone().unwrap_or_else(|| text(&self.options[0]))
    }
}

fn classes<'a: 'v, 'v>(def: &mut Def<'a>, value: &'v Expr<'v>) -> Result<Classes<'v>, Fault> {
    let one = |text: Cow<'v, str>| Classes { options: vec![text], pick: None };
    Ok(match &value.kind {
        Kind::Text(text) => one(Cow::Borrowed(text.as_ref())),
        Kind::Name(name) => match def.lower.find(name) {
            Some(Bound::Const(_, Val::Str(text))) => one(Cow::Owned(text.clone())),
            Some(Bound::Value(..)) if def.exprs.contains_key(*name) => {
                let value: &'v Expr<'v> = def.exprs[*name];
                return classes(def, value);
            }
            _ => return Err(refused(value.at, "a class list is a string, a `const` string, a `?:` between them or a template string of them, written in the screen's file")),
        },
        Kind::If(test, then, other) => {
            let (test, ty) = def.lower.expr(test)?;
            def.lower.truth(value.at, &ty, "the test of `?:` between class lists")?;
            let (a, b) = (classes(def, then)?, classes(def, other)?);
            let pick = L::If(Box::new(test), Box::new(a.picked()), Box::new(b.picked()));
            let mut options = a.options;
            for option in b.options {
                if !options.contains(&option) {
                    options.push(option);
                }
            }
            Classes { options, pick: Some(pick) }
        }
        Kind::Template(texts, values) => {
            let mut options = vec![Cow::Borrowed("")];
            let mut parts = Vec::new();
            let mut dynamic = false;
            for (at, written) in texts.iter().enumerate() {
                if !written.is_empty() {
                    options.iter_mut().for_each(|o| o.to_mut().push_str(written));
                }
                parts.push(text(written));
                if let Some(part) = values.get(at) {
                    let part = classes(def, part)?;
                    dynamic |= part.pick.is_some();
                    parts.push(part.picked());
                    options = options.iter().flat_map(|o| part.options.iter().map(move |p| Cow::Owned(format!("{o}{p}")))).collect();
                    if options.len() > 16 {
                        return Err(refused(value.at, "a class list here can be one of at most 16"));
                    }
                }
            }
            Classes { options, pick: dynamic.then(|| chain(parts)) }
        }
        _ => return Err(refused(value.at, "a class list is a string, a `const` string, a `?:` between them or a template string of them")),
    })
}

/// Fields a class that changes may change, of the element's own entity or one it makes.
fn settable(component: &str, field: &str) -> bool {
    matches!(
        (component, field),
        ("Rect", "color")
            | ("Rect", "alpha")
            | ("Backdrop", _)
            | ("Text", "color")
            | ("Text", "size")
            | ("Opacity", "alpha")
            | ("Node", "w")
            | ("Node", "h")
            | ("Node", "shown")
            | ("Node", "turn")
            | ("Shadow", _)
            | ("Corners", _)
            | ("Border", _)
            | ("Halo", _)
            | ("Gradient", _)
            | ("Look", _)
    )
}

pub(crate) fn element(
    def: &mut Def,
    element: &Element,
    render: &mut Render,
    templates: &mut Vec<Template>,
    conds: &[L],
    root: bool,
) -> Result<(), Fault> {
    let at = element.at;
    let attr = |name: &str| element.attrs.iter().find(|a| a.name == name);
    let static_text = |name: &str| -> Option<String> {
        attr(name).and_then(|a| match a.value.as_ref().map(|v| &v.kind) {
            Some(Kind::Text(text)) => Some(text.to_string()),
            _ => None,
        })
    };
    let mut tag = element.tag;
    if !TAGS.contains(&tag) {
        return Err(refused(
            at,
            format!(
                "`<{tag}>` is not taken: {}.{}",
                TAGS.join(", "),
                did_you_mean(tag, TAGS.iter().copied())
            ),
        ));
    }
    if tag == "input" {
        tag = match static_text("type").as_deref() {
            Some("range") => "range",
            Some("checkbox") => "checkbox",
            Some(other) => {
                return Err(refused(
                    at,
                    format!("`<input type=\"{other}\">` is not taken yet: `range` and `checkbox` are"),
                ))
            }
            None => {
                return Err(refused(at, "an `input` says its type: `type=\"range\"` or `type=\"checkbox\"`"))
            }
        };
    }
    for a in &element.attrs {
        if !ANY.contains(&a.name) && !takes(tag).contains(&a.name) {
            let known: Vec<&str> = ANY.iter().chain(takes(tag)).copied().collect();
            let said = match a.name {
                "class" => "write `className`, as in Preact's JSX".to_owned(),
                "style" => "`style` is not taken: classes say how a node looks".to_owned(),
                "onInput" => "write `onChange`: it runs as a person moves the control".to_owned(),
                name => format!(
                    "`{name}` is not taken on `<{}>`.{}",
                    element.tag,
                    did_you_mean(name, known.iter().copied())
                ),
            };
            return Err(refused(a.at, said));
        }
    }
    // Words: what a text element or a button says, worked out now or each render.
    let words = matches!(tag, "span" | "p" | "h1" | "h2" | "h3" | "button")
        || (tag == "label" && element.children.iter().all(|c| !matches!(c, Child::Element(_))));
    let mut pieces: Vec<L> = Vec::new();
    let mut fixed = Some(String::new());
    if words {
        for child in &element.children {
            match child {
                Child::Text(_, written) => {
                    pieces.push(text(written));
                    if let Some(f) = fixed.as_mut() {
                        f.push_str(written);
                    }
                }
                Child::Expr(value) => {
                    let known = match constant_of(def, value) {
                        Some(Val::Num(n)) => Some(super::exprs::number(n)),
                        Some(Val::Str(text)) => Some(text),
                        _ => None,
                    };
                    if let Some(known) = known {
                        pieces.push(text(&known));
                        if let Some(f) = fixed.as_mut() {
                            f.push_str(&known);
                        }
                    } else {
                        let (l, _) = def.lower.expr(value)?;
                        pieces.push(lib(Lib::Str, vec![l]));
                        fixed = None;
                    }
                }
                Child::Element(inner) => {
                    return Err(refused(
                        inner.at,
                        format!("`<{}>` holds words only: put elements beside it in a box", element.tag),
                    ));
                }
            }
        }
    }
    // Options of a select, with their values.
    let mut options = Vec::new();
    let mut values = Vec::new();
    if tag == "select" {
        for child in &element.children {
            match child {
                Child::Element(option) if option.tag == "option" => {
                    let value =
                        option.attrs.iter().find(|a| a.name == "value").and_then(|a| a.value.as_ref());
                    let value = value.and_then(|v| constant_of(def, v)).ok_or_else(|| {
                        refused(
                            option.at,
                            "an `option` has a `value` written there: `value=\"low\"` or `value={2}`",
                        )
                    })?;
                    let label: String = option
                        .children
                        .iter()
                        .filter_map(|c| match c {
                            Child::Text(_, t) => Some(t.clone()),
                            _ => None,
                        })
                        .collect();
                    options.push(label);
                    values.push(value);
                }
                Child::Text(..) => {}
                _ => return Err(refused(element.at, "a `select` holds `option`s only")),
            }
        }
        if values.windows(2).any(|w| std::mem::discriminant(&w[0]) != std::mem::discriminant(&w[1])) {
            return Err(Fault::new(
                element.at,
                "E0495",
                "a select's options have values of one kind: all strings, all numbers or all true or false",
            ));
        }
    }
    let number = |name: &str, default: f64| -> Result<f64, Fault> {
        match attr(name).and_then(|a| a.value.as_ref()) {
            None => Ok(default),
            Some(Expr { kind: Kind::Number(n), .. }) => Ok(*n),
            Some(value) => match constant_of(def, value) {
                Some(Val::Num(n)) => Ok(n),
                _ if tag == "progress" || tag == "range" => Ok(default),
                _ => {
                    Err(refused(value.at, format!("`{name}` here is a number written there: `{name}={{1}}`")))
                }
            },
        }
    };
    let mut attrs = Attrs {
        only_text: tag == "label" && words,
        focus: attr("autoFocus").is_some(),
        modal: static_text("aria-modal").as_deref() == Some("true"),
        cancel: attr("onCancel").is_some(),
        min: number("min", 0.0)?,
        max: number("max", if tag == "progress" || tag == "range" { 1.0 } else { 0.0 })?,
        step: number("step", 0.1)?,
        options,
        src: static_text("src").unwrap_or_default(),
        ..Attrs::default()
    };
    if tag == "img" && attrs.src.is_empty() && attr("src").and_then(|a| a.value.as_ref()).is_none() {
        return Err(refused(at, "an `img` names its picture: `src=\"art/coin.png\"`, or `src={picture}`"));
    }
    for (attribute, direction) in [
        ("data-nav-up", "up"),
        ("data-nav-down", "down"),
        ("data-nav-left", "left"),
        ("data-nav-right", "right"),
    ] {
        if let Some(a) = attr(attribute) {
            let target = static_text(attribute).ok_or_else(|| {
                refused(
                    a.at,
                    format!("`{attribute}` names an `id` written in quotes: `{attribute}=\"settings\"`"),
                )
            })?;
            attrs.nav.push((direction, target));
        }
    }
    let dynamic = |name: &str| -> Option<&Expr> {
        attr(name)
            .and_then(|a| a.value.as_ref())
            .filter(|v| !matches!(v.kind, Kind::Text(_) | Kind::Truth(_) | Kind::Number(_)))
    };
    let flag = |name: &str| match attr(name) {
        Some(Attr { value: None, .. }) => Some(true),
        Some(Attr { value: Some(Expr { kind: Kind::Truth(b), .. }), .. }) => Some(*b),
        _ => None,
    };
    attrs.hidden = flag("hidden") == Some(true);
    attrs.disabled = flag("disabled") == Some(true);
    if tag == "dialog" && flag("open") != Some(true) {
        attrs.hidden = dynamic("open").is_none() || attrs.hidden;
    }
    // Its classes: one list, or several a value chooses between.
    let class_value = attr("className").and_then(|a| a.value.as_ref());
    let classes = match &class_value {
        Some(value) => classes(def, value)?,
        None => Classes { options: vec![Cow::Borrowed("")], pick: None },
    };
    let class_at = class_value.as_ref().map_or(at, |v| v.at);
    let mut specs = Vec::new();
    let mut styles = Vec::new();
    for option in &classes.options {
        let style: Style = def.style(option, class_at)?;
        let spec = nodes::spec(tag, &style, fixed.as_deref(), &attrs)
            .map_err(|why| Fault::new(class_at, "E0494", why))?;
        styles.push(style);
        specs.push(spec);
    }
    let looks =
        if specs.len() > 1 { Some(variants(&specs, &styles, &classes.options, class_at)?) } else { None };
    let spec = with_union(&specs);
    let local = match static_text("id") {
        Some(id) => format!("#{id}"),
        None => def.local(),
    };
    // The node's name: the screen's and its id, or the prefix and its local.
    let name = match local.strip_prefix('#') {
        Some(id) => vec![text(&format!("{}-{id}", def.screen))],
        None => vec![L::Slot(def.prefix_var()), text(&format!("-{local}"))],
    };
    // The node's name with a suffix: `name .. "-label"`.
    let suffixed = |suffix: &str| chain(name.iter().cloned().chain([text(suffix)]));
    // What the node shows that changes.
    let mut shown: Vec<L> = conds.to_vec();
    if let Some(hidden) = dynamic("hidden") {
        let (l, ty) = def.lower.expr(hidden)?;
        def.lower.truth(hidden.at, &ty, "`hidden`")?;
        shown.push(L::Not(Box::new(l)));
    } else if attrs.hidden && tag != "dialog" {
        shown.push(L::Bool(false));
    }
    if let Some(open) = dynamic("open") {
        let (l, ty) = def.lower.expr(open)?;
        def.lower.truth(open.at, &ty, "`open`")?;
        shown.push(l);
    }
    let put = |target: L, component: &str, field: &str, value: L| {
        Ls::Do(lib(Lib::Put, vec![target, text(component), text(field), value]))
    };
    if !shown.is_empty() || root {
        let value = if shown.is_empty() { L::Bool(true) } else { all(shown) };
        render.push(put(chain(name.clone()), "Node", "shown", value.clone()));
        if spec.made.iter().any(|m| m.suffix == "-backdrop") {
            render.push(put(suffixed("-backdrop"), "Node", "shown", value));
        }
    }
    if fixed.is_none() && words {
        let target = if spec.made.iter().any(|m| m.suffix == "-label") {
            suffixed("-label")
        } else {
            chain(name.clone())
        };
        render.push(put(target, "Text", "text", chain(pieces)));
    }
    if let Some(looks) = looks {
        let pick = classes.pick.clone().unwrap_or(L::Nil);
        render.push(Ls::Do(lib(Lib::Look, vec![chain(name.clone()), pick, looks])));
    }
    write_values(def, tag, &name, element, &values, render)?;
    let mut children = Vec::new();
    if !words && tag != "select" {
        for child in &element.children {
            def.child(child, render, &mut children, &[])?;
        }
    }
    templates.push(Template::Element { local, spec: Box::new(spec), children });
    Ok(())
}

fn constant_of(def: &Def, value: &Expr) -> Option<Val> {
    match &value.kind {
        Kind::Text(t) => Some(Val::Str(t.to_string())),
        Kind::Number(n) => Some(Val::Num(*n)),
        Kind::Truth(b) => Some(Val::Truth(*b)),
        Kind::Name(name) => match def.lower.find(name) {
            Some(Bound::Const(_, val)) => Some(val.clone()),
            _ => None,
        },
        _ => None,
    }
}

/// The values a control shows, its handlers, and what a bar or a dialog says.
fn write_values(
    def: &mut Def,
    tag: &str,
    name: &[L],
    element: &Element,
    values: &[Val],
    render: &mut Render,
) -> Result<(), Fault> {
    let attr = |n: &str| element.attrs.iter().find(|a| a.name == n).and_then(|a| a.value.as_ref());
    let opts = || L::List(values.iter().map(Val::l).collect());
    let suffixed = |suffix: &str| chain(name.iter().cloned().chain([text(suffix)]));
    let value_ty = values.first().map_or(Ty::Any, Val::ty);
    let write = |def: &mut Def,
                 attribute: &str,
                 call: Lib,
                 component: &str,
                 field: &str,
                 ty: Ty,
                 render: &mut Render|
     -> Result<(), Fault> {
        if let Some(value) = attr(attribute) {
            let (l, got) = def.lower.expr(value)?;
            if !matches!((&ty, &got), (_, Ty::Any) | (Ty::Any, _)) && ty != got {
                return Err(Fault::new(
                    value.at,
                    "E0495",
                    format!("`{attribute}` here is {}, and this is {}", ty.said(), got.said()),
                ));
            }
            let l = if tag == "select" { lib(Lib::IndexIn, vec![opts(), l]) } else { l };
            render
                .push(Ls::Do(lib(call, vec![chain(name.iter().cloned()), text(component), text(field), l])));
        }
        Ok(())
    };
    let (control, put) = (Lib::Control, Lib::Put);
    match tag {
        "range" => {
            write(def, "value", control, "Slider", "value", Ty::Number, render)?;
            // Bounds that change (a list of settings mapped to sliders) are written each step.
            for bound in ["min", "max", "step"] {
                if attr(bound).is_some_and(|v| !matches!(v.kind, Kind::Number(_))) {
                    write(def, bound, put, "Slider", bound, Ty::Number, render)?;
                }
            }
        }
        "checkbox" => write(def, "checked", control, "Toggle", "on", Ty::Truth, render)?,
        "select" => write(def, "value", control, "Choice", "index", value_ty, render)?,
        "progress" => {
            write(def, "value", put, "Bar", "value", Ty::Number, render)?;
            if attr("max").is_some_and(|v| !matches!(v.kind, Kind::Number(_))) {
                write(def, "max", put, "Bar", "max", Ty::Number, render)?;
            }
        }
        "img" if attr("src").is_some_and(|v| !matches!(v.kind, Kind::Text(_))) => {
            write(def, "src", put, "Sprite", "image", Ty::Text, render)?;
        }
        "button" if attr("disabled").is_some_and(|v| !matches!(v.kind, Kind::Truth(_))) => {
            write(def, "disabled", put, "Node", "locked", Ty::Truth, render)?;
        }
        _ => {}
    }
    let handler = |event: &str| element.attrs.iter().find(|a| a.name == event).and_then(|a| a.value.as_ref());
    let kinds: &[(&str, &str, &str)] =
        &[("onClick", "", "button"), ("onChange", "", "change"), ("onCancel", ".back", "back")];
    for (event, suffix, kind) in kinds {
        let Some(function) = handler(event) else { continue };
        let bound = match (*kind, tag) {
            ("change", "range") => vec![Bound::Change("range", id(""))],
            ("change", "checkbox") => vec![Bound::Change("checkbox", id(""))],
            ("change", "select") => vec![Bound::Change("select", id(""))],
            _ => Vec::new(),
        };
        let made = match &function.kind {
            Kind::Arrow(params, body) => def.lower.function(params, body, &bound)?,
            Kind::Name(_) => def.lower.expr(function)?.0,
            _ => {
                return Err(refused(
                    function.at,
                    format!("`{event}` takes a function: `{event}={{() => ...}}`"),
                ))
            }
        };
        let made = if tag == "select" && *kind == "change" {
            // The event with its option, made anew (the engine's form writes no field):
            // `function(e) local handle = made; handle(R.merge(e, { option = opts[e.value + 1] })) end`.
            let picked = index(opts(), bin(Op::Add, index(named("e"), text("value")), num(1.0)));
            let event = lib(Lib::Merge, vec![named("e"), L::Record(vec![("option".into(), picked)])]);
            let body =
                vec![Ls::Local(id("handle"), made), Ls::Do(L::Call(Box::new(named("handle")), vec![event]))];
            func(vec![id("e")], body)
        } else {
            made
        };
        render.push(Ls::Do(lib(Lib::On, vec![suffixed(suffix), made])));
    }
    Ok(())
}

/// A field's value for the form.
fn field(value: &Field) -> L {
    match value {
        Field::Num(n) => num(*n),
        Field::Whole(n) => num(*n as f64),
        Field::Colour(c) => num(f64::from(*c)),
        Field::Text(s) => L::Str(Rc::clone(s)),
        Field::Word(s) => text(s),
        Field::Truth(b) => L::Bool(*b),
    }
}

/// The writes each class list makes, as a table by the list, when they differ only in
/// what a class that changes may change: each write `{suffix, component, field, value}`,
/// with a time and an easing after it when it is tweened.
fn variants(specs: &[Spec], styles: &[Style], options: &[Cow<str>], at: At) -> Result<L, Fault> {
    let first = &specs[0];
    let mut table = Vec::new();
    let write =
        |suffix: &'static str, component: &'static str, field: &'static str, value: L, more: Vec<L>| {
            let mut list = Vec::with_capacity(4 + more.len());
            list.extend([word(suffix), word(component), word(field), value]);
            list.extend(more);
            L::List(list)
        };
    for (index, spec) in specs.iter().enumerate() {
        if spec.made.len() != first.made.len()
            || spec.made.iter().zip(&first.made).any(|(a, b)| a.suffix != b.suffix)
        {
            return Err(Fault::new(at, "E0494", "the class lists a `?:` chooses between may change colours, sizes, opacity, place and visibility only: what the node is (a stack, a fill, a label) stays"));
        }
        // Each write with the component it writes.
        let mut writes: Vec<(&str, L)> = Vec::new();
        // A control with a `Look` has one writer for each colour the Look styles by state:
        // a list writes the Look's resting colour, never the field the Look writes over.
        let looked = spec.made.first().is_some_and(|own| own.parts.has("Look"));
        let owner =
            |suffix: &'static str, component: &'static str, field: &'static str| match (component, field) {
                ("Rect", "color") | ("Sprite", "tint") if looked => ("", "Look", "normal"),
                ("Text", "color") if looked => ("", "Look", "text"),
                ("Halo", "ring_width") if looked => ("", "Look", "ring"),
                _ => (suffix, component, field),
            };
        for (made, base) in spec.made.iter().zip(&first.made) {
            for component in made.parts.components() {
                for (name, value) in made.parts.of(component) {
                    let other = base.parts.get(component, name);
                    if !settable(component, name) && other != Some(value) {
                        return Err(Fault::new(at, "E0494", format!("the class lists a `?:` chooses between differ in `{component}.{name}`, which does not change once made: only colours, sizes, opacity, place and visibility do")));
                    }
                    if settable(component, name) {
                        let (suffix, component, name) = owner(made.suffix, component, name);
                        writes.push((component, write(suffix, component, name, field(value), Vec::new())));
                    }
                }
            }
        }
        let style = &styles[index];
        if style.absolute {
            let mut placed = Vec::with_capacity(6);
            nodes::anchor(style, |field, value| placed.push((field, value)));
            let (dx, dy) = placed.iter().fold((0.0, 0.0), |(dx, dy), (field, value)| match (*field, value) {
                ("dx", Field::Num(n)) => (*n, dy),
                ("dy", Field::Num(n)) => (dx, *n),
                _ => (dx, dy),
            });
            // Which side it is placed from, and whether it spans: a list may move it to another.
            let side = |name: &str| placed.iter().find(|(f, _)| *f == name).map(|(_, v)| field(v));
            for (name, default) in [
                ("x", num(0.0)),
                ("y", num(1.0)),
                ("stretch_x", L::Bool(false)),
                ("stretch_y", L::Bool(false)),
            ] {
                writes.push(("Anchor", write("", "Anchor", name, side(name).unwrap_or(default), Vec::new())));
            }
            let tween = style.transition.map(|(ms, ease)| vec![num(ms), text(ease)]).unwrap_or_default();
            writes.push(("Anchor", write("", "Anchor", "dx", num(dx), tween.clone())));
            writes.push(("Anchor", write("", "Anchor", "dy", num(dy), tween)));
        }
        if let (Some((ms, ease)), Some(alpha)) = (style.transition, style.opacity) {
            writes.retain(|(component, _)| *component != "Opacity");
            writes.push(("Opacity", write("", "Opacity", "alpha", num(alpha), vec![num(ms), text(ease)])));
        }
        table.push(((&*options[index]).into(), L::List(writes.into_iter().map(|(_, w)| w).collect())));
    }
    Ok(L::Record(table))
}

/// Spec of the first list, with every component any list has: a field only one list
/// sets is in the scene form at its default, so the others can write it.
fn with_union(specs: &[Spec]) -> Spec {
    let mut spec = specs[0].clone();
    for other in &specs[1..] {
        for (made, theirs) in spec.made.iter_mut().zip(&other.made) {
            merge(made, theirs);
        }
    }
    spec
}

fn merge(made: &mut Made, theirs: &Made) {
    for (component, field, value) in theirs.parts.fields() {
        if made.parts.get(component, field).is_none() {
            let default = match (component, field) {
                ("Opacity", "alpha") => Field::Num(1.0),
                ("Node", "shown") => Field::Truth(true),
                _ => value.clone(),
            };
            nodes::set(&mut made.parts, component, field, default);
        }
    }
}
