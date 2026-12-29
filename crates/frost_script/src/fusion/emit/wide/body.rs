//! A loop's statements read as steps on four rows: `if`s as picks, the `return`s of a
//! method folded in, and sums kept between rows (`shape.rs` says how each is exact).

use super::super::{kind, Writer};
use super::names::{author, called, spelled, Names};
use super::shape::{Frame, Lane, Node, Step};
use crate::fusion::fold;
use crate::fusion::tree::{Binary, Expr, Scalar, Stmt, Type};
use crate::fusion::wasm::{F32, F64, V128};
use crate::fusion::Why;

impl Writer<'_> {
    /// Floats or whole numbers added up over the rows into a local from outside the loop:
    /// `name = name + value`, `name = name - value` (the header says how each is exact).
    /// False, with why, when the statement is no such sum.
    fn summed(&mut self, counter: &str, part: &str, name: &str, value: &Expr) -> Result<bool, String> {
        let carried = |name: &str| Why::Carried.said(&[name]);
        let Ok((local, Type::Scalar(of))) = self.value(name).cloned() else {
            return Ok(self.not(|| carried(name)));
        };
        // Named only by its sums: each is the place written and the one read of it.
        let (used, set) =
            (self.used.get(name).copied().unwrap_or(0), self.assigned.get(name).copied().unwrap_or(0));
        let (takes, added) = match value {
            Expr::Binary(Binary::Add, at, left, right) if *at == of => match (&**left, &**right) {
                (Expr::Local(one), other) | (other, Expr::Local(one)) if one == name => (false, other),
                _ => return Ok(self.not(|| carried(name))),
            },
            Expr::Binary(Binary::Sub, at, left, right)
                if *at == of && matches!(&**left, Expr::Local(one) if one == name) =>
            {
                (true, &**right)
            }
            _ => return Ok(self.not(|| carried(name))),
        };
        if name == counter || used != 2 * set {
            return Ok(self.not(|| carried(name)));
        }
        let Some((lane, node)) = self.lanes(counter, part, added)? else { return Ok(false) };
        match (of, lane) {
            (Scalar::I32 | Scalar::U32, Lane::I32) => {
                // Four sums side by side, from nothing: made before the loop.
                let sum = match self.sums.iter().find(|(summed, _)| summed == name) {
                    Some((_, sum)) => *sum,
                    None => {
                        let sum = self.fresh(V128);
                        self.whole(0);
                        self.simd(0x11);
                        self.set(sum);
                        self.sums.push((name.to_owned(), sum));
                        sum
                    }
                };
                // A row left out adds nothing: its lanes are cleared by the truth.
                let node = match self.under {
                    None => node,
                    Some((rows, lo, hi)) => {
                        let Some(truth) = self.truth((rows, Node::Get(lo, hi)), Lane::M32) else {
                            return Ok(self.not(|| carried(name)));
                        };
                        Node::Two(0x4E, Box::new(node), Box::new(truth))
                    }
                };
                let op = if takes { 0xB1 } else { 0xAE };
                self.steps.push(Step::Hold(
                    sum,
                    None,
                    Node::Two(op, Box::new(Node::Get(sum, sum)), Box::new(node)),
                ));
            }
            (Scalar::F32, Lane::F32) | (Scalar::F64, Lane::F64) => {
                let node = match self.under {
                    None => node,
                    Some(_) => {
                        // The number that changes nothing, in every lane.
                        let nothing = self.fresh(V128);
                        match (of, takes) {
                            (Scalar::F32, false) => self.code.extend_from_slice(&[0x43, 0, 0, 0, 0x80]),
                            (Scalar::F32, true) => self.code.extend_from_slice(&[0x43, 0, 0, 0, 0]),
                            (_, false) => self.code.extend_from_slice(&[0x44, 0, 0, 0, 0, 0, 0, 0, 0x80]),
                            (_, true) => self.code.extend_from_slice(&[0x44, 0, 0, 0, 0, 0, 0, 0, 0]),
                        }
                        self.simd(if of == Scalar::F32 { 0x13 } else { 0x14 });
                        self.set(nothing);
                        match self.masked(lane, node, Node::Get(nothing, nothing)) {
                            Some(node) => node,
                            None => return Ok(self.not(|| carried(name))),
                        }
                    }
                };
                let op = match (kind(of), takes) {
                    (F32, false) => 0x92,
                    (F32, true) => 0x93,
                    (F64, false) => 0xA0,
                    _ => 0xA1,
                };
                debug_assert!(matches!(kind(of), F32 | F64));
                let lo = self.fresh(V128);
                let hi = lane.pair().then(|| self.fresh(V128));
                self.steps.push(Step::Fold(local, op, node, lo, hi));
            }
            _ => return Ok(self.not(|| carried(name))),
        }
        Ok(true)
    }

    /// Reads statements as steps on four rows; false if they are not of that shape.
    pub(super) fn wide_block(&mut self, counter: &str, part: &str, body: &[Stmt]) -> Result<bool, String> {
        let rows = self.under;
        let mut returns = self.frames.last().map_or(0, |frame| frame.returns);
        for stmt in body {
            if !self.wide_stmt(counter, part, stmt)? {
                return Ok(false);
            }
            // The rows that have returned from a folded method are out of what follows.
            let Some(frame) = self.frames.last() else { continue };
            if frame.all {
                break;
            }
            if let (true, Some(done)) = (frame.returns != returns, frame.done) {
                returns = frame.returns;
                match self.both(rows, done, true) {
                    Some(left) => self.under = Some(left),
                    None => return Ok(self.not(|| Why::ReturnWidth.said(&[]))),
                }
            }
        }
        Ok(true)
    }

    fn wide_stmt(&mut self, counter: &str, part: &str, stmt: &Stmt) -> Result<bool, String> {
        macro_rules! no {
            ($why:ident $(, $name:expr)*) => {
                return Ok(self.not(|| Why::$why.said(&[$(&$name),*])))
            };
        }
        // What writes may change what a sine was asked of: it is asked again (`musl.rs`).
        if !matches!(stmt, Stmt::Let(..)) {
            self.turns.clear();
        }
        match stmt {
            // The same for every row: made once, before the loop, as it is written.
            Stmt::Let(_, name, Type::Scalar(of), value)
                if self.same(counter, value) && !self.assigned.contains_key(name) =>
            {
                // Named for a number written in the code: a chunk makes it again (`chunks.rs`).
                let written = match value {
                    Expr::Const(kind, _) if kind == of => self.again(value)?,
                    _ => None,
                };
                self.stmt(stmt)?;
                if let Some(written) = written {
                    let at = self.value(name)?.0;
                    self.cut.made.insert(at, written);
                }
            }
            // A row of another part, looked up by a thing or a slot (`looked.rs`).
            Stmt::Let(_, name, Type::Scalar(Scalar::I32), value) if self.is_lookup(counter, value) => {
                return Ok(self.looked(counter, part, name, value));
            }
            Stmt::Let(_, name, Type::Scalar(_), value) => {
                let Some((lane, node)) = self.lanes(counter, part, value)? else { return Ok(false) };
                let lo = self.fresh(V128);
                let hi = lane.pair().then(|| self.fresh(V128));
                self.steps.push(Step::Hold(lo, hi, node));
                self.wide.insert(name.clone(), (lane, lo, hi.unwrap_or(lo)));
                self.turns.named(name, value);
            }
            Stmt::Set(_, Expr::At(of, name, index), value)
                if of == part && matches!(&**index, Expr::Local(i) if i == counter) =>
            {
                if self.part(part)?.lengths.contains_key(name) {
                    no!(NotRowLong, format!("{part}.{name}"));
                }
                let want = match self.column(part, name)?.1 {
                    Scalar::F32 => Lane::F32,
                    Scalar::I32 | Scalar::U32 => Lane::I32,
                    of => no!(ColumnNoLanes, format!("{part}.{name}"), spelled(of)),
                };
                match self.lanes(counter, part, value)? {
                    Some((lane, node)) if lane == want => {
                        let Some(node) = self.masked(want, node, Node::Load(name.clone())) else {
                            no!(WrittenWidth, format!("{part}.{name}"))
                        };
                        self.steps.push(Step::Store(name.clone(), node))
                    }
                    Some(_) => no!(OtherType, format!("{part}.{name}")),
                    None => return Ok(false),
                }
            }
            Stmt::Set(_, Expr::At(of, name, index), value) if self.looks.row(index) => {
                let Some((want, Node::Gather(pointer, element, rows))) = self.gathered(of, name)? else {
                    return Ok(false);
                };
                match self.lanes(counter, part, value)? {
                    Some((lane, node)) if lane == want => {
                        let Some(node) = self.masked(want, node, Node::Gather(pointer, element, rows)) else {
                            no!(WrittenWidth, format!("{of}.{name}"))
                        };
                        self.steps.push(Step::Scatter(pointer, element, rows, node));
                    }
                    Some(_) => no!(OtherType, format!("{of}.{name}")),
                    None => return Ok(false),
                }
            }
            Stmt::Set(_, Expr::Index(of, at), value) if matches!(&**at, Expr::Local(i) if i == counter) => {
                let Some((want, first, list)) = self.rows_at(counter, of)? else { return Ok(false) };
                // A list counts each write to it: under an `if` that is a row's own count.
                if list.is_some() && self.under.is_some() {
                    no!(ListUnderIf);
                }
                match self.lanes(counter, part, value)? {
                    Some((lane, node)) if lane == want => {
                        let Some(node) = self.masked(want, node, Node::Element(first)) else {
                            no!(ElementWidth)
                        };
                        self.steps.push(Step::Put(first, node));
                        if let Some(list) = list {
                            self.steps.push(Step::Changed(list));
                        }
                    }
                    Some(_) => no!(ElementType),
                    None => return Ok(false),
                }
            }
            Stmt::Set(_, Expr::Local(name), value) if self.wide.contains_key(name) => {
                let (lane, lo, hi) = self.wide[name];
                let Some(found) = self.lanes(counter, part, value)? else { return Ok(false) };
                let node = match lane {
                    Lane::M32 | Lane::M64 => match self.truth(found, lane) {
                        Some(node) => node,
                        None => no!(NoTruth, name),
                    },
                    _ if found.0 == lane => found.1,
                    _ => no!(OtherType, name),
                };
                let Some(node) = self.masked(lane, node, Node::Get(lo, hi)) else { no!(WrittenWidth, name) };
                self.steps.push(Step::Hold(lo, lane.pair().then_some(hi), node));
            }
            Stmt::Set(_, Expr::Local(name), value) => return self.summed(counter, part, name, value),
            Stmt::If(_, condition, yes, no) => {
                let Some(condition) = self.lanes(counter, part, condition)? else { return Ok(false) };
                if !matches!(condition.0, Lane::M32 | Lane::M64) {
                    no!(IfNoTruth);
                }
                let condition = self.kept_truth(condition);
                let rows = self.under;
                for (arm, turned) in [(yes, false), (no, true)] {
                    if arm.is_empty() {
                        continue;
                    }
                    let Some(held) = self.both(rows, condition, turned) else { no!(IfWidth) };
                    self.under = Some(held);
                    let (first, returned) = (self.steps.len(), self.frames.last().map(|frame| frame.returns));
                    let fits = self.wide_block(counter, part, arm)?;
                    self.under = rows;
                    if !fits {
                        return Ok(false);
                    }
                    // An arm of more than one step is skipped in a turn none of whose rows takes
                    // it; not one with a `return`, which says which rows go on after it.
                    if self.steps.len() > first + 1
                        && self.frames.last().map(|frame| frame.returns) == returned
                    {
                        let steps = self.steps.split_off(first);
                        self.steps.push(Step::When(held, steps));
                    }
                }
            }
            // A method folded in that gives nothing back: its statements, and its `return`s.
            Stmt::Do(_, Expr::Body(body, None)) => {
                let rows = self.under;
                self.frames.push(Frame::default());
                let fits = self.wide_block(counter, part, body)?;
                self.frames.pop();
                self.under = rows;
                if !fits {
                    return Ok(false);
                }
            }
            Stmt::Do(_, Expr::Block(body, None, _)) => return self.wide_block(counter, part, body),
            Stmt::Return(_, value) if !self.frames.is_empty() => {
                let rows = self.under;
                if let Some(value) = value {
                    let Some((lane, node)) = self.lanes(counter, part, value)? else { return Ok(false) };
                    match self.frames.last().and_then(|frame| frame.result) {
                        // The first: every row's, until another `return` gives its rows theirs.
                        None => {
                            let lo = self.fresh(V128);
                            let hi = lane.pair().then(|| self.fresh(V128));
                            self.steps.push(Step::Hold(lo, hi, node));
                            self.frames.last_mut().expect("a frame").result =
                                Some((lane, lo, hi.unwrap_or(lo)));
                        }
                        Some((held, lo, hi)) => {
                            let node = match held {
                                Lane::M32 | Lane::M64 => match self.truth((lane, node), held) {
                                    Some(node) => node,
                                    None => no!(ReturnNoTruth),
                                },
                                _ if lane == held => node,
                                _ => no!(ReturnType),
                            };
                            let Some(node) = self.masked(held, node, Node::Get(lo, hi)) else {
                                no!(ReturnWidth)
                            };
                            self.steps.push(Step::Hold(lo, held.pair().then_some(hi), node));
                        }
                    }
                }
                let done = self.frames.last().and_then(|frame| frame.done);
                let done = match (rows, done) {
                    (None, _) => None,
                    (Some(rows), None) => Some(rows),
                    (Some(rows), Some(done)) => {
                        let Some((lane, left, right)) = self
                            .truths((rows.0, Node::Get(rows.1, rows.2)), (done.0, Node::Get(done.1, done.2)))
                        else {
                            no!(ReturnWidth)
                        };
                        Some(self.kept_truth((lane, Node::Two(0x50, Box::new(left), Box::new(right)))))
                    }
                };
                let frame = self.frames.last_mut().expect("a frame");
                frame.returns += 1;
                frame.all = done.is_none();
                frame.done = done;
            }
            Stmt::Let(_, name, Type::Ref(_), _) => {
                no!(Ref, name)
            }
            // `transform.Row(swarm.Thing(i))`, folded: the row is found by a thing.
            Stmt::Let(_, _, Type::Struct(of), _) if of.rsplit('.').next() == Some("Thing") => {
                no!(ByThing)
            }
            // A local the walk made to hold one of the author's (`dict.4`, of `squares[key]`) is
            // said by the author's name.
            Stmt::Let(_, name, ..) => {
                let name = author(name, &self.held).to_owned();
                no!(Object, name)
            }
            Stmt::Set(_, Expr::At(of, name, _), _) => {
                no!(WrittenOther, format!("{of}.{name}"))
            }
            Stmt::Set(..) => no!(NotOwn),
            Stmt::For(..) | Stmt::While(..) | Stmt::Loop(..) | Stmt::Each(..) => no!(Inner),
            Stmt::Break(_) | Stmt::Continue(_) => no!(Break),
            Stmt::Return(..) => no!(Return),
            Stmt::Stop(_) => no!(Throw),
            Stmt::Do(_, call) => {
                return Ok(self.not(|| called(call)));
            }
        }
        Ok(true)
    }

    /// A loop's body as steps on four rows, if it is of that shape. What is the same for
    /// every row is written as it is found, before the loop. If it is not, `why` says the
    /// first thing in its way. `end` is the loop's end when the trees read it at every
    /// turn (`counted.rs`): it must then be the same at every turn.
    pub(in crate::fusion::emit) fn widen(
        &mut self,
        counter: &str,
        part: &str,
        body: &[Stmt],
        end: Option<&Expr>,
    ) -> Result<Option<Vec<Step>>, String> {
        let (code, locals, values) = (self.code.len(), self.locals.len(), self.values.clone());
        // And what is known, with the first accesses numbered (`sure.rs`), as it was.
        let (sure, firsts, wanted) = (self.sure.clone(), self.firsts.seen, self.firsts.wanted.len());
        // And the routines of two lanes it asked for (`shape.rs`), wanted only if it goes wide.
        let routines = self.routines.len();
        let mut names = Names::default();
        names.sets(body);
        fold::block(&mut names, body);
        (self.used, self.assigned) = (names.used, names.set);
        (self.why, self.under) = (None, None);
        self.sums.clear();
        self.arrays.clear();
        self.turns.clear();
        self.looks.clear();
        self.cut.made.clear();
        // An end the trees read at every turn: the same at every turn, by the body's shape.
        let ends = end.is_none_or(|end| self.same(counter, end)) || self.not(|| Why::End.said(&[]));
        let fits = ends && self.wide_block(counter, part, body)?;
        let mut steps = std::mem::take(&mut self.steps);
        if fits {
            super::alone::alone(&mut steps, &self.sums);
            self.looked_first(part, &mut steps)?;
        }
        self.wide.clear();
        self.frames.clear();
        self.used.clear();
        self.assigned.clear();
        self.under = None;
        if fits && steps.iter().any(|step| !matches!(step, Step::Hold(..))) || fits && !self.sums.is_empty() {
            return Ok(Some(steps));
        }
        if fits {
            self.not(|| Why::Nothing.said(&[]));
        }
        // Not that shape: what was written for it so far is taken back.
        self.looks.clear();
        self.cut.made.clear();
        self.sums.clear();
        self.arrays.clear();
        self.code.truncate(code);
        self.locals.truncate(locals);
        self.values = values;
        self.sure = sure;
        self.firsts.seen = firsts;
        self.firsts.wanted.truncate(wanted);
        self.routines.truncate(routines);
        Ok(None)
    }
}
