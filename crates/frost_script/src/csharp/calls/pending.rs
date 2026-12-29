//! The write buffer of a step Fusion compiled: .NET's (`dotnet/lib/Writes.cs`), kept here.
//!
//! Under .NET a step's library writes some changes down (`Writes.Queue`, and `World.Set`
//! of names written in the code, `FieldSite.Set`) and hands them to the engine later: at a
//! read that must see them (`World.Placed`, `Bone`, `Screen.Project`, `Ray`) and when the
//! step ends. The engine refuses one only then: the read throws that refusal, where a
//! `catch (EngineError)` around it takes it, and the step's end fails with it. The changes
//! after the one refused are dropped ([`Calls::drain`]), and the line named is the one that
//! asked for it.
//!
//! A step Fusion compiled asks the engine each call as it comes, so the same rule is kept
//! here: what .NET's library would write down is written down as the same [`Record`], and
//! handed over by the same [`Calls::drain`] at the same moments. Every route a compiled
//! step takes (the native door, the page) answers through [`Calls::answer`], so every route
//! has it; a step .NET runs never sets it up.
use super::queue::Record;
#[cfg(feature = "fusion")]
use super::{component, default_of, Answer, Asked};
use super::{Calls, World};

/// What a compiled step has written down and not handed over yet.
#[derive(Default)]
pub(crate) struct Pending {
    /// While a step Fusion compiled runs.
    pub(crate) on: bool,
    records: Vec<Record>,
    #[cfg(feature = "fusion")]
    texts: Vec<u16>,
    /// The lists of numbers the step handed over for its next `Mesh.Make` or `Mesh.Rewrite`,
    /// one after another, each number its 32 bits in two units, low first; and whether the
    /// call being read is one that hands a list over (`sites.rs`, `RUN`).
    #[cfg(feature = "fusion")]
    pub(super) run: Vec<u16>,
    #[cfg(feature = "fusion")]
    pub(super) running: bool,
    /// The line of the change a read was refused for, until the next call: the line a
    /// step that stops on that refusal names, as .NET's names the change's.
    #[cfg(feature = "fusion")]
    pub(crate) refused: Option<u32>,
    /// The field key each site's `World.Set` or `World.Get` resolved to (`u32::MAX` for a
    /// site not yet resolved), four bytes a site, least first, as the module reads them: lent
    /// with its ring in one copy, as `FieldSite` keeps its own.
    #[cfg(feature = "fusion")]
    pub(super) keys: Vec<u8>,
    /// The step's order: what the next call or record of it is numbered.
    next: u32,
    /// The ring a page lends its module (a desktop lends one in the module's memory).
    pub(crate) ring: Vec<u8>,
    /// How many steps Fusion compiled have begun: a site's field key, held to its names once
    /// in a step, holds for the rest of it (`sites.rs`), as no schema changes while one runs.
    #[cfg(feature = "fusion")]
    pub(crate) steps: u64,
    /// The answers lent with the ring, each where its site's word in the table says
    /// (`sites.rs`, `Steady`), after the text area.
    #[cfg(feature = "fusion")]
    pub(super) steady: Vec<super::sites::Steady>,
}

/// The calls that hand over what is written down before they are answered (`Calls.cs`).
#[cfg(feature = "fusion")]
const FLUSHING: [i32; 4] = [26, 58, 59, 60];

/// How many records the ring a compiled step writes its sets into holds: more in one step
/// cross as before, each handed over in its order (`crossing` gathers the ring first).
pub(crate) const RING: usize = 256;
/// The ring's head: how many records it holds now, how many it can, how many keys its
/// table has, and where its records begin; the table follows, a key a site.
#[cfg(feature = "fusion")]
const HEAD: usize = 16;
/// A record as .NET's `WriteRecord` lays it out (`queue.rs`).
const RECORD: usize = 96;
/// How many units of text the ring's text area holds, after its records: how many it holds
/// and how many it can (a word each), then the units of the texts sets wrote down
/// (`emit/written.rs`), each as the write buffer's texts are (`queue.rs`, `texts`). A set whose
/// text does not fit is asked of the engine at once, after what the ring holds.
#[cfg(feature = "fusion")]
const TEXT_UNITS: usize = 4096;

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn number(bytes: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(bytes.get(at..at.checked_add(8)?)?.try_into().ok()?))
}

/// What a `World.Set` gives the engine (a number, a truth, a text) fits the field its key
/// names, as `FieldSite.Fits` says; one that does not is asked at once, for its sentence.
#[cfg(feature = "fusion")]
fn fits(key: u32, kind: f64, number: f64) -> bool {
    let whole = |least: f64, most: f64| {
        number.is_finite() && number == number.trunc() && (least..=most).contains(&number)
    };
    match (kind as u16, key >> 29) {
        (2, kind) => kind == 5,
        (1, kind) => kind == 4,
        (_, 0 | 2) => true,
        (_, 1) => whole(f64::from(i32::MIN), f64::from(i32::MAX)),
        (_, 3) => whole(0.0, f64::from(u32::MAX)),
        _ => false,
    }
}

/// A game on .NET has no sites (`sites.rs`, a step Fusion compiled's alone): its calls are
/// as they come, their texts read for the call alone, and no `World.Get` is read by a site.
#[cfg(not(feature = "fusion"))]
impl Calls {
    pub(crate) fn sited(&mut self, word: i32) -> i32 {
        word
    }

    pub(crate) fn given_at(&mut self, op: i32, units: &[u16], lengths: &[i32]) -> Option<Vec<String>> {
        Some(self.given(op, units, lengths))
    }

    pub(super) fn site_number(&mut self, _: &World, _: frost_core::Entity, _: &str, _: &str) -> Option<f64> {
        None
    }

    pub(super) fn site_found(&mut self, world: &World, name: &str) -> Option<frost_core::Entity> {
        world.named(name)
    }

    pub(super) fn site_key(&mut self, world: &World, component: &str, field: &str) -> Option<u32> {
        world.field_key(world.component(component)?, field)
    }
}

impl Calls {
    #[cfg(feature = "fusion")]
    /// How many bytes the ring a step is lent takes: its head, the sites' keys, its records.
    pub(crate) fn ring_bytes(&self) -> usize {
        (HEAD + self.pending.keys.len()).next_multiple_of(8)
            + RING * RECORD
            + 8
            + 2 * TEXT_UNITS
            + 16 * self.pending.steady.len()
    }

    #[cfg(feature = "fusion")]
    /// The ring as a step begins: empty, with the key of every `World.Set` site resolved so far
    /// (`u32::MAX` for one not yet), which the module looks its sites' up in, and each answer
    /// lent for the step ([`Calls::steadied`], which holds them to the world first), two
    /// numbers after the text area, where its site's word says.
    pub(crate) fn lend_ring(&mut self, ring: &mut [u8]) {
        let keys = &self.pending.keys;
        let records = (HEAD + keys.len()).next_multiple_of(8);
        for (at, value) in [0, RING, keys.len() / 4, records].into_iter().enumerate() {
            ring[at * 4..at * 4 + 4].copy_from_slice(&(value as u32).to_le_bytes());
        }
        ring[HEAD..HEAD + keys.len()].copy_from_slice(keys);
        let area = records + RING * RECORD;
        ring[area..area + 4].fill(0);
        ring[area + 4..area + 8].copy_from_slice(&(TEXT_UNITS as u32).to_le_bytes());
        let mut at = area + 8 + 2 * TEXT_UNITS;
        for lent in &self.pending.steady {
            let word = if lent.holds { at as u32 } else { u32::MAX };
            ring[HEAD + lent.site * 4..HEAD + lent.site * 4 + 4].copy_from_slice(&word.to_le_bytes());
            ring[at..at + 8].copy_from_slice(&lent.pair[0].to_le_bytes());
            ring[at + 8..at + 16].copy_from_slice(&lent.pair[1].to_le_bytes());
            at += 16;
        }
    }

    /// The key the call's site resolved, for the module to find with the ring from the next
    /// step on (`written.rs`, `emit/engine.rs`).
    #[cfg(feature = "fusion")]
    pub(super) fn lend_key(&mut self, key: u32) {
        let (keys, at) = (&mut self.pending.keys, self.site * 4);
        if keys.len() <= at {
            keys.resize(at + 4, 0xFF);
        }
        keys[at..at + 4].copy_from_slice(&key.to_le_bytes());
    }

    /// The records the step wrote into its ring since the last call, written down in the
    /// order they were asked, each numbered in the step's order; the ring is empty after.
    pub(crate) fn gather(&mut self, ring: &mut [u8]) -> Result<(), String> {
        let bad = || {
            "Fusion's compiled step wrote a change the engine cannot read: export the game again".to_owned()
        };
        let count = word(ring, 0).ok_or_else(bad)? as usize;
        if count == 0 {
            return Ok(());
        }
        let start = word(ring, 12).ok_or_else(bad)? as usize;
        if count > RING {
            return Err(bad());
        }
        // The texts of the sets, after what was written down before them.
        #[cfg(feature = "fusion")]
        let (base, used) = self.ring_texts(ring, start).ok_or_else(bad)?;
        for k in 0..count {
            let at = start + k * RECORD;
            let head = word(ring, at).ok_or_else(bad)?;
            let (op, kind) = ((head & 0xFFFF) as u16, (head >> 16) as u16);
            #[cfg(not(feature = "fusion"))]
            if op != 4 || kind > 1 {
                return Err(bad());
            }
            #[cfg(feature = "fusion")]
            if op != 4 || kind > 2 {
                return Err(bad());
            }
            let record = Record {
                op,
                kind,
                handle: word(ring, at + 4).ok_or_else(bad)?,
                place: number(ring, at + 8).ok_or_else(bad)?,
                uses: number(ring, at + 16).ok_or_else(bad)?,
                a: number(ring, at + 24).ok_or_else(bad)?,
                text: u32::MAX,
                line: word(ring, at + 52).ok_or_else(bad)?,
                order: self.pending.next,
                ..Record::default()
            };
            // A text begins inside what the area held; `queue.rs` reads it whole or refuses.
            #[cfg(feature = "fusion")]
            let record = match word(ring, at + 48).ok_or_else(bad)? {
                text if kind == 2 && (text as usize) < used => Record { text: base + text, ..record },
                _ if kind == 2 => return Err(bad()),
                _ => record,
            };
            self.pending.next += 1;
            self.pending.records.push(record);
        }
        ring[..4].fill(0);
        Ok(())
    }

    /// The units the ring's text area holds (`TEXT_UNITS`), written down after the step's
    /// texts so far, the area emptied: where they begin among those, and how many they are.
    #[cfg(feature = "fusion")]
    fn ring_texts(&mut self, ring: &mut [u8], records: usize) -> Option<(u32, usize)> {
        let area = records.checked_add(RING * RECORD)?;
        let used = word(ring, area)? as usize;
        let units = ring.get(area + 8..area + 8 + 2 * used).filter(|_| used <= TEXT_UNITS)?;
        let base = self.pending.texts.len() as u32;
        self.pending.texts.extend(units.as_chunks::<2>().0.iter().map(|two| u16::from_le_bytes(*two)));
        ring[area..area + 4].fill(0);
        Some((base, used))
    }

    /// A compiled step's call of the engine: what its ring holds is written down first, and
    /// the call is numbered after it.
    pub(crate) fn crossing(&mut self, ring: &mut [u8]) -> Result<(), String> {
        self.gather(ring)?;
        self.order = self.pending.next;
        self.pending.next += 1;
        Ok(())
    }

    /// A call from the page numbered: one of a step Fusion compiled by the host, after
    /// what its ring (the page's own) holds; .NET's library numbers its own (`given`).
    pub(crate) fn numbered(&mut self, given: f64) -> Result<(), String> {
        if !self.pending.on {
            self.order = given as u32;
            return Ok(());
        }
        let mut ring = std::mem::take(&mut self.pending.ring);
        let crossed = self.crossing(&mut ring);
        self.pending.ring = ring;
        crossed
    }

    /// A page's ring as a step begins ([`Calls::lend_ring`]), and its address.
    #[cfg(all(feature = "fusion", not(feature = "fusion-native")))]
    pub(crate) fn ring_here(&mut self, world: &World) -> usize {
        let mut ring = std::mem::take(&mut self.pending.ring);
        ring.resize(self.ring_bytes(), 0);
        self.steadied(world);
        self.lend_ring(&mut ring);
        let at = ring.as_mut_ptr() as usize;
        self.pending.ring = ring;
        at
    }

    /// [`Calls::end_pending`] on a page.
    #[cfg(all(feature = "fusion", not(feature = "fusion-native")))]
    pub(crate) fn end_pending_here(&mut self, world: &World, result: i32) -> i32 {
        let mut ring = std::mem::take(&mut self.pending.ring);
        let gathered = self.gather(&mut ring);
        let ended = self.end_pending(world, result, gathered);
        self.pending.ring = ring;
        ended
    }

    /// A step Fusion compiled begins: what it asks to change is written down from now on.
    #[cfg(feature = "fusion")]
    pub(crate) fn begin_pending(&mut self) {
        self.pending.records.clear();
        self.pending.texts.clear();
        #[cfg(feature = "fusion")]
        self.pending.run.clear();
        (self.pending.on, self.pending.refused, self.pending.next) = (true, None, 0);
        self.pending.steps += 1;
    }

    /// The step ended with `result` (0, or a stop), and what its ring still held was
    /// `gathered` ([`Calls::gather`]): what is written down is handed over, and a refusal
    /// of it is how the step ends, whatever it ended with, as under .NET (`dotnet.rs`,
    /// `finished`).
    #[cfg(feature = "fusion")]
    pub(crate) fn end_pending(&mut self, world: &World, result: i32, gathered: Result<(), String>) -> i32 {
        if let Err(message) = gathered {
            self.failure = message;
            self.pending.on = false;
            return -(crate::fusion::ENGINE_REFUSED as i32);
        }
        let ended = match self.hand_over(world) {
            Ok(()) => result,
            Err(line) => {
                self.pending.refused = Some(line);
                -((line | crate::fusion::ENGINE_REFUSED) as i32)
            }
        };
        self.pending.on = false;
        ended
    }

    /// A compiled step's call, when it is one .NET's library writes down or one that hands
    /// that over first, or a read by a site's key (no call of .NET's, so never written down);
    /// `None` for any other, which is answered as it comes.
    #[cfg(feature = "fusion")]
    pub(super) fn pend(
        &mut self,
        world: &World,
        op: i32,
        numbers: &mut [f64],
        texts: &[String],
        line: u32,
    ) -> Option<Asked> {
        // A read by a site's key (`sites.rs`): the number and 1, or 0 for the call to be
        // asked by its names. A page's columns are lent in place, so none is the step's copy.
        if op == super::sites::READ {
            let read = self.read(world, [numbers[0], numbers[1], numbers[2]]);
            numbers[..2].copy_from_slice(&[read.unwrap_or(0.0), f64::from(u8::from(read.is_some()))]);
            return Some(Ok(Answer::Numbers));
        }
        // A list of numbers for the call after it, kept as it was read (`sites.rs`).
        if op == super::sites::RUN {
            return Some(Ok(Answer::Numbers));
        }
        if !self.pending.on {
            return None;
        }
        self.pending.refused = None;
        if FLUSHING.contains(&op) {
            let refused = self.hand_over(world).err()?;
            self.pending.refused = Some(refused);
            return Some(Err(self.failure.clone()));
        }
        self.written_down(world, op, numbers, texts, line).map(|written| written.map(|()| Answer::Numbers))
    }

    /// Hands over what is written down, through the drain .NET's records go through. A
    /// refusal leaves its sentence in `failure` and gives the line that asked.
    #[cfg(feature = "fusion")]
    fn hand_over(&mut self, world: &World) -> Result<(), u32> {
        if self.pending.records.is_empty() {
            return Ok(());
        }
        let (mut records, mut texts) =
            (std::mem::take(&mut self.pending.records), std::mem::take(&mut self.pending.texts));
        // Answered as it comes while it drains: nothing is written down again.
        self.pending.on = false;
        let failed = self.drain(world, &records, &texts);
        self.pending.on = true;
        let line = usize::try_from(failed - 1).ok().map(|at| records[at].line);
        records.clear();
        texts.clear();
        (self.pending.records, self.pending.texts) = (records, texts);
        line.map_or(Ok(()), Err)
    }

    /// Writes the call down as `Writes.Queue` and `FieldSite.Set` would, or `None` where
    /// they ask at once. What they check at once is checked here at once, with the
    /// sentence the engine would give them (`Some(Err(..))`).
    #[cfg(feature = "fusion")]
    fn written_down(
        &mut self,
        world: &World,
        op: i32,
        n: &mut [f64],
        texts: &[String],
        line: u32,
    ) -> Option<Result<(), String>> {
        let mut record =
            Record { op: op as u16, line, order: self.order, text: u32::MAX, ..Record::default() };
        match op {
            // `World.Set` with the component and the field written in the code (the walk
            // marks it with number 13), of a value the field takes.
            4 if n[13] != 0.0 => {
                let key = self.field_key_of(world, texts.first()?, texts.get(1)?)?;
                if !fits(key, n[2], n[3]) {
                    return None;
                }
                (record.kind, record.handle, record.place, record.uses, record.a) =
                    (n[2] as u16, key, n[0], n[1], n[3]);
                if record.kind == 2 {
                    record.text = self.written_texts(texts.get(2..3)?);
                }
            }
            // Each component named is known at once; the rest is the engine's later.
            5 => {
                if let Some(Err(message)) =
                    texts.iter().skip(1).map(|name| component(world, name)).find(Result::is_err)
                {
                    return Some(Err(message));
                }
            }
            7 | 21 | 34 => {}
            // A mesh: its lists after its name, as `Writes.Mesh` lays the record out (`mesh.rs`).
            88 | 89 => {
                record.text = self.written_texts(texts);
                record.handle = self.pending.texts.len() as u32;
                (record.a, record.b, record.c, record.d, record.e) = (n[0], n[1], n[2], n[3], n[4]);
                let Pending { texts, run, .. } = &mut self.pending;
                texts.append(run);
                self.pending.records.push(record);
                return Some(Ok(()));
            }
            // A timer needs the game to have `Tween`, a time and a name; a burst a count
            // from 1 to 4096; a place a game in 3D. Otherwise it is asked at once.
            69 if world.component("Tween").is_none()
                || !(n[2].is_finite() && n[2] > 0.0)
                || texts.first()?.is_empty() =>
            {
                return None
            }
            52 if !((1.0..=4096.0).contains(&n[2]) && n[2] == n[2].trunc()) => return None,
            33 if world.component("Transform").is_none_or(|part| default_of(world, part, "qw").is_err()) => {
                return None
            }
            69 | 52 | 33 => {}
            _ => return None,
        }
        if op != 4 {
            record.text = self.written_texts(texts);
            record.handle = self.coming;
            if !matches!(op, 5 | 21) {
                (record.place, record.uses) = (n[0], n[1]);
            }
            if matches!(op, 7 | 52 | 69) {
                record.a = n[2];
            }
            if matches!(op, 7 | 69) {
                record.b = n[3];
            }
            if op == 33 {
                (record.a, record.b, record.c, record.d, record.e, record.f, record.g) =
                    (n[2], n[3], n[4], n[5], n[6], n[7], n[8]);
            }
        }
        self.pending.records.push(record);
        // What makes a thing gives the thing to come at once.
        if matches!(op, 5 | 52 | 69) {
            self.coming += 1;
            (n[0], n[1]) = (-f64::from(self.coming), 0.0);
        }
        Some(Ok(()))
    }

    /// Texts as `Writes.Text` lays them out: a count, then each one's length and units,
    /// every count two units, low first. No text is none.
    #[cfg(feature = "fusion")]
    fn written_texts(&mut self, given: &[String]) -> u32 {
        let pending = &mut self.pending;
        if given.is_empty() {
            return u32::MAX;
        }
        let start = pending.texts.len() as u32;
        let word = |texts: &mut Vec<u16>, value: usize| texts.extend([value as u16, (value >> 16) as u16]);
        word(&mut pending.texts, given.len());
        for text in given {
            let at = pending.texts.len();
            word(&mut pending.texts, 0);
            // A site's text is its units as the call lent them (`sites.rs`): no encoding.
            match self.sites.get(self.site).and_then(Option::as_ref).and_then(|site| site.units_of(text)) {
                Some(units) => {
                    pending.texts.extend(units.as_chunks::<2>().0.iter().map(|two| u16::from_le_bytes(*two)))
                }
                None => pending.texts.extend(text.encode_utf16()),
            }
            let units = pending.texts.len() - at - 2;
            pending.texts[at..at + 2].copy_from_slice(&[units as u16, (units >> 16) as u16]);
        }
        start
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a module writes into its ring is written down before the call that finds it,
    /// in the order asked, each numbered before that call; a record the engine cannot read
    /// is refused.
    #[cfg(feature = "fusion")]
    #[test]
    fn the_ring_is_written_down_before_the_call_that_finds_it() {
        let mut calls = Calls::default();
        calls.pending.keys = [u32::MAX, 7 << 16].iter().flat_map(|key| key.to_le_bytes()).collect();
        calls.begin_pending();
        let mut ring = vec![0xAB; calls.ring_bytes()];
        calls.lend_ring(&mut ring);
        assert_eq!(&ring[..20], &[0, 0, 0, 0, 0, 1, 0, 0, 2, 0, 0, 0, 24, 0, 0, 0, 255, 255, 255, 255]);
        // Two records, as `fusion/emit/written.rs` writes them.
        for (k, (kind, value)) in [(0u32, 2.5f64), (1, 1.0)].into_iter().enumerate() {
            let at = 24 + k * RECORD;
            ring[at..at + 4].copy_from_slice(&(4 | kind << 16).to_le_bytes());
            ring[at + 4..at + 8].copy_from_slice(&(7u32 << 16).to_le_bytes());
            ring[at + 24..at + 32].copy_from_slice(&value.to_le_bytes());
            ring[at + 52..at + 56].copy_from_slice(&(30 + k as u32).to_le_bytes());
        }
        ring[..4].copy_from_slice(&2u32.to_le_bytes());
        calls.crossing(&mut ring).unwrap();
        let written: Vec<_> =
            calls.pending.records.iter().map(|r| (r.op, r.kind, r.a, r.line, r.order, r.text)).collect();
        assert_eq!(written, [(4, 0, 2.5, 30, 0, u32::MAX), (4, 1, 1.0, 31, 1, u32::MAX)]);
        assert_eq!((calls.order, &ring[..4]), (2, &[0u8; 4][..]));
        // Nothing new: the next call is the next number.
        calls.crossing(&mut ring).unwrap();
        assert_eq!((calls.order, calls.pending.records.len()), (3, 2));
        ring[..4].copy_from_slice(&1u32.to_le_bytes());
        ring[24] = 5;
        assert!(calls.crossing(&mut ring).is_err());
    }

    /// The lists a step hands over one after another are the next mesh's, laid out after its
    /// name as .NET's library lays them out, whichever way the call comes (a desktop's reads the
    /// memory's bytes, a page's the units); none is left for a later one.
    #[cfg(feature = "fusion")]
    #[test]
    fn lists_handed_over_are_the_next_mesh_s() {
        use super::super::sites::RUN;
        let world = World::new();
        let mut calls = Calls::default();
        calls.begin_pending();
        let floats = [1.5f32, -2.0, 3.0].map(f32::to_bits);
        let units = |words: &[u32]| -> Vec<u16> {
            words.iter().flat_map(|word| [*word as u16, (*word >> 16) as u16]).collect()
        };
        let hand = |calls: &mut Calls, words: &[u32], page: bool| {
            let op = calls.sited(RUN);
            let (units, length) = (units(words), 2 * words.len() as i32);
            let given = if page {
                calls.given_at(op, &units, &[length]).unwrap()
            } else {
                let bytes: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
                calls.texts(&length.to_le_bytes(), &bytes).unwrap()
            };
            assert!(given.is_empty());
            assert!(calls.answer(&world, None, op, &mut [0.0; 16], &given, 0).is_ok());
        };
        hand(&mut calls, &floats, false);
        hand(&mut calls, &[0, 1, 2], true);
        let mut numbers = [0.0; 16];
        (numbers[0], numbers[1]) = (3.0, 3.0);
        calls.sited(88);
        assert!(calls.answer(&world, None, 88, &mut numbers, &["road".to_owned()], 9).is_ok());
        let record = calls.pending.records[0];
        let lists = calls.pending.texts[record.handle as usize..].to_vec();
        assert_eq!((record.op, record.a, record.b, record.c, record.line), (88, 3.0, 3.0, 0.0, 9));
        assert_eq!(lists, units(&[floats[0], floats[1], floats[2], 0, 1, 2]));
        assert!(calls.pending.run.is_empty());
    }

    #[test]
    fn a_value_fits_a_field_as_field_site_says() {
        // Kinds of key: 0 f32, 1 i32, 2 f64, 3 u32, 4 bool, 5 text.
        let key = |kind: u32| kind << 29;
        assert!(fits(key(0), 0.0, 0.5) && fits(key(2), 0.0, f64::NAN));
        assert!(fits(key(1), 0.0, -3.0) && !fits(key(1), 0.0, 0.5) && !fits(key(1), 0.0, 3e9));
        assert!(fits(key(3), 0.0, 3e9) && !fits(key(3), 0.0, -1.0) && !fits(key(3), 0.0, f64::INFINITY));
        assert!(
            fits(key(4), 1.0, 0.0)
                && !fits(key(4), 0.0, 1.0)
                && fits(key(5), 2.0, 0.0)
                && !fits(key(0), 2.0, 0.0)
        );
    }
}
