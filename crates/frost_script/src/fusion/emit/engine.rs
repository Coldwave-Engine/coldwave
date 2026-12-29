//! The engine's calls: `(engine ...)`, `(out ...)` and `(math ...)` of the trees, as calls
//! of the module's two imports. They have the signatures the C# web route already has
//! (`dotnet/Web.cs`'s `Engine.Call` and `Engine.Math`; the player's `frost_cs_call` and
//! `frost_cs_math`):
//!
//! ```text
//! engine.call(op, numbers, texts, lengths, many, back, room, line) -> i32
//! engine.math(which, x, y) -> f64
//! ```
//!
//! A call's buffers are in the module's own 64 KiB, below what the door keeps there
//! (`door.rs`'s kept struct, from 1024 up): sixteen numbers, the length of each text, and
//! the texts' code units one after another. The numbers are zeroed before each call, as
//! the library's own buffer is (`stackalloc`), so what a call does not give is nothing.
//! Numbers 14 and 15 are the host's (the order of the call and how many things the step
//! made so far), and no tree writes them. No text comes back from `(engine ...)`: `back`
//! is no address. From `(engine.text ... BACK)` it does: `back` is the elements of the
//! `char[]` in the local BACK, `room` its length, and how long the whole answer is (which
//! may be more than the room, and the trees then ask again with an array that long, as
//! the library for C# does) is left as number 13 of the answer.
//!
//! A text is written in the code, or a string the step made (`"torch_" + k`), copied into
//! the same buffer when the call is made. A call of texts written in the code alone is
//! the bytes it always was.
//!
//! A call whose texts are all written in the code says so: its first word carries the
//! number of its site above the call's own, [`ENGINE_SITE`], so the host reads its texts
//! once and resolves what they name once (`csharp/calls/sites.rs`). The number is made
//! from the call and its texts alone (`heap.rs`, `Data::site`): the same for every call
//! that says the same, in any script, and the same whatever the game's other scripts say. The texts are still written, for the first call and for the
//! host to hold the later ones to.
//!
//! A call the engine refuses answers below zero, and the step stops on the line that
//! asked; the host says the engine's sentence.

use super::*;
use crate::fusion::tree::{ENGINE_BACK, ENGINE_ROOM, ENGINE_SAID, ENGINE_TEXTS, ENGINE_UNITS};
use crate::fusion::{ENGINE_SITE, ENGINE_STEADY};

/// Where a call's sixteen numbers are.
pub(super) const NUMBERS: i32 = 64;
/// Where the length of each of its texts is.
const LENGTHS: i32 = NUMBERS + ENGINE_ROOM as i32 * 8;
/// Where its texts' code units are: up to where the door keeps a script's struct.
const TEXTS: i32 = LENGTHS + ENGINE_TEXTS as i32 * 4;
const _: () = assert!(TEXTS as u32 + ENGINE_UNITS * 2 <= 1024);

/// The two imports, before every function of the module's own: how far each index moves.
pub(super) const IMPORTS: u32 = 2;

impl<'a> Writer<'a> {
    pub(super) fn engine(
        &mut self,
        op: u32,
        line: u32,
        numbers: &[(u32, Expr)],
        texts: &[Expr],
    ) -> Result<(), String> {
        if op == crate::fusion::ENGINE_RUN {
            return self.run(texts);
        }
        // Every number is worked out first, in the order written: one of them may itself
        // ask the engine, and would write over the buffer.
        let mut held = Vec::new();
        for (at, value) in numbers {
            if self.kind_of(value)? != Some(Type::Scalar(Scalar::F64)) {
                return Err(format!("number {at} of an `engine` call is not a `double`"));
            }
            self.expr(value)?;
            let local = self.fresh(F64);
            self.set(local);
            held.push((*at, local));
        }
        // A `World.Set` of a number, a truth or a made text with its names written in the
        // code is written down by the module itself when it can (`written.rs`), and asked of the
        // engine only when it cannot.
        let sited = match texts.split_last() {
            Some((_, before)) if op & ENGINE_BACK != 0 => before,
            _ => texts,
        };
        let site = self.site(op & !ENGINE_BACK, sited);
        let mut set = self.set_down(op, site, numbers, texts, &held, line);
        // A text's set: the text the step made, worked out here in its turn (after the
        // numbers, as the call by names would) and handed to the call by names as it is.
        let mut made = None;
        let text = set.as_ref().is_some_and(|set| set.get(1) == Some(&Err(2)));
        if let (true, [Expr::Text(component), Expr::Text(field), value]) = (text, texts) {
            if matches!(value, Expr::Text(_)) || self.kind_of(value)? != Some(Type::Str) {
                set = None;
            } else {
                made = Some((
                    self.pointer(value)?,
                    (ENGINE_UNITS as usize - component.len() - field.len()) as i32,
                ));
            }
        }
        if let Some(set) = &set {
            for value in set {
                match value {
                    Ok(local) => self.get(*local),
                    Err(whole) => self.whole(*whole),
                }
            }
            // The text, or none for one longer than the call's buffer: that stops the step
            // on its line, by the names, as it always did.
            match made {
                Some((text, most)) => {
                    self.get(text);
                    self.whole(0);
                    self.get(text);
                    self.memory(true, Scalar::I32, 0);
                    self.whole(most);
                    self.op(0x4D);
                    self.op(0x1B);
                }
                None => self.whole(0),
            }
            self.with(0x10, self.setter());
            self.op(0x45);
            self.open(0x04, EMPTY);
        }
        let read = self.read_first(op, site, texts, &held, line);
        let steady = if set.is_none() && !read { self.steady_first(op, site, texts, &held) } else { None };
        // How it is asked, for whoever asks what a step pays for (`crate::fusion::Call`).
        let how = match (&set, read) {
            (Some(set), _) => match set.get(1) {
                Some(Err(0)) => "number",
                Some(Err(1)) => "truth",
                _ => "text",
            },
            (None, true) => "key",
            _ if texts.iter().all(|text| matches!(text, Expr::Text(_))) => "written",
            _ => "made",
        };
        self.called.push((self.line, op & !ENGINE_BACK, how));
        self.whole(NUMBERS);
        self.whole(0);
        self.whole(ENGINE_ROOM as i32 * 8);
        self.code.extend_from_slice(&[0xFC, 0x0B, 0x00]);
        for (at, local) in held {
            self.whole(NUMBERS);
            self.get(local);
            self.memory(false, Scalar::F64, at * 8);
        }
        // A call that gives text back: the last of its texts is the `char[]` the engine
        // writes its answer into, as far as it has room, and what comes back is how long
        // the whole answer is, which is left among the numbers for the trees to read.
        let (texts, back) = match texts.split_last() {
            Some((into, texts)) if op & ENGINE_BACK != 0 => {
                if self.kind_of(into)? != Some(Type::Array(Box::new(Type::Scalar(Scalar::Char)))) {
                    return Err(
                        "what an `engine.text` call writes its answer into is not a `char[]`".to_owned()
                    );
                }
                (texts, Some(self.pointer(into)?))
            }
            _ => (texts, None),
        };
        self.said(texts, made.map(|(text, _)| text))?;
        let op = op & !ENGINE_BACK;
        let word = (op | site << ENGINE_SITE) as i32;
        // With a ring, a call whose answer holds for the step says so, for the host to lend it.
        match steady {
            Some(ring) => {
                self.whole(word | ENGINE_STEADY as i32);
                self.whole(word);
                self.get(ring);
                self.op(0x1B);
            }
            None => self.whole(word),
        }
        for word in [NUMBERS, TEXTS, LENGTHS, texts.len() as i32] {
            self.whole(word);
        }
        match back {
            Some(into) => {
                self.get(into);
                self.whole(super::heap::ELEMENTS as i32);
                self.op(0x6A);
                self.get(into);
                self.memory(true, Scalar::I32, 0);
            }
            None => {
                self.whole(0);
                self.whole(0);
            }
        }
        self.whole(line as i32);
        self.with(0x10, 0);
        if back.is_some() {
            let said = self.fresh(I32);
            self.set(said);
            self.whole(NUMBERS);
            self.get(said);
            self.op(0xB7);
            self.memory(false, Scalar::F64, ENGINE_SAID * 8);
            self.get(said);
        }
        // Below zero: the engine refused what was asked.
        self.whole(0);
        self.op(0x48);
        self.open(0x04, EMPTY);
        // This stop alone is the engine refusing (`caught.rs`): a text of none, and what
        // working a number out stops on, are .NET's own exceptions, not an `EngineError`.
        self.refusing = true;
        self.stop();
        self.refusing = false;
        self.close();
        if set.is_some() || read || steady.is_some() {
            self.close();
        }
        self.asks = true;
        Ok(())
    }

    /// Hands the engine a list of 32-bit numbers where it is, as the one text of the call
    /// ([`crate::fusion::ENGINE_RUN`]): two units a number, however long the list.
    fn run(&mut self, texts: &[Expr]) -> Result<(), String> {
        let bad = || "an `engine` call hands over one array of `float`, `int` or `uint`".to_owned();
        let [list] = texts else { return Err(bad()) };
        match self.kind_of(list)? {
            Some(Type::Array(of)) if matches!(*of, Type::Scalar(Scalar::F32 | Scalar::I32 | Scalar::U32)) => {
            }
            _ => return Err(bad()),
        }
        let list = self.pointer(list)?;
        self.whole(LENGTHS);
        self.get(list);
        self.memory(true, Scalar::I32, 0);
        self.whole(1);
        self.op(0x74);
        self.memory(false, Scalar::I32, 0);
        for word in [crate::fusion::ENGINE_RUN as i32, NUMBERS] {
            self.whole(word);
        }
        self.get(list);
        self.whole(super::heap::ELEMENTS as i32);
        self.op(0x6A);
        for word in [LENGTHS, 1, 0, 0, 0] {
            self.whole(word);
        }
        self.with(0x10, 0);
        self.op(0x1A);
        self.asks = true;
        Ok(())
    }

    /// What the function that writes a set down is given for this call (`written.rs`),
    /// when it is a `World.Set` it may write down: the site, the kind (0 a number, 1 a
    /// truth, 2 a text), the thing's place and uses, the value and the line, each a local of the call's
    /// numbers or a whole number. As `FieldSite.Set`: names written in the code (number 13
    /// is 1), a kind written in the code, and texts of the component, the field and none (or,
    /// for a text, one the step made).
    fn set_down(
        &self,
        op: u32,
        site: u32,
        numbers: &[(u32, Expr)],
        texts: &[Expr],
        held: &[(u32, u32)],
        line: u32,
    ) -> Option<Vec<Result<u32, i32>>> {
        let written = |at: u32| {
            numbers.iter().find(|(number, _)| *number == at).and_then(|(_, value)| match value {
                Expr::Const(Scalar::F64, bits) => Some(f64::from_bits(*bits)),
                _ => None,
            })
        };
        let local = |at: u32| held.iter().find(|(number, _)| *number == at).map(|(_, local)| Ok(*local));
        let kind = written(2).filter(|kind| [0.0, 1.0, 2.0].contains(kind))? as i32;
        // A number or a truth gives no text; a text's set gives one the step made (`engine`).
        let empty = matches!(texts, [_, _, Expr::Text(none)] if none.is_empty());
        (op == 4 && site != 0 && written(13) == Some(1.0) && (empty != (kind == 2))).then_some(())?;
        Some(vec![Err(site as i32), Err(kind), local(0)?, local(1)?, local(3)?, Err(line as i32)])
    }

    /// A `World.Get` of a number with its names written in the code is read by the field key
    /// its site resolved, as .NET's `FieldSite.Get` reads it, when the host lent the key
    /// with the ring (`written.rs`'s table, `csharp/calls/sites.rs`): a call of
    /// [`crate::fusion::ENGINE_READ`] that hands the engine the thing and the key, no texts
    /// and nothing zeroed. What the host does not read so (a key it has not lent, or no
    /// longer holds to the names, a part the step is lent, a thing that is gone) is asked by
    /// the names after it, as before. Opens the block the call by names is in, when it reads.
    fn read_first(&mut self, op: u32, site: u32, texts: &[Expr], held: &[(u32, u32)], line: u32) -> bool {
        let number = |at: u32| held.iter().find(|(number, _)| *number == at).map(|(_, local)| *local);
        let named = matches!(texts, [Expr::Text(_), Expr::Text(_)]);
        let (Some(place), Some(uses)) = (number(0), number(1)) else { return false };
        if op != 3 || site == 0 || !named {
            return false;
        }
        let (ring, key) = (self.fresh(I32), self.fresh(I32));
        let read = self.open(0x02, EMPTY);
        let ask = self.open(0x02, EMPTY);
        // No ring, a table too short for the site, or no key for it yet: asked by the names.
        self.whole(0);
        self.memory(true, Scalar::I32, super::written::RING_AT);
        self.set(ring);
        self.get(ring);
        self.op(0x45);
        self.jump(0x0D, ask);
        self.get(ring);
        self.memory(true, Scalar::I32, 8);
        self.whole(site as i32);
        self.op(0x4D);
        self.jump(0x0D, ask);
        self.get(ring);
        self.memory(true, Scalar::I32, 16 + 4 * site);
        self.set(key);
        self.get(key);
        self.whole(-1);
        self.op(0x46);
        self.jump(0x0D, ask);
        for (at, local) in [(0, place), (8, uses)] {
            self.whole(NUMBERS);
            self.get(local);
            self.memory(false, Scalar::F64, at);
        }
        self.whole(NUMBERS);
        self.get(key);
        self.op(0xB8);
        self.memory(false, Scalar::F64, 16);
        let word = (crate::fusion::ENGINE_READ | site << ENGINE_SITE) as i32;
        for word in [word, NUMBERS, 0, 0, 0, 0, 0, line as i32] {
            self.whole(word);
        }
        self.with(0x10, 0);
        self.op(0x1A);
        // Read: the number is the call's first, as a `World.Get`'s answer is.
        self.whole(NUMBERS);
        self.memory(true, Scalar::F64, 8);
        self.code.push(0x44);
        self.code.extend_from_slice(&0f64.to_le_bytes());
        self.op(0x62);
        self.jump(0x0D, read);
        self.close();
        true
    }

    /// A `World.Find` of a name written in the code, and an `Input.Get` or `Input.Held` of an
    /// action written in the code, read from the ring when the host lent their site's answer
    /// for this step (`csharp/calls/sites.rs`, `Steady`): the table's word for the site is
    /// where in the ring two numbers are, the thing's place and uses, or the player asked for
    /// and the answer (which holds only for that player). Nothing is asked then, and nothing
    /// numbered in the step's order, as for a read by a key. Otherwise the call is asked by
    /// its names, marked [`ENGINE_STEADY`] when there is a ring. Opens the block the call by
    /// names is in, and gives the local the ring is in.
    fn steady_first(&mut self, op: u32, site: u32, texts: &[Expr], held: &[(u32, u32)]) -> Option<u32> {
        let player = match (op, held) {
            (1, []) => None,
            (11 | 12, [(0, player)]) => Some(*player),
            _ => return None,
        };
        if site == 0 || !matches!(texts, [Expr::Text(_)]) {
            return None;
        }
        let (ring, at) = (self.fresh(I32), self.fresh(I32));
        let found = self.open(0x02, EMPTY);
        let ask = self.open(0x02, EMPTY);
        // No ring, a table too short for the site, or nothing lent for it: asked by the names.
        self.whole(0);
        self.memory(true, Scalar::I32, super::written::RING_AT);
        self.set(ring);
        self.get(ring);
        self.op(0x45);
        self.jump(0x0D, ask);
        self.get(ring);
        self.memory(true, Scalar::I32, 8);
        self.whole(site as i32);
        self.op(0x4D);
        self.jump(0x0D, ask);
        self.get(ring);
        self.memory(true, Scalar::I32, 16 + 4 * site);
        self.set(at);
        self.get(at);
        self.whole(-1);
        self.op(0x46);
        self.jump(0x0D, ask);
        // Where the two numbers are.
        self.get(ring);
        self.get(at);
        self.op(0x6A);
        self.set(at);
        match player {
            // The thing: its place and uses, the call's first two numbers.
            None => {
                for offset in [0, 8] {
                    self.whole(NUMBERS);
                    self.get(at);
                    self.memory(true, Scalar::F64, offset);
                    self.memory(false, Scalar::F64, offset);
                }
            }
            // The answer, lent for one player.
            Some(player) => {
                self.get(at);
                self.memory(true, Scalar::F64, 0);
                self.get(player);
                self.op(0x62);
                self.jump(0x0D, ask);
                self.whole(NUMBERS);
                self.get(at);
                self.memory(true, Scalar::F64, 8);
                self.memory(false, Scalar::F64, 0);
            }
        }
        self.jump(0x0C, found);
        self.close();
        Some(ring)
    }

    /// A call whose texts are all written in the code says the same each time: its site's
    /// number, made from what it says (`heap.rs`, `Data::site`), for the host to read its
    /// texts once and know them after (0 for none).
    /// A call with a text the step makes has a site too (since 16 Dec 2026), made from the
    /// call and its texts written in the code, each made text a mark of its own: the host
    /// keeps each text with its bytes and reads again only one whose bytes differ (a HUD's
    /// text that says what it said last step is read once), and resolves the names once.
    fn site(&mut self, op: u32, texts: &[Expr]) -> u32 {
        let mut said = op.to_le_bytes().to_vec();
        for text in texts {
            let Expr::Text(units) = text else {
                said.extend_from_slice(&u32::MAX.to_le_bytes());
                continue;
            };
            said.extend_from_slice(&(units.len() as u32).to_le_bytes());
            said.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
        }
        let site = if texts.is_empty() { 0 } else { self.data.site(said) };
        if site < 1 << (31 - ENGINE_SITE) {
            site
        } else {
            0
        }
    }

    /// The call's texts into its buffer, one after another, and the length of each. One
    /// written in the code is its code units, stored one by one. One the step made is a
    /// string of the arena (or of the persistent heap), copied: none stops the step, as
    /// .NET's library throws reading its length, and texts longer together than the buffer
    /// stop it with the buffer's own mark, before anything is copied.
    /// `last`: the last text, made and found already (a text's set, `engine`).
    fn said(&mut self, texts: &[Expr], last: Option<u32>) -> Result<(), String> {
        // Where each made text is, found (and held not to be none) before any is copied.
        let mut made = Vec::new();
        let mut written = 0;
        for (at, text) in texts.iter().enumerate() {
            match text {
                Expr::Text(units) => {
                    written += units.len() as i32;
                    made.push(None);
                }
                _ if at + 1 == texts.len() && last.is_some() => made.push(last),
                _ if self.kind_of(text)? == Some(Type::Str) => made.push(Some(self.pointer(text)?)),
                _ => return Err("a text of an `engine` call is not a string".to_owned()),
            }
        }
        // How many bytes of made texts have gone before, beside the units counted as written.
        let mut moved = None;
        if made.iter().any(Option::is_some) {
            let before = self.fresh(I32);
            self.whole(written);
            for local in made.iter().flatten() {
                self.get(*local);
                self.memory(true, Scalar::I32, 0);
                self.op(0x6A);
            }
            self.whole(ENGINE_UNITS as i32);
            self.op(0x4B);
            self.open(0x04, EMPTY);
            let line = self.line | crate::fusion::ENGINE_FULL;
            self.whole(line as i32);
            self.code.extend_from_slice(&[0x24, 0x00, 0x00]);
            self.close();
            // Set each time: a local keeps what it had the last time round a loop.
            self.whole(0);
            self.set(before);
            moved = Some(before);
        }
        let mut unit = 0;
        for (at, (text, made)) in texts.iter().zip(made).enumerate() {
            // The address this text begins at, less what `unit` adds as an offset.
            let begin = |writer: &mut Self| {
                writer.whole(TEXTS);
                if let Some(moved) = moved {
                    writer.get(moved);
                    writer.op(0x6A);
                }
            };
            self.whole(LENGTHS);
            match (text, made) {
                (Expr::Text(units), _) => {
                    self.whole(units.len() as i32);
                    self.memory(false, Scalar::I32, at as u32 * 4);
                    if units.len() >= super::heap::COPIED {
                        begin(self);
                        if unit > 0 {
                            self.whole(unit as i32 * 2);
                            self.op(0x6A);
                        }
                        self.copied(units);
                        unit += units.len() as u32;
                    } else {
                        for one in units {
                            begin(self);
                            self.whole(i32::from(*one));
                            self.memory(false, Scalar::Char, unit * 2);
                            unit += 1;
                        }
                    }
                }
                (_, Some(local)) => {
                    self.get(local);
                    self.memory(true, Scalar::I32, 0);
                    self.memory(false, Scalar::I32, at as u32 * 4);
                    begin(self);
                    if unit > 0 {
                        self.whole(unit as i32 * 2);
                        self.op(0x6A);
                    }
                    self.get(local);
                    self.whole(super::heap::ELEMENTS as i32);
                    self.op(0x6A);
                    self.get(local);
                    self.memory(true, Scalar::I32, 0);
                    self.whole(1);
                    self.op(0x74);
                    self.code.extend_from_slice(&[0xFC, 0x0A, 0x00, 0x00]);
                    let moved = moved.expect("a made text has a count of what went before");
                    self.get(moved);
                    self.get(local);
                    self.memory(true, Scalar::I32, 0);
                    self.whole(1);
                    self.op(0x74);
                    self.op(0x6A);
                    self.set(moved);
                }
                (_, None) => unreachable!("a text is written or made"),
            }
        }
        Ok(())
    }

    /// A number of the engine's answer to the call before.
    pub(super) fn out(&mut self, at: u32) {
        self.whole(NUMBERS);
        self.memory(true, Scalar::F64, at * 8);
    }

    pub(super) fn math(&mut self, which: u32, given: &[Expr]) -> Result<(), String> {
        self.whole(which as i32);
        for value in given {
            if self.kind_of(value)? != Some(Type::Scalar(Scalar::F64)) {
                return Err("the engine's maths are of a `double`".to_owned());
            }
            self.expr(value)?;
        }
        if given.len() == 1 {
            self.code.push(0x44);
            self.code.extend_from_slice(&0f64.to_le_bytes());
        }
        self.with(0x10, 1);
        self.asks = true;
        self.called.push((self.line, which, "maths"));
        Ok(())
    }
}
