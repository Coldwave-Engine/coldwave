//! Statements and their exits; counted loops may run four rows at a time.
use super::sure::Turns;
use super::*;
/// A loop being written: how deep its way out and its way on are.
pub(super) struct Loop {
    pub(super) out: u32,
    pub(super) on: u32,
}

impl<'a> Writer<'a> {
    pub(super) fn block(&mut self, body: &[Stmt]) -> Result<(), String> {
        body.iter().try_for_each(|stmt| self.stmt(stmt))
    }

    pub(super) fn stmt(&mut self, stmt: &Stmt) -> Result<(), String> {
        match stmt {
            Stmt::Let(line, name, of, value) => {
                // Line 0: what a folded method was given, worked out on the caller's line.
                if *line != 0 {
                    self.at(*line);
                }
                let place = if let Type::Struct(_) = of { self.place(value)? } else { None };
                let first = match place {
                    Some(place) => self.take(name, &place)?,
                    None => {
                        self.expr(value)?;
                        self.park(of)?
                    }
                };
                self.values.insert(name.clone(), (first, of.clone()));
                self.named(name, of, Some(value))?;
            }
            Stmt::Set(line, place, value) => {
                self.at(*line);
                self.set_to(place, value)?;
                // Written: what was known of the local is not (`sure.rs`). In machine
                // code's module, a field of an object is known to be in memory: its local
                // still holds the same address, and what was reached of it stays reached.
                let written = if self.passes.machine { self.local_written(place)? } else { root(place) };
                if let Some(name) = written {
                    self.sure.forget(name);
                }
                if let Expr::Local(name) = place {
                    self.learn_ranged(name, value);
                    // Written with `new T[n]`, another local or a remainder, it is known
                    // as one named with it is.
                    if let Some(of) = self.values.get(name).map(|(_, of)| of.clone()) {
                        self.given(name, &of, value)?;
                    }
                }
            }
            Stmt::Do(line, call) => {
                self.at(*line);
                let gives = match self.kind_of(call)? {
                    Some(of) => leaves(self.module, &of)?.len(),
                    None => 0,
                };
                self.expr(call)?;
                for _ in 0..gives {
                    self.op(0x1A);
                }
            }
            Stmt::If(line, condition, yes, no) => {
                self.at(*line);
                self.expr(condition)?;
                self.open(0x04, EMPTY);
                // What an arm learns, the code after both does not know (`sure.rs`); where
                // the condition was false, what it says then is known too (`untaken`).
                let before = self.untaken(condition);
                self.block(yes)?;
                self.sure.only(&before);
                if !no.is_empty() {
                    self.op(0x05);
                    let after = std::mem::replace(&mut self.sure, before);
                    self.block(no)?;
                    self.sure.only(&after);
                }
                self.close();
            }
            Stmt::While(line, condition, body) => {
                self.at(*line);
                let ranged = self.ranged_while(condition, body);
                let before = self.entering(&Turns { blocks: &[body], exprs: &[condition] });
                let out = self.open(0x02, EMPTY);
                let top = self.open(0x03, EMPTY);
                self.expr(condition)?;
                self.op(0x45);
                self.jump(0x0D, out);
                // A list's index not -1 is below its arrays' length (`ranged.rs`).
                self.enter_ranged(ranged);
                self.learn_walk(condition);
                self.loops.push(Loop { out, on: top });
                self.walking += 1;
                self.block(body)?;
                self.walking -= 1;
                self.loops.pop();
                self.jump(0x0C, top);
                self.close();
                self.close();
                self.sure.only(&before);
            }
            Stmt::For(line, counter, from, to, body) => {
                self.at(*line);
                let (i, end) = (self.fresh(I32), self.fresh(I32));
                self.expr(from)?;
                self.set(i);
                self.expr(to)?;
                self.set(end);
                self.values.insert(counter.clone(), (i, Type::Scalar(Scalar::I32)));
                self.named(counter, &Type::Scalar(Scalar::I32), None)?;
                let before = self.entering(&Turns { blocks: &[body], exprs: &[] });
                // From zero or more up to a part's row count, the counter is a row of it,
                // so long as nothing in the body writes it or gives its name to another.
                let part = match (from, to) {
                    (Expr::Const(Scalar::I32, bits), Expr::Rows(part))
                        if (*bits as u32 as i32) >= 0 && !body.iter().any(|stmt| rebinds(stmt, counter)) =>
                    {
                        Some(part.clone())
                    }
                    _ => None,
                };
                // One row at a time it is a row, too, up to what is not above that count.
                let kept = part.clone().or_else(|| {
                    let up = matches!(from, Expr::Const(Scalar::I32, bits) if (*bits as u32 as i32) >= 0);
                    let still = up && !body.iter().any(|stmt| rebinds(stmt, counter));
                    still.then(|| self.rows_over(to)).flatten()
                });
                // The part its rows are of: that one, or the one its body reads at the counter.
                let rowed = match &part {
                    Some(part) => Some(part.clone()),
                    None if body.iter().any(|stmt| rebinds(stmt, counter)) => None,
                    // No part's: an array's or a list's elements alone (the part is then none).
                    None => {
                        wide::rowed(counter, body).or_else(|| wide::indexed(counter, body).then(String::new))
                    }
                };
                let wide = self.vectors && self.passes.wide;
                if let (true, Some(rowed)) = (wide, &rowed) {
                    match self.widen(counter, rowed, body, None)? {
                        Some(wide) => {
                            let most = match part.is_some() && self.arrays.is_empty() {
                                true => end,
                                false => self.within(i, end, rowed)?,
                            };
                            let chunks = self.cut.chunks.len();
                            self.four(i, most, rowed, &wide)?;
                            self.summed_up()?;
                            self.widened += 1;
                            self.said.push((*line, None));
                            self.looks.said(*line);
                            if self.cut.chunks.len() > chunks {
                                self.cut.lines.push(*line);
                            }
                        }
                        None => self.said.push((*line, self.why.take())),
                    }
                    self.sure.only(&before);
                } else if wide && (wide::columned(body) || wide::indexed(counter, body)) {
                    self.said.push((*line, Some(crate::fusion::Why::CounterWritten.said(&[]).into())));
                }
                // What the body reaches of a column at a row inside its part is covered: the
                // loop, once it is known to be entered, reads each such column's last byte
                // before it (`sure.rs`, "a column's rows"). Not in a chunk's function.
                let apart = (self.reaches() && self.cut.fetched.is_none())
                    .then(|| (std::mem::take(&mut self.code), self.firsts.columned.replace(Vec::new())));
                let out = self.open(0x02, EMPTY);
                let top = self.open(0x03, EMPTY);
                self.get(i);
                self.get(end);
                self.op(0x4E);
                self.jump(0x0D, out);
                let on = self.open(0x02, EMPTY);
                self.loops.push(Loop { out, on });
                if let Some(part) = &kept {
                    self.inside.push((counter.clone(), part.clone(), 1));
                }
                // And of an array, a list or a span, where the loop's bound is its length.
                self.counting(counter, from, to, body);
                self.block(body)?;
                // The body may not have run, and the counter is inside nothing after it.
                self.sure.only(&before);
                if kept.is_some() {
                    self.inside.pop();
                }
                self.loops.pop();
                self.close();
                self.get(i);
                self.whole(1);
                self.op(0x6A);
                self.set(i);
                self.jump(0x0C, top);
                self.close();
                self.close();
                if let Some((code, outer)) = apart {
                    let written = std::mem::replace(&mut self.code, code);
                    let columns = std::mem::replace(&mut self.firsts.columned, outer).unwrap_or_default();
                    if !columns.is_empty() {
                        self.cover_rows(i, end, &columns);
                    }
                    self.code.extend(written);
                }
            }
            Stmt::Loop(line, before, condition, after, body) => {
                self.at(*line);
                self.block(before)?;
                // Written by hand `k` rows a turn: those rows are known inside, and the
                // columns it goes up have their last byte read before it (`sure.rs`).
                let strided = self.strided(condition.as_ref(), after, body);
                let apart = strided
                    .as_ref()
                    .filter(|_| self.passes.covered)
                    .map(|_| (std::mem::take(&mut self.code), self.reached.replace(Vec::new())));
                let known = self.entering(&Turns {
                    blocks: &[body, after],
                    exprs: &condition.iter().collect::<Vec<_>>(),
                });
                if self.vectors && self.passes.wide {
                    self.count_wide(*line, before, condition.as_ref(), after, body)?;
                    self.sure.only(&known);
                }
                let out = self.open(0x02, EMPTY);
                let top = self.open(0x03, EMPTY);
                if let Some(condition) = condition {
                    self.at(*line);
                    self.expr(condition)?;
                    self.op(0x45);
                    self.jump(0x0D, out);
                }
                // Such a loop's turns are counted down inside its own test (`wide/down.rs`).
                let down = match &strided {
                    Some((counter, part, k, s)) => {
                        let (i, rows) = (self.value(counter)?.0, self.part(part)?.rows);
                        Some((i, self.strides_opened(i, rows, *k, *s)))
                    }
                    None => None,
                };
                let on = self.open(0x02, EMPTY);
                self.loops.push(Loop { out, on });
                let outer = std::mem::replace(&mut self.vectored, false);
                if let Some((counter, part, rows, _)) = &strided {
                    self.inside.push((counter.clone(), part.clone(), *rows));
                }
                let walked = self.walked;
                if let Some((i, strides)) = &down {
                    self.walked = Some((*i, strides.twin));
                }
                self.block(body)?;
                self.walked = walked;
                if strided.is_some() {
                    self.inside.pop();
                }
                if self.vectored {
                    // Written four rows a turn by hand: not one row at a time for not counting by one.
                    if let Some(at) = self.said.iter().rposition(|(at, why)| at == line && why.is_some()) {
                        self.said.remove(at);
                    }
                    self.hand.push(*line);
                }
                // A loop around this one is not written with vectors for having it inside.
                self.vectored = outer;
                self.loops.pop();
                self.close();
                // A `continue` comes here past the rest of the body.
                self.sure.only(&known);
                self.block(after)?;
                if let Some((_, strides)) = down {
                    self.strides_closed(strides);
                }
                self.jump(0x0C, top);
                self.close();
                self.close();
                self.sure.only(&known);
                if let (Some((code, outer)), Some((counter, part, ..))) = (apart, &strided) {
                    let written = std::mem::replace(&mut self.code, code);
                    let bases = std::mem::replace(&mut self.reached, outer).unwrap_or_default();
                    if !bases.is_empty() {
                        let (i, rows) = (self.value(counter)?.0, self.part(part)?.rows);
                        self.reach(i, rows, &bases);
                    }
                    self.code.extend(written);
                }
            }
            Stmt::Return(line, value) => {
                self.at(*line);
                if let Some(value) = value {
                    self.expr(value)?;
                }
                match self.returns.last().copied() {
                    // Out of a method folded into this one.
                    Some((end, first, count)) => {
                        for at in (0..count).rev() {
                            self.set(first + at);
                        }
                        self.jump(0x0C, end);
                    }
                    None => {
                        self.shallower();
                        self.op(0x0F);
                    }
                }
            }
            Stmt::Break(line) => {
                self.at(*line);
                let out = self.loops.last().ok_or("a `break` outside a loop")?.out;
                self.jump(0x0C, out);
            }
            Stmt::Stop(line) => {
                self.at(*line);
                self.stop();
            }
            Stmt::Continue(line) => {
                self.at(*line);
                let on = self.loops.last().ok_or("a `continue` outside a loop")?.on;
                self.jump(0x0C, on);
            }
            Stmt::Each(line, name, of, over, body) => self.each(*line, name, of, over, body)?,
        }
        Ok(())
    }

    /// The local a statement that writes `place` writes, if it writes one: not one whose
    /// object's field it writes, which is in memory.
    fn local_written<'e>(&self, place: &'e Expr) -> Result<Option<&'e str>, String> {
        match place {
            Expr::Field(of, _) if matches!(self.kind_of(of)?, Some(Type::Object(_))) => Ok(None),
            Expr::Field(of, _) => self.local_written(of),
            place => Ok(root(place)),
        }
    }

    /// `place = value`, the line already said.
    fn set_to(&mut self, place: &Expr, value: &Expr) -> Result<(), String> {
        if let Expr::At(part, name, index) = place {
            let (element, covered) = self.address(part, name, index)?;
            self.expr(value)?;
            self.access(false, element, 0, covered);
            return Ok(());
        }
        if let Expr::Index(of, at) = place {
            if self.element(of)?.0 == super::places::Gone::List {
                return self.set_listed(of, at, value);
            }
        }
        match self.place(place)?.ok_or("this cannot be written to")? {
            Place::Locals(first, of) => {
                self.expr(value)?;
                for at in (0..leaves(self.module, &of)?.len() as u32).rev() {
                    self.set(first + at);
                }
            }
            // Whether the store is covered is known before the value is worked out: the
            // address is taken first. What it reached is learnt after it only if the value
            // did not write a local that finds the thing (`sure.rs`).
            Place::Memory(local, offset, Type::Scalar(scalar), reach) => {
                let bytes = 1 << shift(scalar);
                let (covered, first) = self.reaching(local, reach.as_ref(), offset, bytes);
                self.get(local);
                self.expr(value)?;
                self.access(false, scalar, offset, covered);
                if !covered
                    && reach.as_ref().is_some_and(|reach| reach.of.names().all(|name| !inside(value, name)))
                {
                    self.reached(reach.as_ref(), offset + bytes, first);
                }
            }
            Place::Memory(local, offset, of, reach) => {
                self.expr(value)?;
                let first = self.park(&of)?;
                let reach = reach.filter(|reach| reach.of.names().all(|name| !inside(value, name)));
                for (at, (further, scalar)) in leaves(self.module, &of)?.into_iter().enumerate() {
                    let (offset, bytes) = (offset + further, 1 << shift(scalar));
                    let (covered, met) = self.reaching(local, reach.as_ref(), offset, bytes);
                    self.get(local);
                    self.get(first + at as u32);
                    self.access(false, scalar, offset, covered);
                    if !covered {
                        self.reached(reach.as_ref(), offset + bytes, met);
                    }
                }
            }
        }
        Ok(())
    }
}

/// Whether a statement writes `name`, or names something else `name` (a `let`, a loop's
/// counter), anywhere in it, in a method folded into it too. A counted loop's counter is
/// trusted to be a row of its part only when no statement of its body does
/// ([`Writer::address`] says why that matters).
pub(super) fn rebinds(stmt: &Stmt, name: &str) -> bool {
    let all = |body: &[Stmt]| body.iter().any(|stmt| rebinds(stmt, name));
    match stmt {
        Stmt::Let(_, bound, _, value) => bound == name || inside(value, name),
        Stmt::Set(_, place, value) => root(place) == Some(name) || inside(place, name) || inside(value, name),
        Stmt::Do(_, value) => inside(value, name),
        Stmt::Return(_, value) => value.as_ref().is_some_and(|value| inside(value, name)),
        Stmt::If(_, condition, yes, no) => inside(condition, name) || all(yes) || all(no),
        Stmt::While(_, condition, body) => inside(condition, name) || all(body),
        Stmt::For(_, counter, from, to, body) => {
            counter == name || inside(from, name) || inside(to, name) || all(body)
        }
        Stmt::Loop(_, before, condition, after, body) => {
            all(before) || condition.as_ref().is_some_and(|c| inside(c, name)) || all(after) || all(body)
        }
        // A `foreach` names its element, and its body may write anything.
        Stmt::Each(_, bound, _, over, body) => bound == name || inside(over, name) || all(body),
        Stmt::Break(_) | Stmt::Continue(_) | Stmt::Stop(_) => false,
    }
}

/// The local a place to write is in, if it is in one.
pub(super) fn root(place: &Expr) -> Option<&str> {
    match place {
        Expr::Local(local) => Some(local),
        Expr::Field(of, _) => root(of),
        _ => None,
    }
}

/// Whether an expression has statements in it (a folded method) that [`rebinds`] `name`.
pub(super) fn inside(expr: &Expr, name: &str) -> bool {
    let all = |body: &[Stmt]| body.iter().any(|stmt| rebinds(stmt, name));
    match expr {
        Expr::Const(..)
        | Expr::Local(_)
        | Expr::Kept(..)
        | Expr::Static(_)
        | Expr::Rows(_)
        | Expr::Len(..)
        | Expr::Null(_)
        | Expr::NewObject(_)
        | Expr::Out(_)
        | Expr::Area(_)
        | Expr::Filled(..)
        | Expr::Text(_) => false,
        Expr::Engine(_, _, numbers, texts) => {
            numbers.iter().any(|(_, value)| inside(value, name))
                || texts.iter().any(|text| inside(text, name))
        }
        Expr::Math(_, given) | Expr::Vector(_, _, given) => given.iter().any(|value| inside(value, name)),
        // A `ref` is never to a local (the walk refuses one, `escape.rs` holds it), so a write
        // through one never writes a counter; what finds the place may, and is looked into.
        Expr::IsNull(of)
        | Expr::NotNull(of)
        | Expr::Length(of)
        | Expr::Addr(of)
        | Expr::As(_, of)
        | Expr::Ref(of)
        | Expr::NewArray(_, of)
        | Expr::Stackalloc(_, of)
        | Expr::Lasting(of)
        | Expr::NewList(_, of) => inside(of, name),
        Expr::Index(of, at) => inside(of, name) || inside(at, name),
        Expr::Builtin(_, given) => given.iter().any(|value| inside(value, name)),
        Expr::Field(of, _) | Expr::Conv(_, _, of) | Expr::Bits(_, _, of) | Expr::Unary(_, _, of) => {
            inside(of, name)
        }
        Expr::At(_, _, index) => inside(index, name),
        Expr::Call(_, given) => {
            given.iter().any(|arg| matches!(arg, Arg::Value(value) if inside(value, name)))
        }
        Expr::New(_, set) => set.iter().any(|(_, value)| inside(value, name)),
        Expr::Binary(_, _, a, b) | Expr::AndAlso(a, b) | Expr::OrElse(a, b) => {
            inside(a, name) || inside(b, name)
        }
        Expr::If(_, condition, yes, no) => inside(condition, name) || inside(yes, name) || inside(no, name),
        Expr::Block(body, value, _) => all(body) || value.as_ref().is_some_and(|value| inside(value, name)),
        Expr::Body(body, _) => all(body),
    }
}
