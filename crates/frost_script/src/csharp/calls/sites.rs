//! A call's target, resolved once for each place in a module Fusion compiled that asks the
//! engine (`fusion/emit/engine.rs`: such a call's first word carries its site's number above
//! the call's own). A site keeps the texts its calls gave, with the bytes they were read
//! from, and what they resolved to: the field key a `World.Set` or a `World.Get` named, the
//! thing a `World.Find` found. A later call whose bytes are those is given the strings kept,
//! with nothing decoded, nothing allocated and no name looked up again. A site whose texts the
//! step makes may give several (a loop over a list of field names, a `Find` of a name a method
//! was handed): it keeps up to [`MEMO`] of them, each with what it resolved to. A key is held
//! each time to the names it was resolved from (`World::field_at_key`), once a step; a thing
//! found is found again when the world's names changed (`World::names_version`). A set's key
//! is lent to the module, which writes that site's later sets down itself (`pending.rs`).
//! Every check is on what the call gives and what the world is, never on the site's number
//! alone: a site's number is made from what it says (`fusion/emit/heap.rs`, `Data::site`),
//! so two that say different things may share one, and that is slower, never answered
//! wrongly. A call with no site (every call .NET makes) is read as it always was.

use std::rc::Rc;

use frost_core::{Entity, World};

use super::Calls;

const SITE: u32 = crate::fusion::ENGINE_SITE;
/// [`crate::fusion::ENGINE_STEADY`], beside a call's number.
const STEADY: i32 = crate::fusion::ENGINE_STEADY as i32;
/// [`crate::fusion::ENGINE_READ`], as a call's number.
pub(crate) const READ: i32 = crate::fusion::ENGINE_READ as i32;
/// [`crate::fusion::ENGINE_RUN`], as a call's number.
pub(crate) const RUN: i32 = crate::fusion::ENGINE_RUN as i32;
/// How many different sets of names a site keeps, each with what it resolved to.
const MEMO: usize = 16;

/// What the calls from a site gave and what each resolved to, and which the last call gave.
pub(crate) struct Site {
    said: Vec<Said>,
    at: usize,
}

/// One set of texts a site's call gave, and what it resolved to.
pub(crate) struct Said {
    /// Each text's units, as the bytes the call lent.
    lent: Vec<Vec<u8>>,
    /// The same as the call lent them: the texts' lengths' bytes, and all their units one
    /// after the other, which a later call's are held to in two comparisons.
    lengths: Vec<u8>,
    units: Vec<u8>,
    texts: Rc<[String]>,
    /// The field key a `World.Set` or a `World.Get` of these names resolved to.
    key: Option<u32>,
    /// The step (`Pending::steps`) the key was last held to the names in: for the rest of
    /// that step it is not held again, as no schema changes while a step runs. 0 for none.
    held: u64,
    /// The thing a `World.Find` of this name found (or none), and the version of the world's
    /// names it was found in.
    found: Option<(u64, Option<Entity>)>,
}

impl Said {
    fn new(units: &[u8], spans: &[std::ops::Range<usize>], lengths: &[u8]) -> Said {
        let lent: Vec<Vec<u8>> = spans.iter().map(|span| units[span.clone()].to_vec()).collect();
        let texts = lent.iter().map(|bytes| decoded(bytes)).collect();
        let units = lent.concat();
        Said { lent, lengths: lengths.to_vec(), units, texts, key: None, held: 0, found: None }
    }

    /// Whether a call lent these very bytes.
    fn is(&self, lengths: &[u8], units: &[u8]) -> bool {
        lengths == &self.lengths[..] && units.get(..self.units.len()) == Some(&self.units[..])
    }

    /// Whether a call's names (its first two texts, which a key or a thing is resolved from)
    /// are these.
    fn names(&self, units: &[u8], spans: &[std::ops::Range<usize>]) -> bool {
        self.lent.len() == spans.len()
            && self.lent.iter().zip(spans).take(2).all(|(lent, span)| lent[..] == units[span.clone()])
    }

    /// The call's texts read in place of these, each that differs in its own room, when no
    /// answer still holds the strings kept (a HUD's text that changes is read with nothing
    /// allocated). What was resolved goes when a name differs. False when it cannot be done.
    fn reread(&mut self, units: &[u8], spans: &[std::ops::Range<usize>], lengths: &[u8]) -> bool {
        if self.lent.len() != spans.len() {
            return false;
        }
        let Some(texts) = Rc::get_mut(&mut self.texts) else { return false };
        for (at, ((span, lent), text)) in spans.iter().zip(&mut self.lent).zip(texts.iter_mut()).enumerate() {
            let bytes = &units[span.clone()];
            if bytes != &lent[..] {
                if at < 2 {
                    (self.key, self.held, self.found) = (None, 0, None);
                }
                lent.clear();
                lent.extend_from_slice(bytes);
                text.clear();
                let units = bytes.as_chunks::<2>().0.iter().map(|two| u16::from_le_bytes(*two));
                text.extend(
                    char::decode_utf16(units).map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER)),
                );
            }
        }
        // The same lengths: the units are where they were (one copy of them all).
        if lengths == &self.lengths[..] {
            let all = self.units.len();
            self.units.copy_from_slice(&units[..all]);
        } else {
            self.lengths.clear();
            self.lengths.extend_from_slice(lengths);
            self.units.clear();
            for lent in &self.lent {
                self.units.extend_from_slice(lent);
            }
        }
        true
    }
}

/// An answer that holds for a whole step, lent with the ring (`pending.rs`, `lend_ring`):
/// a `World.Find`'s thing while the world's names are as they were, an `Input.Get`'s or
/// `Held`'s for one player, read again as each step begins.
pub(crate) struct Steady {
    pub(super) site: usize,
    op: i32,
    name: String,
    /// The version of the world's names a thing was found in.
    version: u64,
    /// The thing's place and uses, or the player and the answer.
    pub(super) pair: [f64; 2],
    /// Whether it holds this step.
    pub(super) holds: bool,
}

/// A call's texts: kept for its site, or read for this call alone.
pub(crate) enum Given {
    Kept(Rc<[String]>),
    Read(Vec<String>),
}

impl std::ops::Deref for Given {
    type Target = [String];
    fn deref(&self) -> &[String] {
        match self {
            Given::Kept(texts) => texts,
            Given::Read(texts) => texts,
        }
    }
}

/// A text of its units' bytes, two a unit, low first.
fn decoded(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|two| u16::from_le_bytes(*two)).collect();
    String::from_utf16_lossy(&units)
}

impl Site {
    /// The units, as the call lent them, of a text the last call's set keeps: `text` is one
    /// of its own strings (the same string, not an equal one), read from those very units.
    pub(super) fn units_of(&self, text: &String) -> Option<&[u8]> {
        let said = self.said.get(self.at)?;
        let at = said.texts.iter().position(|kept| std::ptr::eq(kept, text))?;
        said.lent.get(at).map(Vec::as_slice)
    }
}

impl Calls {
    /// A call's first word: the call it is, and the site it is made from (0 for none), which
    /// the call's answer may use until the next call.
    pub(crate) fn sited(&mut self, word: i32) -> i32 {
        self.site = usize::try_from(word >> SITE).unwrap_or(0);
        let op = word & ((1 << SITE) - 1);
        self.steady = op & STEADY != 0;
        self.pending.running = op == RUN;
        op & !STEADY
    }

    /// Lets go of every site's texts, keys and lent answers: a module whose sites are others.
    pub(crate) fn forget_sites(&mut self) {
        self.sites.clear();
        self.pending.keys.clear();
        self.pending.steady.clear();
    }

    /// The answer of a call marked [`STEADY`] (a `World.Find` of a name written in the code,
    /// an `Input.Get` or `Held` of an action written in the code; 0 for none), lent to the
    /// module with the ring from the next step on ([`Calls::steadied`]): the thing's place and
    /// uses, or the player and the answer.
    pub(super) fn lend_steady(&mut self, world: &World, op: i32, name: &str, pair: [f64; 2]) {
        if !self.steady || self.site == 0 {
            return;
        }
        let (site, version) = (self.site, if op == 1 { world.names_version() } else { 0 });
        let lent = &mut self.pending.steady;
        let at = lent.iter().position(|lent| lent.site == site).unwrap_or_else(|| {
            lent.push(Steady { site, op, name: String::new(), version: 0, pair, holds: false });
            lent.len() - 1
        });
        let lent = &mut lent[at];
        (lent.op, lent.version, lent.pair, lent.holds) = (op, version, pair, true);
        if lent.name != name {
            name.clone_into(&mut lent.name);
        }
        // The module finds where the answer is by the site's word in the table.
        let keys = &mut self.pending.keys;
        if keys.len() < site * 4 + 4 {
            keys.resize(site * 4 + 4, 0xFF);
        }
    }

    /// As a step begins, each answer lent holds again: a thing is found again when the world's
    /// names changed, an input is read for this step. One that cannot be (a player or an
    /// action the game no longer has) is not lent, and the call is asked by its names.
    pub(crate) fn steadied(&mut self, world: &World) {
        let mut lent = std::mem::take(&mut self.pending.steady);
        for lent in &mut lent {
            lent.holds = match lent.op {
                1 => {
                    let version = world.names_version();
                    if lent.version != version {
                        let found = world.named(&lent.name).map(super::Target::Real);
                        (lent.pair, lent.version) = (super::numbers_of(found), version);
                    }
                    true
                }
                op => self.input(op, lent.pair[0], &lent.name).map(|answer| lent.pair[1] = answer).is_ok(),
            };
        }
        self.pending.steady = lent;
    }

    /// What the call [`Calls::texts`] read last gave, of its site: none for a call with no site.
    fn kept_now(&mut self) -> Option<&mut Said> {
        let site = self.sites.get_mut(self.site).and_then(Option::as_mut).filter(|_| self.site != 0)?;
        site.said.get_mut(site.at)
    }

    /// The texts of the call [`Calls::sited`] began: `lengths`, the bytes of their lengths
    /// (each four, least first), and `units`, the bytes from where their units begin (as far
    /// as the memory goes). Of a site, the texts are held to the bytes each set it keeps was
    /// read from, the last call's first, and read again only when none is those. None when a
    /// length is below 0 or the units run past the memory.
    pub(crate) fn texts(&mut self, lengths: &[u8], units: &[u8]) -> Option<Given> {
        let site = self.site;
        // Numbers, not text: kept as they are for the call after (`mesh.rs`).
        if self.pending.running {
            let long = i32::from_le_bytes(*lengths.as_chunks::<4>().0.first()?);
            let units = units.get(..usize::try_from(long).ok()?.checked_mul(2)?)?;
            self.pending.run.extend(units.as_chunks::<2>().0.iter().map(|two| u16::from_le_bytes(*two)));
            return Some(Given::Read(Vec::new()));
        }
        // The same bytes as a call before: the strings kept, nothing allocated. The last
        // call's first, then the one after it (a loop over a list of names), then the rest.
        if let Some(Some(kept)) = self.sites.get_mut(site) {
            let last = [kept.at, kept.at + 1].into_iter().chain(0..kept.said.len());
            if let Some(at) =
                last.into_iter().find(|at| kept.said.get(*at).is_some_and(|said| said.is(lengths, units)))
            {
                kept.at = at;
                return Some(Given::Kept(Rc::clone(&kept.said[at].texts)));
            }
        }
        let mut spans = Vec::with_capacity(lengths.len() / 4);
        let mut at = 0usize;
        for length in lengths.as_chunks::<4>().0 {
            let length = usize::try_from(i32::from_le_bytes(*length)).ok()?;
            let end = at.checked_add(length.checked_mul(2)?)?;
            units.get(at..end)?;
            spans.push(at..end);
            at = end;
        }
        if site == 0 {
            return Some(Given::Read(spans.into_iter().map(|span| decoded(&units[span])).collect()));
        }
        if self.sites.len() <= site {
            self.sites.resize_with(site + 1, || None);
        }
        let kept = self.sites[site].get_or_insert_with(|| Site { said: Vec::new(), at: 0 });
        // The same names with another text (a HUD's that changed): that set read again in place.
        // Other names: another set, while the site keeps fewer than `MEMO`, else in place of the
        // last call's.
        let named = std::iter::once(kept.at)
            .chain(0..kept.said.len())
            .find(|at| kept.said.get(*at).is_some_and(|said| said.names(units, &spans)));
        let at = match named {
            Some(at) => at,
            None if kept.said.len() < MEMO => {
                kept.said.push(Said::new(units, &spans, lengths));
                kept.said.len() - 1
            }
            None => kept.at.min(kept.said.len() - 1),
        };
        kept.at = at;
        let said = &mut kept.said[at];
        if !said.is(lengths, units) && !said.reread(units, &spans, lengths) {
            *said = Said::new(units, &spans, lengths);
        }
        Some(Given::Kept(Rc::clone(&said.texts)))
    }

    /// [`Calls::texts`] of units and lengths a caller lent as numbers (the page's
    /// `_frost_cs_call`); a call with no site is read by [`Calls::given`], as ever.
    pub(crate) fn given_at(&mut self, op: i32, units: &[u16], lengths: &[i32]) -> Option<Given> {
        if self.site == 0 && !self.pending.running {
            return Some(Given::Read(self.given(op, units, lengths)));
        }
        let mut bytes = std::mem::take(&mut self.lent);
        bytes.clear();
        bytes.extend(lengths.iter().flat_map(|length| length.to_le_bytes()));
        let at = bytes.len();
        bytes.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
        let given = self.texts(&bytes[..at], &bytes[at..]);
        self.lent = bytes;
        if given.is_none() {
            self.failure = "a call's texts were not whole: export the game again".to_owned();
        }
        given
    }

    /// The field key of `component` and `field`: the one this call's site resolved, while
    /// the world still names it so; else looked up by name, and kept for the site.
    pub(super) fn field_key_of(&mut self, world: &World, component: &str, field: &str) -> Option<u32> {
        let key = self.site_key(world, component, field)?;
        // The module writes the site's later sets down itself, with this key (`pending.rs`).
        if self.site != 0 {
            self.lend_key(key);
        }
        Some(key)
    }

    /// A `World.Get` from a site: the number read by the field key the site resolved, with
    /// no component or field looked up by name again. None for a call with no site, a
    /// truth (the step's copy may hold it), a text, or a thing without the part, which go
    /// the way they went (`calls.rs`).
    pub(super) fn site_number(
        &mut self,
        world: &World,
        entity: Entity,
        component: &str,
        field: &str,
    ) -> Option<f64> {
        if self.site == 0 {
            return None;
        }
        let key = self.site_key(world, component, field).filter(|key| key >> 29 < 4)?;
        // The module reads the site's later numbers by this key itself (`READ`).
        self.lend_key(key);
        world.number_at_key(entity, key)
    }

    /// A `World.Find` from a site: the thing its name names, found once while the world's
    /// names are as they were (`World::names_version`, which no step changes while it runs),
    /// with no name looked up again. A call with no site looks it up.
    pub(super) fn site_found(&mut self, world: &World, name: &str) -> Option<Entity> {
        let version = world.names_version();
        let Some(said) = self.kept_now() else { return world.named(name) };
        match said.found {
            Some((at, thing)) if at == version => thing,
            _ => {
                let thing = world.named(name);
                said.found = Some((version, thing));
                thing
            }
        }
    }

    /// A `World.Get` from a site whose key the module was lent ([`READ`]): `numbers` are the
    /// thing's place and uses and the key. The number the key names, or none, for the call
    /// to be asked by its names: a key that no longer names the site's texts (held to them
    /// once a step, as [`Calls::site_key`] holds its own), a thing that is gone or one
    /// without the part. A part the step is lent is read as any other: the step writes the
    /// world's own columns. As .NET's `FieldSite.Get`, this is no call in the step's order
    /// and changes nothing.
    pub(crate) fn read(&mut self, world: &World, numbers: [f64; 3]) -> Option<f64> {
        let [place, uses, key] = numbers;
        let (key, step) = (key as u32, self.pending.steps);
        let site = self.kept_now()?;
        if site.held != step || step == 0 || site.key != Some(key) {
            let [component, name, ..] = &site.texts[..] else { return None };
            let (part, field) = world.field_at_key(key)?;
            if field.name != *name || world.schema(part).name() != component {
                return None;
            }
            (site.key, site.held) = (Some(key), step);
        }
        if key >> 29 >= 4 {
            return None;
        }
        match super::thing(world, place, uses)? {
            super::Target::Real(entity) => world.number_at_key(entity, key),
            super::Target::Coming(_) => None,
        }
    }

    /// The field key of `component` and `field`: the one this call's site resolved, while
    /// the world still names it so; else looked up by name, and kept for the site. What a
    /// `World.Get` reads by (`calls.rs`), and a `World.Set` whose names the step made is
    /// written by, which no set of the module's is told.
    pub(super) fn site_key(&mut self, world: &World, component: &str, field: &str) -> Option<u32> {
        let step = self.pending.steps;
        let site = self.kept_now();
        // Held to the names once a step: a step's site gave these names (`texts`, which lets
        // go of what it held when they differ), and the world's schema does not change
        // while the step runs.
        if let Some(key) =
            site.as_ref().filter(|site| site.held == step && step != 0).and_then(|site| site.key)
        {
            return Some(key);
        }
        let kept = site.as_ref().and_then(|site| site.key).filter(|key| {
            world
                .field_at_key(*key)
                .is_some_and(|(part, known)| known.name == field && world.schema(part).name() == component)
        });
        let key = match kept {
            Some(key) => key,
            None => world.field_key(world.component(component)?, field)?,
        };
        if let Some(site) = site {
            (site.key, site.held) = (Some(key), step);
        }
        Some(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(lengths: &[i32], units: &str) -> (Vec<u8>, Vec<u8>) {
        let lengths = lengths.iter().flat_map(|length| length.to_le_bytes()).collect();
        (lengths, units.encode_utf16().flat_map(|unit| unit.to_le_bytes()).collect())
    }

    #[test]
    fn a_site_reads_its_texts_once_and_again_only_when_they_differ() {
        let mut calls = Calls::default();
        assert_eq!(calls.sited(4 | 3 << super::SITE), 4);
        let (lengths, units) = bytes(&[9, 1], "Transformx and more");
        let first = calls.texts(&lengths, &units).unwrap();
        assert!(matches!(first, Given::Kept(_)) && *first == ["Transform", "x"]);
        let again = calls.texts(&lengths, &units).unwrap();
        assert!(
            matches!(&again, Given::Kept(kept) if Rc::ptr_eq(kept, match &first { Given::Kept(k) => k, _ => unreachable!() }))
        );
        // The same site lending other bytes is read again, and kept so.
        let (lengths, units) = bytes(&[9, 1], "Transformy");
        assert_eq!(*calls.texts(&lengths, &units).unwrap(), ["Transform", "y"]);
        // Two calls that say different things under one number (sites are numbered by what
        // they say, so two may share one): each is answered with its own texts, every time.
        for _ in 0..3 {
            for (lent, said) in [("Transformx", ["Transform", "x"]), ("Scorepts", ["Score", "pts"])] {
                calls.sited(4 | 3 << SITE);
                let (lengths, units) = bytes(&[said[0].len() as i32, said[1].len() as i32], lent);
                assert_eq!(*calls.texts(&lengths, &units).unwrap(), said);
            }
        }
        // A site with a text the step made: each text is held to its own bytes, and only
        // one whose bytes differ is read again; the same bytes again are the strings kept.
        calls.sited(4 | 5 << SITE);
        let (lengths, units) = bytes(&[4, 4, 5], "TexttextSCORE");
        let first = calls.texts(&lengths, &units).unwrap();
        let (lengths, units) = bytes(&[4, 4, 5], "TexttextLIVES");
        let changed = calls.texts(&lengths, &units).unwrap();
        assert_eq!(*changed, ["Text", "text", "LIVES"]);
        assert_eq!(*first, ["Text", "text", "SCORE"]);
        let again = calls.texts(&lengths, &units).unwrap();
        assert!(matches!((&changed, &again), (Given::Kept(a), Given::Kept(b)) if Rc::ptr_eq(a, b)));
        let (lengths, units) = bytes(&[4, 5, 4], "TexttextsLIVE");
        assert_eq!(*calls.texts(&lengths, &units).unwrap(), ["Text", "texts", "LIVE"]);
        // No site: read for the call alone; a length below 0 is refused.
        calls.sited(4);
        assert!(matches!(calls.texts(&lengths, &units), Some(Given::Read(_))));
        assert!(calls.texts(&bytes(&[-1], "").0, &[]).is_none());
        assert!(calls.texts(&bytes(&[20], "short").0, &bytes(&[], "short").1).is_none());
        // A page lends numbers: the same site's same texts are the strings kept.
        calls.sited(4 | 3 << SITE);
        let units: Vec<u16> = "Transformy".encode_utf16().collect();
        assert!(matches!(calls.given_at(4, &units, &[9, 1]), Some(Given::Kept(_))));
        assert!(calls.given_at(4, &units, &[9, 2]).is_none() && !calls.failure.is_empty());
    }

    /// A site's field key is held to its names once a step, and again in the same step only
    /// when the site's texts changed (two sites that say different things share a number).
    #[cfg(feature = "fusion")]
    #[test]
    fn a_site_s_key_is_held_to_its_names_once_a_step() {
        use frost_core::{Schema, Value};
        let mut world = World::new();
        world
            .declare(Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0)))
            .unwrap();
        world.declare(Schema::new("Score").field("y", Value::F32(0.0))).unwrap();
        let mut calls = Calls::default();
        let held = |calls: &mut Calls| calls.kept_now().unwrap().held;
        let ask = |calls: &mut Calls, part: &str, field: &str| {
            calls.sited(3 | 3 << SITE);
            let (lengths, units) = bytes(&[part.len() as i32, field.len() as i32], &format!("{part}{field}"));
            let given = calls.texts(&lengths, &units).unwrap();
            calls.site_key(&world, &given[0], &given[1]).unwrap()
        };
        calls.begin_pending();
        let x = ask(&mut calls, "Transform", "x");
        assert_eq!(held(&mut calls), calls.pending.steps);
        assert_eq!(ask(&mut calls, "Transform", "x"), x);
        // Another call under the same number: its own key, held to its own names.
        let y = ask(&mut calls, "Score", "y");
        assert_ne!(x, y);
        assert_eq!(world.field_at_key(y).map(|(part, _)| world.schema(part).name()), Some("Score"));
        assert_eq!(ask(&mut calls, "Transform", "x"), x);
        // The next step holds it again.
        calls.begin_pending();
        assert_ne!(held(&mut calls), calls.pending.steps);
        assert_eq!(ask(&mut calls, "Transform", "x"), x);
        assert_eq!(held(&mut calls), calls.pending.steps);
    }

    /// A `World.Get` by names lends its site's key; a read by that key answers what the names
    /// answer, and none (to be asked by the names) for a key its site's names do not name, a
    /// part the step is lent, a truth, or a thing that is gone.
    #[test]
    fn a_read_by_a_site_s_key_answers_as_its_names_or_not_at_all() {
        use frost_core::{Schema, Value};
        let mut world = World::new();
        let transform = world
            .declare(Schema::new("Transform").field("x", Value::F32(0.0)).field("on", Value::Bool(false)))
            .unwrap();
        let thing = world.spawn();
        world.insert(thing, transform).unwrap();
        world.set(thing, transform, "x", Value::F32(2.5)).unwrap();
        let mut calls = Calls::default();
        calls.begin_pending();
        let get = |calls: &mut Calls, site: i32, field: &str| {
            calls.sited(3 | site << SITE);
            let (lengths, units) = bytes(&[9, field.len() as i32], &format!("Transform{field}"));
            let given = calls.texts(&lengths, &units).unwrap();
            calls.site_number(&world, thing, &given[0], &given[1])
        };
        let numbers =
            |key: u32| [f64::from(thing.index()) + 1.0, f64::from(thing.generation()), f64::from(key)];
        assert_eq!(get(&mut calls, 3, "x"), Some(2.5));
        let lent = &calls.pending.keys[12..16];
        let key = u32::from_le_bytes(lent.try_into().unwrap());
        assert_eq!(calls.read(&world, numbers(key)), Some(2.5));
        // The next step holds the key to the names again, and reads by it.
        calls.begin_pending();
        assert_eq!(calls.read(&world, numbers(key)), Some(2.5));
        // Another site's key, here a truth's: its names are not this site's.
        let on = world.field_key(transform, "on").unwrap();
        assert_eq!(calls.read(&world, numbers(on)), None);
        // A truth's own site is never lent a key, nor read by one.
        assert_eq!(get(&mut calls, 4, "on"), None);
        assert!(calls.pending.keys.len() <= 16);
        calls.sited(READ | 4 << SITE);
        assert_eq!(calls.read(&world, numbers(on)), None);
        // A thing that is gone, and its slot another's if the world gives it again.
        calls.sited(READ | 3 << SITE);
        world.despawn(thing);
        let other = world.spawn();
        world.insert(other, transform).unwrap();
        assert_eq!(calls.read(&world, numbers(key)), None);
    }

    /// A `World.Find` marked steady is lent with the ring where its site's word says, found
    /// again as a step begins when the world's names changed; an input that cannot be read
    /// is lent as none, and a call not marked lends nothing.
    #[test]
    fn a_steady_answer_is_lent_where_its_site_s_word_says_and_found_again() {
        let mut world = World::new();
        let (one, two) = (world.spawn(), world.spawn());
        world.name(one, "heart").unwrap();
        let mut calls = Calls::default();
        let find = |calls: &mut Calls, world: &World, word: i32| {
            calls.sited(word);
            let found = calls.site_found(world, "heart").map(super::super::Target::Real);
            calls.lend_steady(world, 1, "heart", super::super::numbers_of(found));
        };
        find(&mut calls, &world, 1 | 5 << SITE);
        assert!(calls.pending.steady.is_empty(), "a call not marked lends nothing");
        find(&mut calls, &world, 1 | STEADY | 5 << SITE);
        calls.sited(12 | STEADY | 6 << SITE);
        calls.lend_steady(&world, 12, "jump", [0.0, 1.0]);
        let lent = |calls: &mut Calls, world: &World| {
            calls.begin_pending();
            let mut ring = vec![0xAB; calls.ring_bytes()];
            calls.steadied(world);
            calls.lend_ring(&mut ring);
            let word =
                |site: usize| u32::from_le_bytes(ring[16 + 4 * site..20 + 4 * site].try_into().unwrap());
            let pair = |at: u32| {
                let at = at as usize;
                [0, 8]
                    .map(|offset| f64::from_le_bytes(ring[at + offset..at + offset + 8].try_into().unwrap()))
            };
            assert!(
                u32::from_le_bytes(ring[8..12].try_into().unwrap()) as usize > 6,
                "the table covers both"
            );
            (pair(word(5)), word(6))
        };
        let thing = |entity| super::super::numbers_of(Some(super::super::Target::Real(entity)));
        let (found, input) = lent(&mut calls, &world);
        assert_eq!(found, thing(one));
        assert_eq!(input, u32::MAX, "no frame: the input is asked by its names");
        assert!(world.despawn(one));
        world.name(two, "heart").unwrap();
        assert_eq!(lent(&mut calls, &world).0, thing(two));
        calls.forget_sites();
        assert!(calls.pending.steady.is_empty() && calls.pending.keys.is_empty());
    }
}
