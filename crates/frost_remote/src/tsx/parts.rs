//! An entity's components and their fields as the scene form writes them: one flat list,
//! written a component at a time.

use std::fmt::Write as _;
use std::rc::Rc;

/// A field's value in the scene form.
#[derive(Clone, Debug)]
pub(crate) enum Field {
    Num(f64),
    Whole(i64),
    Colour(i32),
    Text(Rc<str>),
    /// Text the compiler writes itself.
    Word(&'static str),
    Truth(bool),
}

impl PartialEq for Field {
    fn eq(&self, other: &Field) -> bool {
        match (self, other) {
            (Field::Num(a), Field::Num(b)) => a == b,
            (Field::Whole(a), Field::Whole(b)) => a == b,
            (Field::Colour(a), Field::Colour(b)) => a == b,
            (Field::Truth(a), Field::Truth(b)) => a == b,
            (a, b) => matches!((a.text(), b.text()), (Some(a), Some(b)) if a == b),
        }
    }
}

impl Field {
    /// Its text, when it is text.
    pub(crate) fn text(&self) -> Option<&str> {
        match self {
            Field::Text(s) => Some(s),
            Field::Word(s) => Some(s),
            _ => None,
        }
    }

    /// The value as the scene form writes it, at the end of `out`, with the node's name
    /// and the screen's in every `{self}` and `{screen}`.
    fn toml(&self, out: &mut String, name: &str, screen: &str) {
        match self {
            Field::Num(n) => super::exprs::number_into(out, *n),
            Field::Whole(n) => drop(write!(out, "{n}")),
            Field::Colour(c) => drop(write!(out, "0x{c:06x}")),
            Field::Text(_) | Field::Word(_) => {
                let text = self.text().unwrap_or_default();
                if text.contains('{') {
                    let text = text.replace("{self}", name).replace("{screen}", screen);
                    super::exprs::quoted_into(out, &text);
                } else {
                    super::exprs::quoted_into(out, text);
                }
            }
            Field::Truth(b) => drop(write!(out, "{b}")),
        }
    }
}

/// An entity's components and their fields as the scene form writes them: one flat list,
/// grouped as it is made, each component's fields together in the order set and the
/// components in the order each was first set (`set`, `add`; a list written out whole
/// keeps that order itself). A component with no field yet stands as one field named "".
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Parts(pub(crate) Vec<(&'static str, &'static str, Field)>);

impl Parts {
    /// A component with no field yet.
    pub(crate) fn add(&mut self, component: &'static str) {
        let at = self.end_of(component);
        self.0.insert(at, (component, "", Field::Truth(false)));
    }

    pub(crate) fn has(&self, component: &str) -> bool {
        self.0.iter().any(|(c, _, _)| same(c, component))
    }

    pub(crate) fn get(&self, component: &str, field: &str) -> Option<&Field> {
        self.0.iter().find(|(c, f, _)| same(c, component) && same(f, field)).map(|(_, _, v)| v)
    }

    /// Every field (none for a component that has none), grouped by component.
    pub(crate) fn fields(&self) -> impl Iterator<Item = (&'static str, &'static str, &Field)> {
        self.0.iter().filter(|(_, f, _)| !f.is_empty()).map(|(c, f, v)| (*c, *f, v))
    }

    /// Each component, in the order it was first set.
    pub(crate) fn components(&self) -> impl Iterator<Item = &'static str> + '_ {
        let all = &self.0;
        all.iter()
            .enumerate()
            .filter(|(at, (c, _, _))| *at == 0 || !same(all[at - 1].0, c))
            .map(|(_, (c, _, _))| *c)
    }

    /// A component's fields, in the order set.
    pub(crate) fn of<'p>(
        &'p self,
        component: &'p str,
    ) -> impl Iterator<Item = (&'static str, &'p Field)> + 'p {
        self.0.iter().filter(move |(c, f, _)| same(c, component) && !f.is_empty()).map(|(_, f, v)| (*f, v))
    }

    /// Where a field of `component` set now goes: after its component's last, or at the end.
    fn end_of(&self, component: &str) -> usize {
        self.0.iter().rposition(|(c, _, _)| same(c, component)).map_or(self.0.len(), |at| at + 1)
    }

    /// `field` set last among its component's (`layer`, after whatever was set).
    pub(crate) fn set_last(&mut self, component: &'static str, field: &'static str, value: Field) {
        if let Some(at) = self.0.iter().position(|(c, f, _)| same(c, component) && same(f, field)) {
            self.0.remove(at);
        }
        let at = self.end_of(component);
        self.0.insert(at, (component, field, value));
    }

    /// The entity as the scene form writes it, under `[header]`, `{self}` being `name`:
    /// one walk of the list, a component at each change of component.
    pub(crate) fn toml(&self, out: &mut String, header: &str, name: &str, screen: &str) {
        debug_assert!(
            self.components().enumerate().all(|(at, c)| !self.components().take(at).any(|o| same(o, c))),
            "parts grouped by component: {self:?}"
        );
        out.push_str("\n[");
        out.push_str(header);
        out.push_str("]\n");
        let mut open: Option<(&str, bool)> = None;
        for (component, field, value) in &self.0 {
            let any = match open {
                Some((c, any)) if same(c, component) => any,
                _ => {
                    if let Some((_, any)) = open {
                        out.push_str(if any { " }\n" } else { "}\n" });
                    }
                    out.push_str(component);
                    out.push_str(" = {");
                    false
                }
            };
            open = Some((component, any || !field.is_empty()));
            if field.is_empty() {
                continue;
            }
            out.push_str(if any { ", " } else { " " });
            out.push_str(field);
            out.push_str(" = ");
            value.toml(out, name, screen);
        }
        if let Some((_, any)) = open {
            out.push_str(if any { " }\n" } else { "}\n" });
        }
    }
}

/// Two of the compiler's words the same: most often the very same text.
fn same(a: &str, b: &str) -> bool {
    std::ptr::eq(a, b) || a == b
}

pub(crate) fn set(parts: &mut Parts, component: &'static str, field: &'static str, value: Field) {
    match parts.0.iter_mut().find(|(c, f, _)| same(c, component) && same(f, field)) {
        Some((_, _, old)) => *old = value,
        None => {
            let at = parts.end_of(component);
            parts.0.insert(at, (component, field, value));
        }
    }
}
