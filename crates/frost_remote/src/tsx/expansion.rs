//! What a call of a component expanded to, kept for the next compile (`nodes.rs`).

use std::collections::BTreeMap;
use std::rc::Rc;

use super::lowered::Component;
use super::nodes::{Template, Templates};

/// What a call of a component was expanded to, kept with the component by the call's
/// prefix for a compile that calls it again where it was called (the same parent, layout, depth, stacking and
/// order) while it and every component it calls, however deep, are as they were: it is
/// placed again as it was, with no node laid out or written.
#[derive(Debug)]
pub(crate) struct Expansion {
    pub(super) parent: Option<Rc<str>>,
    pub(super) flow: Option<&'static str>,
    pub(super) depth: i64,
    pub(super) z: i64,
    pub(super) order: i64,
    /// Each component it calls, however deep, as it was.
    pub(super) calls: Vec<Rc<Component>>,
    /// The compile that last placed it.
    pub(super) used: std::cell::Cell<u64>,
    pub(super) toml: Box<str>,
    pub(super) parents: Vec<(Rc<str>, Rc<str>)>,
    pub(super) roots: Vec<Rc<str>>,
    pub(super) focus: Vec<Rc<str>>,
    pub(super) dialogs: Vec<Rc<str>>,
    pub(super) controls: Vec<Rc<str>>,
    pub(super) taken: Vec<Rc<str>>,
    /// How far it moved the order of what it is in.
    pub(super) moved: i64,
}

impl Expansion {
    /// Kept only for the expansions placed by compile `compile`.
    pub(crate) fn used_by(&self, compile: u64) -> bool {
        self.used.get() == compile
    }
}

/// Each component `templates` call, however deep, once, as it is now.
pub(super) fn calls_of(
    templates: &[Template],
    all: &Templates,
    components: &BTreeMap<&str, &Rc<Component>>,
    calls: &mut Vec<Rc<Component>>,
) {
    for template in templates {
        match template {
            Template::Call { component, .. } => {
                if let Some(&called) = components.get(component.as_str()) {
                    if !calls.iter().any(|c| Rc::ptr_eq(c, called)) {
                        calls.push(Rc::clone(called));
                        if let Some(&inner) = all.get(component.as_str()) {
                            calls_of(inner, all, components, calls);
                        }
                    }
                }
            }
            Template::Rows { row, .. } => calls_of(std::slice::from_ref(row), all, components, calls),
            Template::Element { children, .. } => calls_of(children, all, components, calls),
        }
    }
}
