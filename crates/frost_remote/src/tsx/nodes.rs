//! What an element becomes in the scene form: its entity's components and the entities
//! it makes beside it (a slider's fill, a checkbox's mark, a button's label), and how a
//! component's template is laid out as named nodes ([`expand`]), which is the `.toml`
//! a screen compiles to.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::rc::Rc;

use super::classes::{Size, Style};
use super::expansion::{calls_of, Expansion};
use super::lowered::Component;
use super::Fault;

pub(crate) use super::parts::{set, Field, Parts};

/// An entity an element makes: a suffix to its name (empty for its own), whether it is
/// in the element's node (else in the frame, a dialog's backdrop), and its parts. Strings
/// may hold `{self}` (the element's name) and `{screen}`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Made {
    pub(crate) suffix: &'static str,
    pub(crate) inside: bool,
    /// How many layers above the element's own it is drawn.
    pub(crate) above: i64,
    pub(crate) parts: Parts,
}

/// What an element is in the layout: everything the expansion needs that depends on what
/// it is in or what is in it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Spec {
    pub(crate) made: Vec<Made>,
    pub(crate) style: Style,
    /// Its children are laid out across (`label`'s default) rather than down.
    pub(crate) across: bool,
    /// A text element: it holds no nodes, and its own box is its words.
    pub(crate) leaf: bool,
    /// `autoFocus`: it takes the focus as it is shown.
    pub(crate) focus: bool,
}

/// Each component's elements by its name.
pub(crate) type Templates<'t> = BTreeMap<&'t str, &'t [Template]>;

/// A component's elements as written, before they are named.
#[derive(Clone, Debug)]
pub(crate) enum Template {
    /// An element: its local name in the component, what it is, what it holds.
    Element { local: String, spec: Box<Spec>, children: Vec<Template> },
    /// A component used here: its local site and the component.
    Call { local: String, component: String },
    /// Rows of a `.map`: a fixed number (a `const` array) or a pool.
    Rows { local: String, count: usize, row: Box<Template> },
}

/// A node of the expanded screen: its name and what it is in, for the focus's view of
/// what is shown.
pub(crate) struct Expanded {
    pub(crate) toml: String,
    pub(crate) parents: Vec<(Rc<str>, Rc<str>)>,
    pub(crate) roots: Vec<Rc<str>>,
    pub(crate) focus: Vec<Rc<str>>,
    pub(crate) dialogs: Vec<Rc<str>>,
    /// Every node a person can move the focus to, so the script knows each by name.
    pub(crate) controls: Vec<Rc<str>>,
}

pub(crate) struct Expander<'a> {
    pub(crate) screen: &'a str,
    pub(crate) templates: &'a Templates<'a>,
    /// The scene form, each node written as it is laid out.
    pub(crate) toml: String,
    /// The parts of the node being written, kept for the next.
    pub(crate) scratch: Parts,
    /// The names in `entities`, to find one twice without a search of them all.
    pub(crate) named: HashSet<Rc<str>, std::hash::BuildHasherDefault<frost_ui::screens::form::Quick>>,
    pub(crate) parents: Vec<(Rc<str>, Rc<str>)>,
    pub(crate) faults: Vec<Fault>,
    pub(crate) focus: Vec<Rc<str>>,
    pub(crate) dialogs: Vec<Rc<str>>,
    pub(crate) controls: Vec<Rc<str>>,
    /// Each component by its name, with what its calls were expanded to before
    /// (`Expansion`), and this compile's number among the program's.
    pub(crate) components: &'a BTreeMap<&'a str, &'a Rc<Component>>,
    pub(crate) compile: u64,
    /// Every name taken, in order (`named` as a list).
    pub(crate) taken: Vec<Rc<str>>,
}

/// What a node is placed in.
#[derive(Clone, Copy)]
struct Within<'a> {
    /// Its name, none for the frame.
    name: Option<&'a Rc<str>>,
    /// The stack's direction, when the parent lays its children out as one.
    flow: Option<&'static str>,
    depth: i64,
    /// The stacking (`z-*`) of everything it is in: a dialog stands 10 over what it is in.
    z: i64,
}

const LAYER: i64 = 100;

impl<'a> Expander<'a> {
    pub(crate) fn screen(mut self, root: &str) -> Result<Expanded, Vec<Fault>> {
        let mut roots = Vec::new();
        let mut prefix = String::with_capacity(64);
        prefix.push_str(self.screen);
        let frame = Within { name: None, flow: None, depth: 0, z: 0 };
        let mut order = 0;
        let screen = self.screen;
        let _ = writeln!(
            self.toml,
            "# Made by frost from ui/{screen}.tsx. Do not edit: it is made again from that file."
        );
        self.call(root, &mut prefix, frame, &mut order, &mut roots);
        if !self.faults.is_empty() {
            return Err(self.faults);
        }
        Ok(Expanded {
            toml: self.toml,
            parents: self.parents,
            roots,
            focus: self.focus,
            dialogs: self.dialogs,
            controls: self.controls,
        })
    }

    fn call(
        &mut self,
        component: &str,
        prefix: &mut String,
        within: Within,
        order: &mut i64,
        roots: &mut Vec<Rc<str>>,
    ) {
        let all = self.templates;
        let Some(&templates) = all.get(component) else { return };
        let Some(&kept) = self.components.get(component) else { return };
        let parent = within.name;
        let same = |e: &Expansion| {
            e.parent.as_ref() == parent
                && (e.flow, e.depth, e.z, e.order) == (within.flow, within.depth, within.z, *order)
                && e.calls.iter().all(|c| self.components.get(&*c.name).is_some_and(|now| Rc::ptr_eq(now, c)))
        };
        let placed = {
            let expanded = kept.expanded.borrow();
            match expanded.get(prefix.as_str()).filter(|e| same(e)) {
                Some(e) if e.taken.iter().all(|name| !self.named.contains(name)) => {
                    e.used.set(self.compile);
                    self.toml.push_str(&e.toml);
                    self.parents.extend(e.parents.iter().cloned());
                    roots.extend(e.roots.iter().cloned());
                    self.focus.extend(e.focus.iter().cloned());
                    self.dialogs.extend(e.dialogs.iter().cloned());
                    self.controls.extend(e.controls.iter().cloned());
                    for name in &e.taken {
                        self.take_name(Rc::clone(name));
                    }
                    *order += e.moved;
                    true
                }
                _ => false,
            }
        };
        if placed {
            return;
        }
        let at = (self.toml.len(), self.parents.len(), roots.len(), self.focus.len(), self.dialogs.len());
        let (controls, taken, faults, from) =
            (self.controls.len(), self.taken.len(), self.faults.len(), *order);
        for template in templates {
            self.node(template, prefix, within, order, roots);
        }
        if self.faults.len() > faults {
            return;
        }
        let mut calls = Vec::new();
        calls_of(templates, all, self.components, &mut calls);
        let at_prefix: Box<str> = (**prefix).into();
        kept.expanded.borrow_mut().insert(
            at_prefix,
            Expansion {
                parent: parent.cloned(),
                flow: within.flow,
                depth: within.depth,
                z: within.z,
                order: from,
                calls,
                used: std::cell::Cell::new(self.compile),
                toml: self.toml[at.0..].into(),
                parents: self.parents[at.1..].to_vec(),
                roots: roots[at.2..].to_vec(),
                focus: self.focus[at.3..].to_vec(),
                dialogs: self.dialogs[at.4..].to_vec(),
                controls: self.controls[controls..].to_vec(),
                taken: self.taken[taken..].to_vec(),
                moved: *order - from,
            },
        );
    }

    /// A name taken by a node, never to be taken again in the screen.
    fn take_name(&mut self, name: Rc<str>) {
        self.taken.push(Rc::clone(&name));
        self.named.insert(name);
    }

    /// Lays one template out under `within`, as the next of its children by `order`.
    /// The names of the nodes it puts straight in `within` go on `roots`.
    fn node(
        &mut self,
        template: &Template,
        prefix: &mut String,
        within: Within,
        order: &mut i64,
        roots: &mut Vec<Rc<str>>,
    ) {
        match template {
            // The prefix grows by what is in it and is cut back after: no name is made twice.
            Template::Call { local, component } => {
                let len = prefix.len();
                prefix.push('-');
                prefix.push_str(local);
                self.call(component, prefix, within, order, roots);
                prefix.truncate(len);
            }
            Template::Rows { local, count, row } => {
                let len = prefix.len();
                for at in 1..=*count {
                    let _ = write!(prefix, "-{local}-{at}");
                    self.node(row, prefix, within, order, roots);
                    prefix.truncate(len);
                }
            }
            Template::Element { local, spec, children } => {
                let name: Rc<str> = match local.strip_prefix('#') {
                    Some(id) => format!("{}-{id}", self.screen).into(),
                    None => {
                        let len = prefix.len();
                        prefix.push('-');
                        prefix.push_str(local);
                        let name = Rc::from(&**prefix);
                        prefix.truncate(len);
                        name
                    }
                };
                *order += 1;
                roots.push(Rc::clone(&name));
                self.element(&name, spec, children, prefix, within, *order);
            }
        }
    }

    fn element(
        &mut self,
        name: &Rc<str>,
        spec: &Spec,
        children: &[Template],
        prefix: &mut String,
        within: Within,
        order: i64,
    ) {
        let style = &spec.style;
        if self.named.contains(&**name) {
            self.faults.push(Fault::new(0, "E0493", format!("two elements are named `{name}`: an `id` is written once in a screen, never in a component used twice or in a list")));
            return;
        }
        if spec.focus {
            self.focus.push(Rc::clone(name));
        }
        let control = |(c, _, _): &(&str, &str, _)| matches!(*c, "Button" | "Slider" | "Toggle" | "Choice");
        if spec.made.first().is_some_and(|own| own.parts.0.iter().any(control)) {
            self.controls.push(Rc::clone(name));
        }
        let depth = within.depth + 1;
        let modal =
            spec.made.first().is_some_and(|own| own.parts.get("Node", "modal") == Some(&Field::Truth(true)));
        let z = within.z + style.z as i64 + if modal { 10 } else { 0 };
        if modal {
            self.dialogs.push(Rc::clone(name));
        }
        let layer = LAYER + 2 * depth + 64 * z;
        // Children, first, to know whether this node lays them out.
        let flow = flows(spec, children, self.templates);
        // Its own parts but its place (`Transform`), which the layout gives it.
        let own = spec.made.iter().find(|made| made.suffix.is_empty()).map(|m| &m.parts);
        let mut base = std::mem::take(&mut self.scratch);
        base.0.clear();
        base.add("Transform");
        base.add("Screen");
        if let Some(parent) = within.name {
            base.0.push(("Node", "parent", Field::Text(Rc::clone(parent))));
        }
        base.0.push(("Node", "order", Field::Whole(order)));
        for (component, field, value) in own.into_iter().flat_map(Parts::fields) {
            if component != "Transform" {
                set(&mut base, component, field, value.clone());
            }
        }
        // Where it goes in what it is in.
        match within.flow {
            None => self.anchored(&mut base, style, within.name.is_none(), name),
            Some(dir) => {
                if style.absolute {
                    self.faults.push(Fault::new(0, "E0493", format!("`{name}` is `absolute` in a box that lays out its other children in the flow: wrap the flow in a `div` of its own, so a box holds only `absolute` children or none")));
                }
                let along_x = dir == "right" || dir == "left";
                if style.grow {
                    set(
                        &mut base,
                        "Anchor",
                        if along_x { "stretch_x" } else { "stretch_y" },
                        Field::Truth(true),
                    );
                }
                if style.w == Some(Size::Full) {
                    set(&mut base, "Anchor", "stretch_x", Field::Truth(true));
                }
                if style.h == Some(Size::Full) {
                    set(&mut base, "Anchor", "stretch_y", Field::Truth(true));
                }
            }
        }
        // How it lays out what it holds.
        if flow.is_some() && spec.made.iter().any(|made| made.suffix == "-bg") {
            self.faults.push(Fault::new(0, "E0494", format!("`{name}`: a colour with `/N` is taken on a box whose children are all `absolute` or none; a box that stacks its children takes a colour that covers it all (`bg-C`) until the renderer draws boxes")));
        }
        if let Some(dir) = flow {
            self.layout(&mut base, spec, dir);
        }
        layered(&mut base, layer, 1);
        base.toml(&mut self.toml, name, name, self.screen);
        self.take_name(Rc::clone(name));
        if let Some(parent) = within.name {
            self.parents.push((Rc::clone(name), Rc::clone(parent)));
        }
        // What it makes beside itself.
        for made in spec.made.iter().filter(|made| !made.suffix.is_empty()) {
            let made_name: Rc<str> = format!("{name}{}", made.suffix).into();
            let parts = &mut base;
            parts.0.clear();
            parts.add("Transform");
            parts.add("Screen");
            let parent = made.inside.then_some(name);
            match parent {
                Some(parent) => parts.0.push(("Node", "parent", Field::Text(Rc::clone(parent)))),
                None => parts.add("Node"),
            }
            for (component, field, value) in made.parts.fields() {
                set(parts, component, field, value.clone());
            }
            let at = layer + made.above;
            layered(parts, at, 0);
            // `{self}` in what it makes is the element's name.
            parts.toml(&mut self.toml, &made_name, name, self.screen);
            if let Some(parent) = parent {
                self.parents.push((Rc::clone(&made_name), Rc::clone(parent)));
            }
            self.take_name(made_name);
        }
        self.scratch = base;
        // Then what it holds.
        let inside = Within { name: Some(name), flow, depth: depth + 1, z };
        let mut order = 0;
        let mut ignored = Vec::new();
        let spacers = justify_spacers(spec, children, flow);
        if spacers.0 {
            self.spacer(name, &mut order, depth);
        }
        let count = children.len();
        for (at, child) in children.iter().enumerate() {
            self.node(child, prefix, inside, &mut order, &mut ignored);
            if spacers.1 && at + 1 < count {
                self.spacer(name, &mut order, depth);
            }
        }
        if spacers.2 {
            self.spacer(name, &mut order, depth);
        }
    }

    /// An empty node that takes an equal share of what a stack's children leave.
    fn spacer(&mut self, parent: &Rc<str>, order: &mut i64, _depth: i64) {
        *order += 1;
        let name: Rc<str> = format!("{parent}-space{order}").into();
        let mut parts = std::mem::take(&mut self.scratch);
        parts.0.clear();
        parts.add("Transform");
        parts.add("Screen");
        parts.0.extend([
            ("Node", "parent", Field::Text(Rc::clone(parent))),
            ("Node", "order", Field::Whole(*order)),
            ("Node", "pointer", Field::Truth(false)),
            ("Anchor", "stretch_x", Field::Truth(true)),
            ("Anchor", "stretch_y", Field::Truth(true)),
        ]);
        parts.toml(&mut self.toml, &name, &name, self.screen);
        self.scratch = parts;
        self.parents.push((Rc::clone(&name), Rc::clone(parent)));
        self.take_name(name);
    }

    /// A node placed by its insets in what it is in (or in the frame).
    fn anchored(&mut self, base: &mut Parts, style: &Style, in_frame: bool, name: &str) {
        if in_frame && !style.absolute {
            self.faults.push(Fault::new(0, "E0493", format!("`{name}` is a screen's outer element: give it `absolute` and where it goes on the frame, `absolute inset-0` to fill it or `absolute top-2 left-2` for a corner")));
            return;
        }
        if style.left.is_some() && style.right.is_some() && style.left != style.right && !style.half_x.0 {
            self.faults.push(Fault::new(0, "E0494", format!("`{name}`: a node stretched between `left-N` and `right-N` keeps the same inset at both ends here; give them one number")));
        }
        anchor(style, |field, value| set(base, "Anchor", field, value));
    }

    /// The stack or grid a node lays its children out with.
    fn layout(&mut self, base: &mut Parts, spec: &Spec, dir: &'static str) {
        let style = &spec.style;
        let [left, right, top, bottom] = style.pad;
        if let Some(columns) = style.grid {
            let Some(row) = style.rows else {
                self.faults.push(Fault::new(
                    0,
                    "E0494",
                    "a `grid` here says its rows' height: `auto-rows-[20]`",
                ));
                return;
            };
            set(base, "Grid", "columns", Field::Whole(i64::from(columns)));
            set(base, "Grid", "row", Field::Num(row));
            if let Some(gap) = style.gap {
                set(base, "Grid", "gap", Field::Num(gap));
            }
            let pads: Vec<f64> = style.pad.iter().flatten().copied().collect();
            if let Some(first) = pads.first() {
                if pads.len() != 4 || pads.iter().any(|p| p != first) {
                    self.faults.push(Fault::new(
                        0,
                        "E0494",
                        "a grid's padding is one number on all sides: `p-N`",
                    ));
                }
                set(base, "Grid", "pad", Field::Num(*first));
            }
            return;
        }
        set(base, "Stack", "dir", Field::Word(dir));
        if let Some(gap) = style.gap {
            set(base, "Stack", "gap", Field::Num(gap));
        }
        let pads = [left, right, top, bottom];
        if pads.iter().all(|p| p.is_some() && *p == left) {
            set(base, "Stack", "pad", Field::Num(left.unwrap_or(0.0)));
        } else {
            for (field, value) in ["pad_left", "pad_right", "pad_top", "pad_bottom"].into_iter().zip(pads) {
                set(base, "Stack", field, Field::Num(value.unwrap_or(0.0)));
            }
        }
        match style.items {
            Some(Some(align)) => {
                // Up the frame is up in the engine: a row's `items-start` is its top.
                let align = if dir == "right" || dir == "left" { 1.0 - align } else { align };
                set(base, "Stack", "align", Field::Num(align));
            }
            _ => set(base, "Stack", "stretch", Field::Truth(true)),
        }
    }
}

/// Where an `absolute` node's insets put it: each field of its `Anchor`, in order.
pub(crate) fn anchor(style: &Style, mut each: impl FnMut(&'static str, Field)) {
    let (mut x, mut dx, mut stretch_x) = (0.0, 0.0, false);
    if style.half_x.0 {
        x = 0.5;
    } else if style.inset_x || (style.left.is_some() && style.right.is_some()) {
        stretch_x = true;
        dx = style.left.unwrap_or(0.0);
    } else if let Some(right) = style.right {
        (x, dx) = (1.0, -right);
    } else if let Some(left) = style.left {
        dx = left;
    }
    let (mut y, mut dy, mut stretch_y) = (1.0, 0.0, false);
    if style.half_y.0 {
        y = 0.5;
    } else if style.inset_y || (style.top.is_some() && style.bottom.is_some()) {
        stretch_y = true;
        dy = style.top.unwrap_or(0.0);
    } else if let Some(bottom) = style.bottom {
        (y, dy) = (0.0, bottom);
    } else if let Some(top) = style.top {
        dy = -top;
    }
    stretch_x |= style.w == Some(Size::Full);
    stretch_y |= style.h == Some(Size::Full);
    let (tx, ty) = offsets(style);
    each("x", Field::Num(x));
    each("y", Field::Num(y));
    each("dx", Field::Num(dx + tx));
    each("dy", Field::Num(dy + ty));
    if stretch_x {
        each("stretch_x", Field::Truth(true));
    }
    if stretch_y {
        each("stretch_y", Field::Truth(true));
    }
}

/// What `translate-*` adds to a placed node's `Anchor.dx` and `dy` (up is up here).
pub(crate) fn offsets(style: &Style) -> (f64, f64) {
    (style.translate.0, -style.translate.1)
}

/// Whether a node lays its children out in a stack, and which way: when any child is in
/// the flow, or it pads what it holds.
fn flows(spec: &Spec, children: &[Template], templates: &Templates) -> Option<&'static str> {
    if spec.leaf {
        return None;
    }
    let style = &spec.style;
    let in_flow = children.iter().any(|child| !absolute(child, templates));
    let padded = style.pad.iter().any(Option::is_some);
    if !(in_flow || padded || style.flow.is_some() || style.grid.is_some()) {
        return None;
    }
    if style.grid.is_some() {
        return Some("grid");
    }
    Some(style.flow.unwrap_or(if spec.across { "right" } else { "down" }))
}

fn absolute(template: &Template, templates: &Templates) -> bool {
    match template {
        Template::Element { spec, .. } => spec.style.absolute,
        Template::Call { component, .. } => templates
            .get(component.as_str())
            .is_some_and(|roots| roots.iter().all(|root| absolute(root, templates))),
        Template::Rows { row, .. } => absolute(row, templates),
    }
}

/// Where `justify-*` puts the room left: before the first, between each, after the last.
fn justify_spacers(spec: &Spec, children: &[Template], flow: Option<&str>) -> (bool, bool, bool) {
    let Some(justify) = spec.style.justify else { return (false, false, false) };
    if flow.is_none() || flow == Some("grid") || children.is_empty() {
        return (false, false, false);
    }
    let grows =
        children.iter().any(|child| matches!(child, Template::Element { spec, .. } if spec.style.grow));
    if grows {
        return (false, false, false);
    }
    match justify {
        "center" => (true, false, true),
        "end" => (true, false, false),
        "between" => (false, true, false),
        "evenly" => (true, true, true),
        _ => (false, false, false),
    }
}

/// The layer of what an entity draws (`Rect`, `Text`, `Sprite`), its text `text_above`
/// over the rest, set last among each one's fields.
fn layered(parts: &mut Parts, layer: i64, text_above: i64) {
    for component in ["Rect", "Text", "Sprite"] {
        if parts.has(component) {
            let at = if component == "Text" { layer + text_above } else { layer };
            parts.set_last(component, "layer", Field::Whole(at));
        }
    }
}

/// The parts of an element's own entity and those it makes, from its tag and style.
/// `text` is its words when they never change.
pub(crate) fn spec(tag: &str, style: &Style, text: Option<&str>, attrs: &Attrs) -> Result<Spec, String> {
    let mut own = Parts::default();
    let mut made = Vec::new();
    let units = |size: Option<Size>| match size {
        Some(Size::Units(n)) => Some(n),
        _ => None,
    };
    if let Some(w) = units(style.w) {
        set(&mut own, "Node", "w", Field::Num(w));
    }
    if let Some(h) = units(style.h) {
        set(&mut own, "Node", "h", Field::Num(h));
    }
    if let Some(w) = style.min_w {
        set(&mut own, "Node", "min_w", Field::Num(w));
    }
    if let Some(h) = style.min_h {
        set(&mut own, "Node", "min_h", Field::Num(h));
    }
    if style.hidden || attrs.hidden {
        set(&mut own, "Node", "shown", Field::Truth(false));
    }
    if let Some(alpha) = style.opacity {
        set(&mut own, "Opacity", "alpha", Field::Num(alpha));
    }
    // CSS turns clockwise, the engine anticlockwise.
    if let Some(degrees) = style.rotate {
        set(&mut own, "Node", "turn", Field::Num(-degrees));
    }
    if let Some(axis) = style.scroll {
        if units(style.w).is_none()
            && units(style.h).is_none()
            && style.w != Some(Size::Full)
            && style.h != Some(Size::Full)
        {
            return Err("a view that scrolls or clips needs its size: `h-[70]`, `w-[150]`".into());
        }
        // `overflow-hidden`: a view with nothing to scroll clips.
        set(&mut own, "Scroll", "axis", Field::Word(if axis == "none" { "y" } else { axis }));
    }
    let leaf = matches!(tag, "span" | "p" | "h1" | "h2" | "h3") || (tag == "label" && attrs.only_text);
    // A gradient starts at `from-`, which is the box's colour.
    let mut style = style.clone();
    if let (Some(_), Some((from, alpha))) = (style.gradient, style.from) {
        style.bg = Some(from);
        style.bg_alpha = (alpha < 1.0).then_some(alpha);
        style.transparent = false;
    }
    let style = &style;
    let words = matches!(tag, "button" | "select") || leaf;
    // A colour: on the node itself, or with how much it covers on a node of its own.
    if let (Some(bg), false) = (style.bg, style.transparent) {
        match style.bg_alpha {
            // The fill alone is see-through: what the box holds, its border and its
            // shadow are not faded (`Rect.alpha`).
            Some(alpha) if style.gradient.is_none() => {
                set(&mut own, "Rect", "color", Field::Colour(bg));
                set(&mut own, "Rect", "alpha", Field::Num(alpha));
            }
            Some(alpha) if !leaf => made.push(Made {
                suffix: "-bg",
                inside: true,
                above: 0,
                parts: Parts(vec![
                    ("Node", "order", Field::Whole(0)),
                    ("Node", "pointer", Field::Truth(false)),
                    ("Anchor", "stretch_x", Field::Truth(true)),
                    ("Anchor", "stretch_y", Field::Truth(true)),
                    ("Rect", "color", Field::Colour(bg)),
                    ("Opacity", "alpha", Field::Num(alpha)),
                ]),
            }),
            Some(_) => return Err("a colour with `/N` is taken on a box, not on a text element".into()),
            None => set(&mut own, "Rect", "color", Field::Colour(bg)),
        }
    }
    let mut label = "";
    if words {
        let padded = style.pad.iter().any(Option::is_some);
        let sized = units(style.w).is_some() || style.grow || style.w == Some(Size::Full);
        let aligned = style.align.is_some_and(|a| a != 0.5) && sized;
        let text_parts = text_parts(style, text);
        if (tag == "button" && padded) || (leaf && aligned) {
            // The words in a node of their own: padded in a button, or put to one side.
            let mut parts = text_parts;
            set(&mut parts, "Node", "order", Field::Whole(1));
            if aligned {
                // The words stand to one side of the box: a stack of one, aligned across,
                // so the box is as tall as they are.
                set(&mut own, "Stack", "dir", Field::Word("down"));
                set(&mut own, "Stack", "align", Field::Num(style.align.unwrap_or(0.5)));
            }
            made.push(Made { suffix: "-label", inside: true, above: 1, parts });
            label = "{self}-label";
        } else {
            for (component, field, value) in text_parts.0 {
                set(&mut own, component, field, value);
            }
        }
        // A text with a width wraps to it, as words do in a browser's block.
        if !style.truncate && leaf {
            if let Some(w) = units(style.w) {
                let at =
                    if label.is_empty() { &mut own } else { &mut made.last_mut().expect("the label").parts };
                set(at, "Wrap", "w", Field::Num(w));
                // Its lines stand as its `text-*` says, as a paragraph's do.
                if let Some(align) = style.align {
                    set(at, "Text", "align", Field::Num(align));
                }
            }
        }
        if style.truncate {
            let Some(w) = units(style.w) else {
                return Err("`truncate` cuts the words to the element's width: give it `w-N`".into());
            };
            let at = if label.is_empty() { &mut own } else { &mut made.last_mut().expect("the label").parts };
            set(at, "Wrap", "w", Field::Num(w - style.pad[0].unwrap_or(0.0) - style.pad[1].unwrap_or(0.0)));
            set(at, "Wrap", "ellipsis", Field::Truth(true));
        }
    }
    // How the box is drawn beyond its colour, on what holds its `Rect`.
    let drawn = |parts: &Parts| tag == "img" || parts.has("Rect");
    let target = if drawn(&own) {
        Some(&mut own)
    } else {
        made.iter_mut().find(|m| m.suffix == "-bg").map(|m| &mut m.parts)
    };
    if let Some(parts) = target {
        dressed(parts, style);
    } else if style.corners.is_some()
        || style.border.is_some()
        || style.box_shadow.is_some()
        || style.gradient.is_some()
        || style.ring.iter().any(Option::is_some)
        || style.glass.is_some()
        || style.light.is_some()
    {
        return Err("rounded corners, a border, a shadow, a ring, a gradient or glass are drawn on a box's colour or picture: give it `bg-C` (`bg-black/40` for dark glass)".into());
    }
    let accent = style.accent.unwrap_or(0xffffff);
    let fill = |h: Option<f64>| Made {
        suffix: "-fill",
        inside: true,
        above: 1,
        parts: Parts(vec![
            ("Node", "h", Field::Num(h.unwrap_or(1.0))),
            ("Anchor", "x", Field::Num(0.0)),
            ("Rect", "color", Field::Colour(accent)),
        ]),
    };
    match tag {
        "button" => {
            set(&mut own, "Button", "event", Field::Word("{self}"));
            if attrs.disabled {
                set(&mut own, "Node", "locked", Field::Truth(true));
            }
        }
        "range" => {
            let h = units(style.h).ok_or("a range input needs its height, `h-N`")?;
            set(&mut own, "Slider", "event", Field::Word("{self}"));
            set(&mut own, "Slider", "fill", Field::Word("{self}-fill"));
            set(&mut own, "Slider", "min", Field::Num(attrs.min));
            set(&mut own, "Slider", "max", Field::Num(attrs.max));
            set(&mut own, "Slider", "step", Field::Num(attrs.step));
            made.push(fill(Some(h)));
        }
        "progress" => {
            let h = units(style.h).ok_or("a progress bar needs its height, `h-N`")?;
            set(&mut own, "Bar", "fill", Field::Word("{self}-fill"));
            set(&mut own, "Bar", "max", Field::Num(attrs.max));
            made.push(fill(Some(h)));
        }
        "checkbox" => {
            let (w, h) = (
                units(style.w).ok_or("a checkbox needs `w-N`")?,
                units(style.h).ok_or("a checkbox needs `h-N`")?,
            );
            set(&mut own, "Toggle", "event", Field::Word("{self}"));
            set(&mut own, "Toggle", "mark", Field::Word("{self}-mark"));
            made.push(Made {
                suffix: "-mark",
                inside: true,
                above: 1,
                // (No `Anchor` field: the mark takes the default, in the middle.)
                parts: Parts(vec![
                    ("Node", "w", Field::Num((w * 0.6).max(1.0))),
                    ("Node", "h", Field::Num((h * 0.6).max(1.0))),
                    ("Rect", "color", Field::Colour(accent)),
                ]),
            });
        }
        "select" => {
            set(&mut own, "Choice", "event", Field::Word("{self}"));
            set(&mut own, "Choice", "options", Field::Text(attrs.options.join("|").into()));
        }
        "img" => {
            set(&mut own, "Sprite", "image", Field::Text(attrs.src.as_str().into()));
            if style.cover {
                set(&mut own, "Sprite", "cover", Field::Truth(true));
            }
            if style.add {
                set(&mut own, "Blend", "add", Field::Num(1.0));
            }
        }
        "div" if attrs.modal => set(&mut own, "Node", "modal", Field::Truth(true)),
        "dialog" => {
            set(&mut own, "Node", "modal", Field::Truth(true));
            if attrs.cancel {
                set(&mut own, "Node", "back", Field::Word("{self}.back"));
            }
            if let Some((colour, alpha)) = style.backdrop {
                made.push(Made {
                    suffix: "-backdrop",
                    inside: false,
                    above: -1,
                    parts: Parts(vec![
                        ("Node", "pointer", Field::Truth(false)),
                        ("Anchor", "stretch_x", Field::Truth(true)),
                        ("Anchor", "stretch_y", Field::Truth(true)),
                        ("Anchor", "bleed", Field::Truth(true)),
                        ("Rect", "color", Field::Colour(colour)),
                        ("Opacity", "alpha", Field::Num(alpha)),
                    ]),
                });
            }
        }
        _ => {}
    }
    for (direction, target) in &attrs.nav {
        set(&mut own, "Node", direction, Field::Text(format!("{{screen}}-{target}").into()));
    }
    // A control's colours as it is used.
    let control = matches!(tag, "button" | "range" | "checkbox" | "select");
    let (bg, text_states) = (style.bg_states, style.text_states);
    let rings = style.ring[1..].iter().any(Option::is_some);
    if control && (bg != Default::default() || text_states != Default::default() || rings) {
        let normal = style.bg.map_or(-1, i64::from);
        let text_normal = style.text.map_or(-1, i64::from);
        let look = &mut own.0;
        look.extend([("Look", "normal", Field::Whole(normal)), ("Look", "text", Field::Whole(text_normal))]);
        for (field, value) in [("focus", bg.focus), ("pressed", bg.pressed), ("off", bg.off)] {
            look.push(("Look", field, Field::Whole(value.map_or(-1, i64::from))));
        }
        for (field, value) in [
            ("text_focus", text_states.focus),
            ("text_pressed", text_states.pressed),
            ("text_off", text_states.off),
        ] {
            look.push(("Look", field, Field::Whole(value.map_or(-1, i64::from))));
        }
        if !label.is_empty() {
            look.push(("Look", "label", Field::Word(label)));
        }
        for (field, width) in ["ring", "ring_focus", "ring_pressed", "ring_off"].into_iter().zip(style.ring) {
            look.push(("Look", field, Field::Num(width.unwrap_or(-1.0))));
        }
    } else if !control && (bg != Default::default() || text_states != Default::default()) {
        return Err(
            "`focus:`, `active:` and `disabled:` colour a control: a `button`, an `input` or a `select`"
                .into(),
        );
    }
    made.insert(0, Made { suffix: "", inside: true, above: 0, parts: own });
    Ok(Spec { made, style: style.clone(), across: tag == "label", leaf, focus: attrs.focus })
}

/// A box's corners, border, shadow, ring and gradient, from its classes.
fn dressed(parts: &mut Parts, style: &Style) {
    if let Some([r, tl, tr, br, bl]) = style.corners {
        for (field, value) in [("r", r), ("tl", tl), ("tr", tr), ("br", br), ("bl", bl)] {
            set(parts, "Corners", field, Field::Num(value));
        }
    }
    if let Some((width, colour, alpha)) = style.border {
        set(parts, "Border", "width", Field::Num(width));
        set(parts, "Border", "color", Field::Colour(colour));
        set(parts, "Border", "alpha", Field::Num(alpha));
    }
    let ringed = style.ring.iter().any(Option::is_some);
    if style.box_shadow.is_some() || ringed {
        let (alpha, down, blur, inset) = style.box_shadow.unwrap_or((0.0, 0.0, 0.0, false));
        let (colour, strength) = style.shadow_colour.unwrap_or((0, 1.0));
        set(parts, "Halo", "color", Field::Colour(colour));
        set(parts, "Halo", "alpha", Field::Num(alpha * strength));
        set(parts, "Halo", "x", Field::Num(0.0));
        set(parts, "Halo", "y", Field::Num(-down));
        set(parts, "Halo", "blur", Field::Num(blur));
        set(parts, "Halo", "inset", Field::Truth(inset));
        let (ring_colour, ring_alpha) = style.ring_colour.unwrap_or((0xffffff, 1.0));
        set(parts, "Halo", "ring_width", Field::Num(style.ring[0].unwrap_or(0.0)));
        set(parts, "Halo", "ring_color", Field::Colour(ring_colour));
        set(parts, "Halo", "ring_alpha", Field::Num(ring_alpha));
    }
    if let Some(angle) = style.gradient {
        let from = style.from.map_or(1.0, |(_, alpha)| alpha);
        let (to, alpha) = style.to.unwrap_or((style.bg.unwrap_or(0), from));
        set(parts, "Gradient", "to", Field::Colour(to));
        set(parts, "Gradient", "alpha", Field::Num(if from > 0.0 { (alpha / from).min(1.0) } else { 1.0 }));
        set(parts, "Gradient", "via", Field::Whole(style.via.map_or(-1, i64::from)));
        set(parts, "Gradient", "angle", Field::Num(angle));
        if let Some((x, y)) = style.radial {
            set(parts, "Gradient", "radial", Field::Truth(true));
            set(parts, "Gradient", "x", Field::Num(x));
            set(parts, "Gradient", "y", Field::Num(y));
        }
    }
    if let Some((blur, saturate)) = style.glass {
        set(parts, "Backdrop", "blur", Field::Num(blur));
        set(parts, "Backdrop", "saturate", Field::Num(saturate));
    }
    if let Some(light) = style.light {
        if style.border.is_none() {
            set(parts, "Border", "width", Field::Num(0.0));
        }
        set(parts, "Border", "light", Field::Num(light));
    }
}

/// A text's parts: its words, colour, size and style.
fn text_parts(style: &Style, text: Option<&str>) -> Parts {
    let mut parts = Parts::default();
    set(&mut parts, "Text", "text", Field::Text(text.unwrap_or("").into()));
    set(&mut parts, "Text", "color", Field::Colour(style.text.unwrap_or(0xffffff)));
    if let Some(size) = style.size {
        set(&mut parts, "Text", "size", Field::Whole(i64::from(size)));
    }
    if let Some(font) = &style.font {
        set(&mut parts, "Font", "style", Field::Text(Rc::clone(font)));
    }
    // A shadow under the words, soft in a style with a field: readable on sky and shade.
    if let Some((blur, down)) = style.shadow.filter(|(blur, down)| *blur > 0.0 || *down > 0.0) {
        set(&mut parts, "Shadow", "color", Field::Colour(0));
        set(&mut parts, "Shadow", "x", Field::Num(0.0));
        set(&mut parts, "Shadow", "y", Field::Num(-down));
        set(&mut parts, "Shadow", "blur", Field::Num(blur));
    }
    parts
}

/// The attributes the scene form needs, read where they never change.
#[derive(Clone, Debug, Default)]
pub(crate) struct Attrs {
    pub(crate) hidden: bool,
    /// `aria-modal="true"`: while shown, only what is in it can be used.
    pub(crate) modal: bool,
    pub(crate) focus: bool,
    pub(crate) disabled: bool,
    pub(crate) only_text: bool,
    pub(crate) cancel: bool,
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) step: f64,
    pub(crate) options: Vec<String>,
    pub(crate) src: String,
    pub(crate) nav: Vec<(&'static str, String)>,
}

/// The nodes of a template a list hides when a row of it is not there, by their names
/// under the row: an element by its own, a component by its roots under the call's name.
fn roots_of(template: &Template, templates: &Templates, out: &mut Vec<String>, under: &str) {
    match template {
        Template::Element { local, .. } if !local.starts_with('#') => out.push(format!("{under}{local}")),
        Template::Call { local, component } => {
            for root in templates.get(component.as_str()).into_iter().flat_map(|roots| roots.iter()) {
                roots_of(root, templates, out, &format!("{under}{local}-"));
            }
        }
        _ => {}
    }
}

/// The root nodes a row made by a call of `component` under `local` has at its top.
pub(crate) fn rows_of(component: &str, local: &str, templates: &Templates) -> Vec<String> {
    let mut roots = Vec::new();
    for root in templates.get(component).into_iter().flat_map(|roots| roots.iter()) {
        roots_of(root, templates, &mut roots, &format!("{local}-"));
    }
    roots
}
