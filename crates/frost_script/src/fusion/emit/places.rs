//! Names resolved to locals, kept fields, columns and places in the step's arena.
use super::layout::size_align;
use super::sure::{Of, Reach};
use super::*;
use crate::fusion::tree::Builtin;

/// Which of the three things with elements a value is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Gone {
    Array,
    Span,
    List,
}
pub(super) struct Columns {
    pub(super) rows: u32,
    /// By field: the local that holds its address, and what a row of it is.
    pub(super) fields: HashMap<String, (u32, Scalar)>,
    /// By field, for a list with a length of its own: the local that holds the length.
    pub(super) lengths: HashMap<String, u32>,
}

/// Where a value that can be written lives.
pub(super) enum Place {
    /// In locals, from this one on.
    Locals(u32, Type),
    /// In memory: the local that holds an address, how far from it, and the thing the
    /// place is of where the locals that find it say which (`sure.rs`).
    Memory(u32, u32, Type, Option<Reach>),
}

impl<'a> Writer<'a> {
    pub(super) fn kind_of(&self, expr: &Expr) -> Result<Option<Type>, String> {
        Ok(Some(match expr {
            Expr::Const(of, _) => Type::Scalar(*of),
            // A `ref` local stands for what it points at.
            Expr::Local(name) => match &self.value(name)?.1 {
                Type::Ref(of) => (**of).clone(),
                of => of.clone(),
            },
            Expr::Field(of, name) => match self.kind_of(of)? {
                Some(Type::Struct(held) | Type::Object(held)) => field(self.module, &held, name)?.2,
                _ => return Err(format!("`{name}` is asked of what is not a struct")),
            },
            Expr::Kept(state, name) => field(self.module, &self.state(state)?.1, name)?.2,
            Expr::Static(name) => self.kept_static(name)?.1,
            Expr::At(part, name, _) => Type::Scalar(self.column(part, name)?.1),
            Expr::Rows(_) | Expr::Len(..) => Type::Scalar(Scalar::I32),
            // A call that gives back a `ref` stands for what it points at, as a `ref` local does.
            Expr::Call(name, _) => match self.function(name)?.returns.clone() {
                Some(Type::Ref(of)) => *of,
                of => return Ok(of),
            },
            Expr::New(name, _) => Type::Struct(name.clone()),
            Expr::Conv(_, to, _) | Expr::Bits(_, to, _) => Type::Scalar(*to),
            Expr::Unary(Unary::Not, ..) | Expr::AndAlso(..) | Expr::OrElse(..) => Type::Scalar(Scalar::Bool),
            Expr::Unary(_, of, _) => Type::Scalar(*of),
            Expr::Binary(op, of, ..) => Type::Scalar(op.gives(*of)),
            Expr::Vector(op, of, _) => return Ok(op.gives(*of).map(Type::Scalar)),
            Expr::If(of, ..) => of.clone(),
            Expr::Block(_, _, of) | Expr::Body(_, of) => return Ok(of.clone()),
            Expr::Null(of) => of.clone(),
            Expr::IsNull(_) => Type::Scalar(Scalar::Bool),
            Expr::NotNull(of) | Expr::Lasting(of) => return self.kind_of(of),
            Expr::NewArray(of, _) => Type::Array(Box::new(of.clone())),
            Expr::Filled(of, _) => Type::Array(Box::new(Type::Scalar(*of))),
            Expr::Stackalloc(of, _) => Type::Span(Box::new(of.clone())),
            Expr::NewList(of, _) => Type::List(Box::new(of.clone())),
            Expr::NewObject(name) => Type::Object(name.clone()),
            Expr::Index(of, _) => self.element(of)?.1,
            Expr::Length(_) | Expr::Addr(_) | Expr::Area(_) => Type::Scalar(Scalar::I32),
            Expr::As(of, _) => of.clone(),
            Expr::Ref(of) => Type::Ref(Box::new(self.kind_of(of)?.ok_or("a `ref` to nothing")?)),
            Expr::Builtin(Builtin::Span, given) => Type::Span(Box::new(self.element(&given[0])?.1)),
            Expr::Builtin(Builtin::Slice, given) => return self.kind_of(&given[0]),
            Expr::Builtin(Builtin::FromChars, _) | Expr::Text(_) => Type::Str,
            Expr::Builtin(..) | Expr::Engine(..) => return Ok(None),
            Expr::Out(_) | Expr::Math(..) => Type::Scalar(Scalar::F64),
        }))
    }

    /// What an array, a span or a list is of, and which of the three it is.
    pub(super) fn element(&self, of: &Expr) -> Result<(Gone, Type), String> {
        match self.kind_of(of)? {
            Some(Type::Array(element)) => Ok((Gone::Array, *element)),
            Some(Type::Span(element)) => Ok((Gone::Span, *element)),
            Some(Type::List(element)) => Ok((Gone::List, *element)),
            // A string is an array of `char` that nothing writes.
            Some(Type::Str) => Ok((Gone::Array, Type::Scalar(Scalar::Char))),
            _ => Err("only an array, a span or a list has elements".to_owned()),
        }
    }

    pub(super) fn value(&self, name: &str) -> Result<&(u32, Type), String> {
        self.values.get(name).ok_or_else(|| format!("nothing is called `{name}` here"))
    }

    pub(super) fn state(&self, name: &str) -> Result<&(u32, String), String> {
        self.kept.get(name).ok_or_else(|| format!("`{name}` is not what the script keeps"))
    }

    pub(super) fn part(&self, name: &str) -> Result<&Columns, String> {
        self.columns.get(name).ok_or_else(|| format!("`{name}` is not a part's columns"))
    }

    pub(super) fn column(&self, part: &str, name: &str) -> Result<(u32, Scalar), String> {
        let found = self.part(part)?.fields.get(name).copied();
        found.ok_or_else(|| format!("`{part}` was not given its column `{name}`"))
    }

    pub(super) fn function(&self, name: &str) -> Result<&'a Function, String> {
        let module: &'a Module = self.module;
        self.index
            .get(name)
            .map(|at| &module.functions[*at])
            .ok_or_else(|| format!("no function is called `{name}`"))
    }

    /// Where a value that can be written is. For a place in the step's arena (an element,
    /// an object's field) this writes the code that finds its address, stopping the step
    /// where .NET throws; a value that is no place writes nothing and is none.
    pub(super) fn place(&mut self, expr: &Expr) -> Result<Option<Place>, String> {
        Ok(match expr {
            Expr::Local(name) => match self.value(name)?.clone() {
                (first, Type::Ref(of)) => {
                    let end = size_align(self.module, &of)?.0;
                    Some(Place::Memory(first, 0, *of, Some(Reach { of: Of::At(name.clone()), end })))
                }
                (first, of) => Some(Place::Locals(first, of)),
            },
            Expr::Index(of, at) => {
                let element = self.element(of)?.1;
                let reach = match self.element_of(of, at) {
                    Some(thing) => Some(Reach { of: thing, end: stride(self.module, &element)? }),
                    None => None,
                };
                let (address, offset) = self.address_of(of, at)?;
                let reach = reach.map(|reach| Reach { end: offset + reach.end, ..reach });
                Some(Place::Memory(address, offset, element, reach))
            }
            Expr::Field(of, name) if matches!(self.kind_of(of)?, Some(Type::Object(_))) => {
                let Some(Type::Object(class)) = self.kind_of(of)? else { unreachable!() };
                let (_, offset, kind) = field(self.module, &class, name)?;
                let reach = self.object_of(of, &class)?;
                Some(Place::Memory(self.pointer(of)?, offset, kind, reach))
            }
            // What a method gives back by `ref`: the address it gives, kept in a local.
            Expr::Call(name, _) if matches!(self.function(name)?.returns, Some(Type::Ref(_))) => {
                let Some(Type::Ref(of)) = self.function(name)?.returns.clone() else { unreachable!() };
                self.addressing = true;
                self.expr(expr)?;
                let at = self.fresh(I32);
                self.set(at);
                Some(Place::Memory(at, 0, *of, None))
            }
            Expr::Kept(state, name) => {
                let (local, of) = self.state(state)?;
                let (_, offset, kind) = field(self.module, of, name)?;
                let end = object_size(self.module, of)?;
                Some(Place::Memory(*local, offset, kind, Some(Reach { of: Of::State(state.clone()), end })))
            }
            Expr::Static(name) => {
                let (offset, kind) = self.kept_static(name)?;
                let mut end = 0;
                for (at, of) in self.statics.values() {
                    end = end.max(at + size_align(self.module, of)?.0);
                }
                Some(Place::Memory(self.statics_base(), offset, kind, Some(Reach { of: Of::Statics, end })))
            }
            Expr::Field(of, name) => match self.place(of)? {
                Some(Place::Locals(first, Type::Struct(held))) => {
                    let (before, _, kind) = field(self.module, &held, name)?;
                    Some(Place::Locals(first + before, kind))
                }
                Some(Place::Memory(local, offset, Type::Struct(held), reach)) => {
                    let (_, further, kind) = field(self.module, &held, name)?;
                    Some(Place::Memory(local, offset + further, kind, reach))
                }
                _ => None,
            },
            _ => None,
        })
    }

    pub(super) fn read(&mut self, place: &Place) -> Result<(), String> {
        match place {
            Place::Locals(first, of) => {
                for at in 0..leaves(self.module, of)?.len() as u32 {
                    self.get(first + at);
                }
            }
            Place::Memory(local, offset, of, reach) => {
                for (further, scalar) in leaves(self.module, of)? {
                    let (at, bytes) = (offset + further, 1 << shift(scalar));
                    let (covered, first) = self.reaching(*local, reach.as_ref(), at, bytes);
                    self.get(*local);
                    self.access(true, scalar, at, covered);
                    if !covered {
                        self.reached(reach.as_ref(), at + bytes, first);
                    }
                }
            }
        }
        Ok(())
    }
}
