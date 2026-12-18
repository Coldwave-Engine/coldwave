//! A call's target, resolved once for each place in a module Fusion compiled that asks the
//! engine with texts written in the code (`fusion/emit/engine.rs`: such a call's first word
//! carries its site's number above the call's own). The first call from a site reads its
//! texts into strings and keeps them, with the bytes they were read from; a later call whose
//! bytes are those is given the strings kept, so nothing is decoded and nothing is allocated
//! again. A `World.Set` of a site keeps its field key too, held each time to the names it was
//! resolved from (`World::field_at_key`), so no component or field is looked up by name again,
//! and is lent to the module, which writes that site's later sets down itself (`pending.rs`).
//! Both checks are on what the call gives and what the world is, never on the site's number
//! alone: a site's number is made from what it says (`fusion/emit/heap.rs`, `Data::site`),
//! so two that say different things may share one, and that is slower, never answered
//! wrongly. A call
//! with no site (the texts a step made, every call .NET makes) is read as it always was.

use std::rc::Rc;

use frost_core::World;

use super::Calls;

const SITE: u32 = crate::fusion::ENGINE_SITE;
/// [`crate::fusion::ENGINE_READ`], as a call's number.
pub(crate) const READ: i32 = crate::fusion::ENGINE_READ as i32;

/// What the first call from a site gave and what it resolved to.
pub(crate) struct Site {
    /// Each text's units, as the bytes the call lent.
    lent: Vec<Vec<u8>>,
    /// The same as the call lent them: the texts' lengths' bytes, and all their units' one
    /// after the other, which a later call's are held to in two comparisons.
    lengths: Vec<u8>,
    units: Vec<u8>,
    texts: Rc<[String]>,
    /// The field key a `World.Set` from it named.
    key: Option<u32>,
    /// The step (`Pending::steps`) the key was last held to the names in: for the rest of
    /// that step it is not held again, as no schema changes while a step runs. 0 for none.
    held: u64,
}

impl Site {
    fn new(lent: Vec<Vec<u8>>, lengths: &[u8], texts: Rc<[String]>, key: Option<u32>) -> Site {
        let units = lent.concat();
        Site { lent, lengths: lengths.to_vec(), units, texts, key, held: 0 }
    }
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
    /// The units, as the call lent them, of a text this site keeps: `text` is one of its
    /// own strings (the same string, not an equal one), read from those very units.
    pub(super) fn units_of(&self, text: &String) -> Option<&[u8]> {
        let at = self.texts.iter().position(|kept| std::ptr::eq(kept, text))?;
        self.lent.get(at).map(Vec::as_slice)
    }
}

impl Calls {
    /// A call's first word: the call it is, and the site it is made from (0 for none), which
    /// the call's answer may use until the next call.
    pub(crate) fn sited(&mut self, word: i32) -> i32 {
        self.site = usize::try_from(word >> SITE).unwrap_or(0);
        word & ((1 << SITE) - 1)
    }

    /// The texts of the call [`Calls::sited`] began: `lengths`, the bytes of their lengths
    /// (each four, least first), and `units`, the bytes from where their units begin (as far
    /// as the memory goes). Of a site, each text is held to the bytes it was read from and
    /// read again only when they differ. None when a length is below 0 or the units run
    /// past the memory.
    pub(crate) fn texts(&mut self, lengths: &[u8], units: &[u8]) -> Option<Given> {
        let site = self.site;
        // The same bytes as last time, text for text: the strings kept, nothing allocated.
        if let Some(Some(kept)) = self.sites.get(site) {
            if lengths == &kept.lengths[..] && units.get(..kept.units.len()) == Some(&kept.units[..]) {
                return Some(Given::Kept(Rc::clone(&kept.texts)));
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
        // As many texts as the site keeps: each that differs read again in its own place,
        // with the room it had (a HUD's text that changes is read with nothing allocated),
        // when no answer still holds the strings kept.
        // A key is held to the names again when they differ (the first two texts of a call
        // that reads or writes a field): two sites that say different things may share a
        // number.
        if let Some(kept) = self.sites[site].as_mut().filter(|kept| kept.lent.len() == spans.len()) {
            if let Some(texts) = Rc::get_mut(&mut kept.texts) {
                for (at, ((span, lent), text)) in
                    spans.iter().zip(&mut kept.lent).zip(texts.iter_mut()).enumerate()
                {
                    let bytes = &units[span.clone()];
                    if bytes != &lent[..] {
                        if at < 2 {
                            kept.held = 0;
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
                if lengths == &kept.lengths[..] {
                    let all = kept.units.len();
                    kept.units.copy_from_slice(&units[..all]);
                } else {
                    kept.lengths.clear();
                    kept.lengths.extend_from_slice(lengths);
                    kept.units.clear();
                    for lent in &kept.lent {
                        kept.units.extend_from_slice(lent);
                    }
                }
                return Some(Given::Kept(Rc::clone(&kept.texts)));
            }
        }
        let texts: Rc<[String]> = spans.iter().map(|span| decoded(&units[span.clone()])).collect();
        let lent = spans.into_iter().map(|span| units[span].to_vec()).collect();
        let key = self.sites[site].as_ref().and_then(|kept| kept.key);
        self.sites[site] = Some(Site::new(lent, lengths, Rc::clone(&texts), key));
        Some(Given::Kept(texts))
    }

    /// [`Calls::texts`] of units and lengths a caller lent as numbers (the page's
    /// `_frost_cs_call`); a call with no site is read by [`Calls::given`], as ever.
    pub(crate) fn given_at(&mut self, op: i32, units: &[u16], lengths: &[i32]) -> Option<Given> {
        if self.site == 0 {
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
        entity: frost_core::Entity,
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

    /// A `World.Get` from a site whose key the module was lent ([`READ`]): `numbers` are the
    /// thing's place and uses and the key. The number the key names, or none, for the call
    /// to be asked by its names: a key that no longer names the site's texts (held to them
    /// once a step, as [`Calls::site_key`] holds its own), a part `lent` says the step was
    /// lent (its columns are the step's copy until the call by names copies them back), a
    /// thing that is gone or one without the part. As .NET's `FieldSite.Get`, this is no
    /// call in the step's order and changes nothing.
    pub(crate) fn read(
        &mut self,
        world: &World,
        numbers: [f64; 3],
        lent: impl Fn(u32) -> bool,
    ) -> Option<f64> {
        let [place, uses, key] = numbers;
        let (key, step) = (key as u32, self.pending.steps);
        let site = self.sites.get_mut(self.site).and_then(Option::as_mut)?;
        if site.held != step || step == 0 || site.key != Some(key) {
            let [component, name, ..] = &site.texts[..] else { return None };
            let (part, field) = world.field_at_key(key)?;
            if field.name != *name || world.schema(part).name() != component {
                return None;
            }
            (site.key, site.held) = (Some(key), step);
        }
        if key >> 29 >= 4 || lent(key & 0xffff) {
            return None;
        }
        match super::thing(world, place, uses)? {
            super::Target::Real(entity) => world.number_at_key(entity, key),
            super::Target::Coming(_) => None,
        }
    }

    /// The field key of `component` and `field`: the one this call's site resolved, while
    /// the world still names it so; else looked up by name, and kept for the site. What a
    /// `World.Get` reads by (`calls.rs`), which no set of the module's is told.
    pub(super) fn site_key(&mut self, world: &World, component: &str, field: &str) -> Option<u32> {
        let step = self.pending.steps;
        let site = self.sites.get_mut(self.site).and_then(Option::as_mut);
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
        let held = |calls: &Calls| calls.sites[3].as_ref().unwrap().held;
        let ask = |calls: &mut Calls, part: &str, field: &str| {
            calls.sited(3 | 3 << SITE);
            let (lengths, units) = bytes(&[part.len() as i32, field.len() as i32], &format!("{part}{field}"));
            let given = calls.texts(&lengths, &units).unwrap();
            calls.site_key(&world, &given[0], &given[1]).unwrap()
        };
        calls.begin_pending();
        let x = ask(&mut calls, "Transform", "x");
        assert_eq!(held(&calls), calls.pending.steps);
        assert_eq!(ask(&mut calls, "Transform", "x"), x);
        // Another call under the same number: its own key, held to its own names.
        let y = ask(&mut calls, "Score", "y");
        assert_ne!(x, y);
        assert_eq!(world.field_at_key(y).map(|(part, _)| world.schema(part).name()), Some("Score"));
        assert_eq!(ask(&mut calls, "Transform", "x"), x);
        // The next step holds it again.
        calls.begin_pending();
        assert_ne!(held(&calls), calls.pending.steps);
        assert_eq!(ask(&mut calls, "Transform", "x"), x);
        assert_eq!(held(&calls), calls.pending.steps);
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
        assert_eq!(calls.read(&world, numbers(key), |_| false), Some(2.5));
        // The next step holds the key to the names again, and reads by it.
        calls.begin_pending();
        assert_eq!(calls.read(&world, numbers(key), |_| false), Some(2.5));
        // A part the step is lent, which its copy may hold otherwise.
        assert_eq!(calls.read(&world, numbers(key), |part| part == key & 0xffff), None);
        // Another site's key, here a truth's: its names are not this site's.
        let on = world.field_key(transform, "on").unwrap();
        assert_eq!(calls.read(&world, numbers(on), |_| false), None);
        // A truth's own site is never lent a key, nor read by one.
        assert_eq!(get(&mut calls, 4, "on"), None);
        assert!(calls.pending.keys.len() <= 16);
        calls.sited(READ | 4 << SITE);
        assert_eq!(calls.read(&world, numbers(on), |_| false), None);
        // A thing that is gone, and its slot another's if the world gives it again.
        calls.sited(READ | 3 << SITE);
        world.despawn(thing);
        let other = world.spawn();
        world.insert(other, transform).unwrap();
        assert_eq!(calls.read(&world, numbers(key), |_| false), None);
    }
}
