//! Constants, operations, conversions and calls.
use super::*;
impl<'a> Writer<'a> {
    pub(super) fn written(&mut self, expr: &Expr) -> Result<(), String> {
        match expr {
            Expr::Const(of, bits) => match of {
                Scalar::I32 | Scalar::U32 | Scalar::Bool | Scalar::Char => self.whole(*bits as u32 as i32),
                Scalar::F32 => {
                    self.op(0x43);
                    self.code.extend_from_slice(&(*bits as u32).to_le_bytes());
                }
                Scalar::F64 => {
                    self.op(0x44);
                    self.code.extend_from_slice(&bits.to_le_bytes());
                }
                Scalar::I64 | Scalar::U64 => self.wide(*bits as i64),
                // A vector made of a constant (a zero the emitter writes): its bits in every lane.
                Scalar::F32x4 | Scalar::I32x4 | Scalar::U32x4 => {
                    self.whole(*bits as u32 as i32);
                    self.simd(0x11);
                }
                // Of two lanes (the engine's routines', `lanes.ir`): both lanes these bits, read
                // from the code as one constant.
                Scalar::F64x2 | Scalar::I64x2 => {
                    self.simd(0x0C);
                    self.code.extend_from_slice(&bits.to_le_bytes());
                    self.code.extend_from_slice(&bits.to_le_bytes());
                }
            },
            Expr::Local(_) | Expr::Kept(..) | Expr::Static(_) => {
                let place = self.place(expr)?.expect("a local or a kept field is a place");
                self.read(&place)?;
            }
            Expr::Field(of, name) => match self.place(expr)? {
                Some(place) => self.read(&place)?,
                None => {
                    // A field of a value that is nowhere yet: of a call's answer, say.
                    let Some(Type::Struct(held)) = self.kind_of(of)? else {
                        return Err(format!("`{name}` is asked of what is not a struct"));
                    };
                    self.expr(of)?;
                    let first = self.park(&Type::Struct(held.clone()))?;
                    let (before, _, kind) = field(self.module, &held, name)?;
                    self.read(&Place::Locals(first + before, kind))?;
                }
            },
            Expr::At(part, name, index) if self.looks.probe.is_some() => {
                let covered = self.looks.covers(self.column(part, name)?.0);
                let fail = self.looks.probe.unwrap_or_default();
                self.probed(part, name, index, fail, covered)?;
            }
            Expr::At(part, name, index) => {
                let (element, covered) = self.address(part, name, index)?;
                self.access(true, element, 0, covered);
            }
            Expr::Len(part, name) => {
                let length = *self
                    .part(part)?
                    .lengths
                    .get(name)
                    .ok_or_else(|| format!("`{name}` of `{part}` is as long as its rows"))?;
                self.get(length);
            }
            Expr::Rows(part) => {
                let rows = self.part(part)?.rows;
                self.get(rows);
            }
            Expr::Call(name, given) => {
                let callee = self.function(name)?;
                let at = self.index[name];
                // Whether the address a `ref` call gives is what is asked (`places.rs`), or the value there.
                let address = std::mem::take(&mut self.addressing);
                if callee.params.len() != given.len() {
                    return Err(format!(
                        "`{name}` takes {} things and is given {}",
                        callee.params.len(),
                        given.len()
                    ));
                }
                let mut pushes: Vec<u32> = Vec::new();
                for (param, arg) in callee.params.iter().zip(given) {
                    match (param, arg) {
                        (Param::Value(..), Arg::Value(value)) => {
                            // Worked out now, in the order written; its locals are pushed below.
                            let Some(of) = self.kind_of(value)? else {
                                return Err(format!("`{name}` is given nothing"));
                            };
                            self.expr(value)?;
                            let first = self.park(&of)?;
                            pushes.extend(first..first + leaves(self.module, &of)?.len() as u32);
                        }
                        (Param::State(..), Arg::State(mine)) => pushes.push(self.state(mine)?.0),
                        (Param::Columns(_, wanted), Arg::Columns(mine)) => {
                            for column in wanted {
                                pushes.push(self.column(mine, &column.name)?.0);
                                if column.own {
                                    pushes.push(self.part(mine)?.lengths[&column.name]);
                                }
                            }
                            pushes.push(self.part(mine)?.rows);
                        }
                        _ => return Err(format!("`{name}` is given the wrong kind of thing")),
                    }
                }
                for local in pushes {
                    self.get(local);
                }
                self.with(0x10, at as u32 + self.base);
                self.called(name)?;
                if let (Some(Type::Ref(of)), false) = (&callee.returns, address) {
                    let place = self.fresh(I32);
                    self.set(place);
                    self.read(&Place::Memory(place, 0, (**of).clone(), None))?;
                }
            }
            Expr::New(name, set) => {
                for (wanted, _) in &structure(self.module, name)?.fields {
                    let value = set.iter().find(|(field, _)| field == wanted);
                    let (_, value) = value.ok_or_else(|| format!("`new {name}` leaves `{wanted}` out"))?;
                    self.expr(value)?;
                }
            }
            Expr::Conv(from, to, of) => {
                self.expr(of)?;
                use Scalar::{Bool, Char as C, F32 as S, F64 as D, I32 as I, I64 as L, U32 as U, U64 as W};
                match (from, to) {
                    // A `char` is a whole number below 65,536: to one, nothing; from one, cut.
                    (C, C) | (C, I | U) => {}
                    (C, L | W) => self.op(0xAD),
                    (C, S) => self.op(0xB3),
                    (C, D) => self.op(0xB8),
                    (I | U, C) => {
                        self.whole(0xFFFF);
                        self.op(0x71);
                    }
                    (L | W, C) => {
                        self.op(0xA7);
                        self.whole(0xFFFF);
                        self.op(0x71);
                    }
                    (I, U) | (U, I) | (I, I) | (U, U) | (S, S) | (D, D) | (Bool, Bool) => {}
                    (L | W, L | W) => {}
                    // An `int` keeps its sign in the 64 bits, a `uint` brings zeros; back
                    // down, the low 32 are kept.
                    (I, L | W) => self.op(0xAC),
                    (U, L | W) => self.op(0xAD),
                    (L | W, I | U) => self.op(0xA7),
                    (L, D) => self.op(0xB9),
                    (W, D) => self.op(0xBA),
                    (S, L) => self.code.extend_from_slice(&[0xFC, 0x04]),
                    (S, W) => self.code.extend_from_slice(&[0xFC, 0x05]),
                    (D, L) => self.code.extend_from_slice(&[0xFC, 0x06]),
                    (D, W) => self.code.extend_from_slice(&[0xFC, 0x07]),
                    (I, S) => self.op(0xB2),
                    (U, S) => self.op(0xB3),
                    (I, D) => self.op(0xB7),
                    (U, D) => self.op(0xB8),
                    (S, D) => self.op(0xBB),
                    (D, S) => self.op(0xB6),
                    // To a whole number: towards zero, the nearest end when out of range,
                    // zero for what is not a number.
                    (S, I) => self.code.extend_from_slice(&[0xFC, 0x00]),
                    (S, U) => self.code.extend_from_slice(&[0xFC, 0x01]),
                    (D, I) => self.code.extend_from_slice(&[0xFC, 0x02]),
                    (D, U) => self.code.extend_from_slice(&[0xFC, 0x03]),
                    // Lanes: whole numbers to floats rounded to the nearest; floats to whole
                    // numbers towards zero, the nearest end when out of range, zero for
                    // what is not a number, as each lane's own conversion above.
                    (Scalar::I32x4, Scalar::U32x4) | (Scalar::U32x4, Scalar::I32x4) => {}
                    (Scalar::I32x4, Scalar::F32x4) => self.simd(0xFA),
                    (Scalar::U32x4, Scalar::F32x4) => self.simd(0xFB),
                    (Scalar::F32x4, Scalar::I32x4) => self.simd(0xF8),
                    (Scalar::F32x4, Scalar::U32x4) => self.simd(0xF9),
                    _ => return Err(format!("a {from:?} cannot become a {to:?}")),
                }
            }
            Expr::Bits(from, to, of) => {
                self.expr(of)?;
                match (kind(*from), kind(*to)) {
                    (F32, I32) => self.op(0xBC),
                    (F64, I64) => self.op(0xBD),
                    (I32, F32) => self.op(0xBE),
                    (I64, F64) => self.op(0xBF),
                    (I32, I32) | (V128, V128) => {}
                    _ => return Err(format!("the bits of a {from:?} are not a {to:?}")),
                }
            }
            Expr::Unary(op, of, inner) if of.lane().is_some() => self.lanes_unary(*op, *of, inner)?,
            Expr::Unary(op, of, inner) => match (op, kind(*of)) {
                (Unary::Neg, I32) => {
                    self.whole(0);
                    self.expr(inner)?;
                    self.op(0x6B);
                }
                (Unary::Not, I32) => {
                    self.expr(inner)?;
                    self.op(0x45);
                }
                (Unary::BitNot, I32) => {
                    self.expr(inner)?;
                    self.whole(-1);
                    self.op(0x73);
                }
                (Unary::Neg, I64) => {
                    self.wide(0);
                    self.expr(inner)?;
                    self.op(0x7D);
                }
                (Unary::BitNot, I64) => {
                    self.expr(inner)?;
                    self.wide(-1);
                    self.op(0x85);
                }
                (Unary::Neg | Unary::Abs | Unary::Sqrt, F32 | F64) => {
                    self.expr(inner)?;
                    let single = kind(*of) == F32;
                    self.op(match op {
                        Unary::Abs => {
                            if single {
                                0x8B
                            } else {
                                0x99
                            }
                        }
                        Unary::Neg => {
                            if single {
                                0x8C
                            } else {
                                0x9A
                            }
                        }
                        _ => {
                            if single {
                                0x91
                            } else {
                                0x9F
                            }
                        }
                    });
                }
                (Unary::Floor | Unary::Ceil | Unary::Trunc | Unary::Nearest, F32 | F64) => {
                    self.expr(inner)?;
                    let double = if kind(*of) == F32 { 0 } else { 0x0E };
                    self.op(double
                        + match op {
                            Unary::Ceil => 0x8D,
                            Unary::Floor => 0x8E,
                            Unary::Trunc => 0x8F,
                            _ => 0x90,
                        });
                }
                _ => return Err(format!("{op:?} of a {of:?} is not a thing")),
            },
            Expr::Binary(op, of, left, right) => self.binary(*op, *of, left, right)?,
            Expr::Null(_) => self.whole(0),
            Expr::IsNull(of) => {
                self.expr(of)?;
                self.op(0x45);
            }
            Expr::NotNull(of) => {
                let local = self.pointer(of)?;
                self.get(local);
            }
            Expr::NewArray(of, length) => self.new_array(of, length)?,
            Expr::Filled(of, values) => self.filled(*of, values)?,
            Expr::Stackalloc(of, length) => self.stackalloc(of, length)?,
            Expr::NewList(of, capacity) => self.new_list(of, capacity)?,
            Expr::NewObject(name) => self.new_object(name)?,
            Expr::Lasting(made) => self.lasts(made)?,
            Expr::Index(..) => {
                let place = self.place(expr)?.expect("an element is a place");
                self.read(&place)?;
            }
            Expr::Length(of) => self.length(of)?,
            // A `ref` to a row of a column: its address, the index held to the rows here, where
            // the `ref` is taken, as .NET's span throws there.
            Expr::Ref(of) if matches!(**of, Expr::At(..)) => {
                let Expr::At(part, name, index) = &**of else { unreachable!() };
                self.address(part, name, index)?;
            }
            Expr::Ref(of) => match self.place(of)? {
                Some(Place::Memory(local, offset, ..)) => {
                    self.get(local);
                    if offset > 0 {
                        self.whole(offset as i32);
                        self.op(0x6A);
                    }
                }
                _ => {
                    return Err(
                        "a `ref` to what is neither in the step's arena nor a row of a column".to_owned()
                    )
                }
            },
            Expr::Builtin(what, given) => self.builtin(*what, given)?,
            Expr::Vector(op, of, given) => self.vector(*op, *of, given)?,
            Expr::Text(units) => self.text(units)?,
            Expr::Engine(op, line, numbers, texts) => self.engine(*op, *line, numbers, texts)?,
            Expr::Out(at) => self.out(*at),
            Expr::Addr(_) | Expr::As(..) | Expr::Area(_) => self.whereabouts(expr)?,
            Expr::Math(which, given) => self.math(*which, given)?,
            Expr::Body(body, of) => {
                // Its `return`s leave their value in these locals and jump to its end.
                let line = self.line;
                let count = match of {
                    Some(of) => leaves(self.module, of)?.len() as u32,
                    None => 0,
                };
                let first = (self.params.len() + self.locals.len()) as u32;
                if let Some(of) = of {
                    for (_, scalar) in leaves(self.module, of)? {
                        self.fresh(kind(scalar));
                    }
                }
                let end = self.open(0x02, EMPTY);
                self.returns.push((end, first, count));
                // A `return` in it leaves before the rest: what it learns is not known after.
                let known = self.sure.clone();
                self.block(body)?;
                self.sure.only(&known);
                self.returns.pop();
                self.close();
                for at in 0..count {
                    self.get(first + at);
                }
                self.line = line;
            }
            Expr::AndAlso(left, right) if self.light(right) <= 6 => {
                // The right side is a few instructions that can neither stop nor change
                // anything: working it out always is the same thing, with no branch.
                self.expr(left)?;
                self.expr(right)?;
                self.op(0x71);
            }
            Expr::OrElse(left, right) if self.light(right) <= 6 => {
                self.expr(left)?;
                self.expr(right)?;
                self.op(0x72);
            }
            Expr::AndAlso(left, right) => {
                self.expr(left)?;
                self.open(0x04, I32);
                // The right side may not run: what it learns is not known after (`sure.rs`).
                let known = self.sure.clone();
                self.expr(right)?;
                self.sure.only(&known);
                self.op(0x05);
                self.whole(0);
                self.close();
            }
            Expr::OrElse(left, right) => {
                self.expr(left)?;
                self.open(0x04, I32);
                self.whole(1);
                self.op(0x05);
                let known = self.sure.clone();
                self.expr(right)?;
                self.sure.only(&known);
                self.close();
            }
            Expr::Block(first, value, _) => {
                // A folded method: a stop inside it names its own line, and after it the
                // caller's line is the caller's again.
                let line = self.line;
                self.block(first)?;
                if let Some(value) = value {
                    self.expr(value)?;
                }
                self.line = line;
            }
            Expr::If(Type::Scalar(_), condition, yes, no)
                if self.light(yes) + self.light(no) <= 12 && !names(condition) =>
            {
                // Both sides are a few instructions that can neither stop nor change
                // anything: work both out and pick, with no branch. Not when the condition
                // names a local the sides may read (`d.TryGetValue(k, out var v) ? v : 0`).
                self.expr(yes)?;
                self.expr(no)?;
                self.expr(condition)?;
                self.op(0x1B);
            }
            Expr::If(of, condition, yes, no) => {
                self.expr(condition)?;
                // What one side learns the other does not know, nor what comes after.
                let known = self.sure.clone();
                match of {
                    Type::Scalar(scalar) => {
                        self.open(0x04, kind(*scalar));
                        self.expr(yes)?;
                        self.sure.only(&known);
                        self.op(0x05);
                        let after = std::mem::replace(&mut self.sure, known);
                        self.expr(no)?;
                        self.sure.only(&after);
                        self.close();
                    }
                    _ => {
                        // Both sides leave their numbers in the same new locals.
                        let all = leaves(self.module, of)?;
                        let first = (self.params.len() + self.locals.len()) as u32;
                        for (_, scalar) in &all {
                            self.fresh(kind(*scalar));
                        }
                        self.open(0x04, EMPTY);
                        let mut after = None;
                        for (side, turn) in [(yes, true), (no, false)] {
                            self.expr(side)?;
                            for at in (0..all.len() as u32).rev() {
                                self.set(first + at);
                            }
                            if turn {
                                self.op(0x05);
                                self.sure.only(&known);
                                after = Some(std::mem::replace(&mut self.sure, known.clone()));
                            }
                        }
                        if let Some(after) = after {
                            self.sure.only(&after);
                        }
                        self.close();
                        self.read(&Place::Locals(first, of.clone()))?;
                    }
                }
            }
        }
        Ok(())
    }

    /// How many instructions an expression is, if it can neither stop nor change anything
    /// nor is worth a branch to skip; more than any limit otherwise.
    pub(super) fn light(&self, expr: &Expr) -> usize {
        match expr {
            Expr::Const(..) | Expr::Local(_) => 1,
            Expr::Kept(..) => 2,
            // An object's field is read through its address, which stops the step when it is
            // null: `p != null && p.W > 0` must not read `p.W` of none. So is one of what is
            // not known yet to be anything else: a local the left side declares
            // (`x is not T t || t.W <= 0`), which is no local until the left side is written.
            Expr::Field(of, _) => match self.kind_of(of) {
                Ok(Some(Type::Object(_))) | Ok(None) | Err(_) => 1000,
                Ok(Some(_)) => self.light(of),
            },
            Expr::Conv(_, _, of) | Expr::Bits(_, _, of) => 1 + self.light(of),
            Expr::Unary(Unary::Sqrt, ..) => 1000,
            Expr::Unary(_, _, of) => 1 + self.light(of),
            Expr::Binary(Binary::Div | Binary::Rem, ..) => 1000,
            Expr::Binary(_, _, left, right) => 1 + self.light(left) + self.light(right),
            _ => 1000,
        }
    }
}

/// Whether working out `expr` names a local: it is, or begins with, statements.
fn names(expr: &Expr) -> bool {
    match expr {
        Expr::Block(..) => true,
        Expr::Unary(_, _, of) | Expr::Conv(_, _, of) => names(of),
        Expr::Binary(_, _, left, right) | Expr::AndAlso(left, right) | Expr::OrElse(left, right) => {
            names(left) || names(right)
        }
        _ => false,
    }
}
