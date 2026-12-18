//! A component's hooks (`useState`, `useField`, `useEvent`, `useEffect`...), lowered at
//! its top as `shape.rs` lowers the rest of it.

use std::collections::HashMap;

use frost_ui::screens::form::Lib;

use super::exprs::{mangle, refused, Bound};
use super::lowered::{func, id, lib, name as named, num, text, Ls, L};
use super::shape::Def;
use super::tree::*;
use super::{did_you_mean, Fault, Ty};

impl Def<'_> {
    pub(crate) fn hook(
        &mut self,
        hook: &'static str,
        args: &[Expr],
        at: At,
        pattern: Option<&Pattern>,
        ty: Option<&Ty>,
        out: &mut Vec<Ls>,
    ) -> Result<(), Fault> {
        self.lower.hook += 1;
        let slot = num(self.lower.hook as f64);
        fn names<'p>(pattern: Option<&Pattern<'p>>) -> Vec<&'p str> {
            match pattern {
                Some(Pattern::List(names)) => names.clone(),
                Some(Pattern::Name(name)) => vec![*name],
                _ => Vec::new(),
            }
        }
        match hook {
            "useState" => {
                let Some(Pattern::List(names)) = pattern else {
                    return Err(refused(
                        at,
                        "`useState` gives a pair: `const [count, setCount] = useState(0)`",
                    ));
                };
                let (init, init_ty) = match args.first() {
                    Some(arg) => self.lower.expr(arg)?,
                    None => return Err(refused(at, "`useState` takes what it starts as: `useState(0)`")),
                };
                let state_ty = match (ty, &init_ty) {
                    (Some(Ty::List(item)), _) | (None, Ty::List(item)) if **item == Ty::Any => {
                        ty.cloned().unwrap_or(init_ty.clone())
                    }
                    _ => init_ty.clone(),
                };
                let state = lib(Lib::State, vec![named("s"), slot.clone(), init]);
                let (value, setter) = (names.first(), names.get(1));
                let (value, setter) = (value.filter(|n| !n.is_empty()), setter.filter(|n| !n.is_empty()));
                if let Some(value) = value {
                    out.push(Ls::Local(mangle(value), state.clone()));
                    self.lower.bind(value, Bound::Value(L::Slot(mangle(value)), state_ty.clone()));
                }
                if let Some(setter) = setter {
                    out.push(Ls::Local(mangle(setter), lib(Lib::Setter, vec![named("s"), slot])));
                    self.lower.bind(setter, Bound::Setter(mangle(setter), state_ty));
                }
                if value.is_none() && setter.is_none() {
                    out.push(Ls::Do(state));
                }
                Ok(())
            }
            "useField" => {
                let [thing, field] = args else {
                    return Err(refused(at, "`useField(\"hero\", Health.value)`: a thing's name and a field of a component imported from `frost/components`"));
                };
                let (thing, _) = self.lower.expr(thing)?;
                let (component, field_name, field_ty) = self.field(field)?;
                let names = names(pattern);
                if !matches!(pattern, Some(Pattern::List(_))) {
                    return Err(refused(at, "`useField` gives a pair, as `useState` does: `const [hp, setHp] = useField(\"hero\", Health.value)`, or `const [hp] = ...` to only read"));
                }
                let read = |f: Lib| lib(f, vec![thing.clone(), text(&component), text(&field_name)]);
                if let Some(value) = names.first().filter(|n| !n.is_empty()) {
                    out.push(Ls::Local(mangle(value), read(Lib::Get)));
                    self.lower.bind(value, Bound::Value(L::Slot(mangle(value)), field_ty.clone()));
                }
                if let Some(setter) = names.get(1).filter(|n| !n.is_empty()) {
                    out.push(Ls::Local(mangle(setter), read(Lib::Writer)));
                    self.lower.bind(setter, Bound::Setter(mangle(setter), field_ty));
                }
                Ok(())
            }
            "useEvent" | "usePress" => {
                let [name, handler] = args else {
                    return Err(refused(at, format!("`{hook}(\"name\", e => ...)`: a name and a function")));
                };
                let Kind::Text(event) = &name.kind else {
                    return Err(refused(name.at, format!("`{hook}` takes the name written in quotes")));
                };
                if hook == "usePress" && !self.lower.game.actions.iter().any(|a| a == event) {
                    let actions = &self.lower.game.actions;
                    return Err(Fault::new(
                        name.at,
                        "E0497",
                        format!(
                            "the game has no input action `{event}`: list it under `[input] actions`.{}",
                            did_you_mean(event, actions.iter().map(String::as_str))
                        ),
                    ));
                }
                let value_ty = ty.cloned().unwrap_or(Ty::Number);
                let function = match &handler.kind {
                    Kind::Arrow(params, body) => {
                        self.lower.function(params, body, &[Bound::Event(id(""), value_ty)])?
                    }
                    Kind::Name(_) => self.lower.expr(handler)?.0,
                    _ => return Err(refused(handler.at, "a handler is a function: `e => ...`")),
                };
                let f = if hook == "usePress" { Lib::Press } else { Lib::On };
                out.push(Ls::Do(lib(f, vec![text(event), function])));
                Ok(())
            }
            "useKeys" | "useActions" | "useFocused" | "useFrame" => {
                let Some(Pattern::Name(name)) = pattern else {
                    return Err(refused(at, format!("`const value = {hook}(...)`")));
                };
                let (read, ty) = match hook {
                    "useKeys" => {
                        let Some(Expr { kind: Kind::Text(action), at: action_at }) = args.first() else {
                            return Err(refused(
                                at,
                                "`useKeys(\"fire\")` takes an action's name written in quotes",
                            ));
                        };
                        let actions = &self.lower.game.actions;
                        if !actions.iter().any(|known| known == action) {
                            return Err(Fault::new(
                                *action_at,
                                "E0497",
                                format!(
                                    "the game has no input action `{action}`.{}",
                                    did_you_mean(action, actions.iter().map(String::as_str))
                                ),
                            ));
                        }
                        (lib(Lib::Keys, vec![text(action)]), Ty::List(Box::new(Ty::Text)))
                    }
                    "useActions" => {
                        let names = self.lower.game.actions.iter().map(|a| text(a)).collect();
                        let row =
                            vec![("action".into(), Ty::Text), ("keys".into(), Ty::List(Box::new(Ty::Text)))];
                        (lib(Lib::Bindings, vec![L::List(names)]), Ty::List(Box::new(Ty::Object(row))))
                    }
                    "useFocused" => (lib(Lib::Focused, vec![text(&self.screen)]), Ty::Text),
                    _ => (
                        lib(Lib::Frame, vec![num(f64::from(self.lower.game.fit))]),
                        Ty::Object(vec![("width".into(), Ty::Number), ("height".into(), Ty::Number)]),
                    ),
                };
                self.lower.bind(name, Bound::Value(L::Slot(mangle(name)), ty));
                out.push(Ls::Local(mangle(name), read));
                Ok(())
            }
            "useAction" | "useTuning" => {
                let Some(Expr { kind: Kind::Text(name), at: name_at }) = args.first() else {
                    return Err(refused(at, format!("`{hook}` takes a name written in quotes")));
                };
                let (list, what, f) = if hook == "useAction" {
                    (&self.lower.game.actions, "input action", Lib::Action)
                } else {
                    (&self.lower.game.tuning, "tuning value", Lib::Tuning)
                };
                if !list.iter().any(|known| known == name) {
                    return Err(Fault::new(
                        *name_at,
                        "E0497",
                        format!(
                            "the game has no {what} `{name}`.{}",
                            did_you_mean(name, list.iter().map(String::as_str))
                        ),
                    ));
                }
                let Some(Pattern::Name(value)) = pattern else {
                    return Err(refused(at, format!("`const value = {hook}(\"{name}\")`")));
                };
                self.lower.bind(value, Bound::Value(L::Slot(mangle(value)), Ty::Number));
                out.push(Ls::Local(mangle(value), lib(f, vec![text(name)])));
                Ok(())
            }
            "useEffect" | "useMemo" => {
                let Some(Expr { kind: Kind::Arrow(params, body), .. }) = args.first() else {
                    return Err(refused(at, format!("`{hook}(() => ..., [deps])`")));
                };
                if !params.is_empty() {
                    return Err(refused(at, format!("`{hook}`'s function takes nothing")));
                }
                let deps = match args.get(1) {
                    None => L::Nil,
                    Some(deps) => self.lower.expr(deps)?.0,
                };
                if hook == "useMemo" {
                    let made = self.lower.function(params, body, &[])?;
                    let value = names(pattern)
                        .first()
                        .cloned()
                        .ok_or_else(|| refused(at, "`const value = useMemo(...)`"))?;
                    let memo_ty = match body {
                        Body::Expr(value) => self.lower.expr(value).map(|(_, t)| t).unwrap_or(Ty::Any),
                        Body::Block(_) => Ty::Any,
                    };
                    self.lower.bind(value, Bound::Value(L::Slot(mangle(value)), memo_ty));
                    out.push(Ls::Local(mangle(value), lib(Lib::Memo, vec![named("s"), slot, deps, made])));
                    return Ok(());
                }
                let made = self.effect(body)?;
                out.push(Ls::Do(lib(Lib::Effect, vec![named("s"), slot, deps, made])));
                Ok(())
            }
            other => Err(refused(at, format!("`{other}` is not taken here"))),
        }
    }

    /// An effect's function. A cleanup it returns may only clear timeouts: it becomes the
    /// list of timeouts to clear.
    fn effect(&mut self, body: &Body) -> Result<L, Fault> {
        let stmts = match body {
            Body::Block(stmts) => stmts.clone(),
            Body::Expr(value) => vec![Stmt::Expr((**value).clone())],
        };
        let mut lowered = Vec::new();
        self.lower.scopes.push(HashMap::new());
        let top = std::mem::replace(&mut self.lower.top, false);
        let result = stmts.iter().try_for_each(|stmt| self.cleanup_or(stmt, &mut lowered));
        self.lower.top = top;
        self.lower.scopes.pop();
        result?;
        Ok(func(Vec::new(), lowered))
    }

    fn cleanup_or(&mut self, stmt: &Stmt, out: &mut Vec<Ls>) -> Result<(), Fault> {
        match stmt {
            Stmt::Return(_, Some(Expr { kind: Kind::Arrow(params, body), at })) if params.is_empty() => {
                let stmts = match body {
                    Body::Block(stmts) => stmts.clone(),
                    Body::Expr(value) => vec![Stmt::Expr((**value).clone())],
                };
                let mut ids = Vec::new();
                for stmt in &stmts {
                    let Stmt::Expr(Expr { kind: Kind::Call(callee, args), .. }) = stmt else {
                        return Err(refused(
                            *at,
                            "a cleanup here only clears timeouts: `return () => clearTimeout(id)`",
                        ));
                    };
                    if !matches!(&callee.kind, Kind::Name(name) if *name == "clearTimeout") || args.len() != 1
                    {
                        return Err(refused(
                            *at,
                            "a cleanup here only clears timeouts: `return () => clearTimeout(id)`",
                        ));
                    }
                    ids.push(self.lower.expr(&args[0])?.0);
                }
                out.push(Ls::Return(Some(L::List(ids))));
                Ok(())
            }
            Stmt::If(test, then, other) => {
                let (test_l, ty) = self.lower.expr(test)?;
                self.lower.truth(test.at, &ty, "the test of `if`")?;
                let (mut lthen, mut lother) = (Vec::new(), Vec::new());
                then.iter().try_for_each(|s| self.cleanup_or(s, &mut lthen))?;
                other.iter().try_for_each(|s| self.cleanup_or(s, &mut lother))?;
                out.push(Ls::If(test_l, lthen, lother));
                Ok(())
            }
            stmt => {
                out.append(&mut self.lower.block(std::slice::from_ref(stmt))?);
                Ok(())
            }
        }
    }

    /// `Health.value`: the component, the field and its type.
    fn field(&mut self, e: &Expr) -> Result<(String, String, Ty), Fault> {
        let Kind::Member(object, field) = &e.kind else {
            return Err(refused(
                e.at,
                "a field is written `Health.value`, its component imported from `frost/components`",
            ));
        };
        let Kind::Name(part) = &object.kind else {
            return Err(refused(e.at, "a field is written `Health.value`"));
        };
        let Some(Bound::Part(component)) = self.lower.find(part).cloned() else {
            return Err(refused(
                object.at,
                format!("import `{part}` from `frost/components` to name its fields"),
            ));
        };
        let fields =
            &self.lower.game.components.iter().find(|(name, _)| *name == component).expect("imported").1;
        match fields.iter().find(|(name, _)| name == field) {
            Some((_, ty)) => Ok((component, field.to_string(), ty.clone())),
            None => Err(Fault::new(
                e.at,
                "E0497",
                format!(
                    "{component} has no field `{field}`.{}",
                    did_you_mean(field, fields.iter().map(|(n, _)| n.as_str()))
                ),
            )),
        }
    }
}
