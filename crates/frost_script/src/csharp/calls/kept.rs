//! The lists a script keeps between steps (`[State]`, a `List<>` of numbers or truths),
//! on their way to the step and back. A list's own number among the kept numbers is how
//! long it is; what it holds crosses here: the step asks for it twelve numbers at a time
//! (`KeptList`, a call), and writes it back whole as one record of the write buffer, its
//! numbers in the text arena as 64-bit floats, four units each, low first.
use super::{queue::Record, Answer, Calls};

/// How many numbers of a list one call answers: `Calls.Chunk` in `lib/Calls.cs`.
const CHUNK: usize = 12;
/// How many numbers one call of a step Fusion compiled hands back (`fusion/lists.rs`).
const HANDED: usize = 11;

impl Calls {
    /// Answers the next numbers of the list kept in the field at place `numbers[12]`, from
    /// its number `numbers[13]` on, and in `numbers[12]` how long the list is (.NET's
    /// library knows that from the field's own number; a step Fusion compiled asks it
    /// here, `fusion/lists.rs`). With `numbers[13]` below zero the step hands the list
    /// back instead: -1 less where these numbers start, `numbers[11]` how many of the
    /// eleven before it count, and the list ends where they end. Only a step Fusion
    /// compiled hands one back so: .NET's writes it as a record ([`Calls::kept_written`]).
    pub(super) fn kept_asked(&mut self, numbers: &mut [f64]) -> Result<Answer, String> {
        let wrong = || "a kept list was asked for outside the struct the script keeps".to_owned();
        if numbers[13] < 0.0 {
            let list = self.kept.get_mut(numbers[12] as usize).ok_or_else(wrong)?;
            let (from, many) = ((-1.0 - numbers[13]) as usize, numbers[11] as usize);
            if from > list.len() || many > HANDED {
                return Err(wrong());
            }
            list.truncate(from);
            list.extend_from_slice(&numbers[..many]);
            return Ok(Answer::Numbers);
        }
        let list = self.kept.get(numbers[12] as usize).ok_or_else(wrong)?;
        let from = (numbers[13] as usize).min(list.len());
        let given = &list[from..list.len().min(from + CHUNK)];
        numbers[..given.len()].copy_from_slice(given);
        numbers[12] = list.len() as f64;
        Ok(Answer::Numbers)
    }

    /// Takes a list as the step left it: the record's `handle` is its field's place, `a`
    /// how long it is and `text` where its numbers start in `arena`.
    pub(super) fn kept_written(&mut self, record: &Record, arena: &[u16]) -> Result<(), String> {
        let bad = || "the C# write buffer has an invalid kept list: rebuild the scripts".to_owned();
        let list = self.kept.get_mut(record.handle as usize).ok_or_else(bad)?;
        let length = record.a as usize;
        let units = length
            .checked_mul(4)
            .and_then(|units| (record.text as usize).checked_add(units))
            .and_then(|end| arena.get(record.text as usize..end))
            .ok_or_else(bad)?;
        list.clear();
        list.extend(units.as_chunks::<4>().0.iter().map(|unit| {
            f64::from_bits(unit.iter().rev().fold(0, |bits, part| bits << 16 | u64::from(*part)))
        }));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_list_is_answered_in_chunks_and_taken_back_from_the_arena() {
        let mut calls =
            Calls { kept: vec![Vec::new(), (0..30).map(f64::from).collect()], ..Calls::default() };
        let mut numbers = [0.0; super::super::ROOM];
        (numbers[12], numbers[13]) = (1.0, 24.0);
        assert!(calls.kept_asked(&mut numbers).is_ok());
        assert_eq!(numbers[..6], [24.0, 25.0, 26.0, 27.0, 28.0, 29.0]);
        assert_eq!(numbers[12], 30.0, "and how long the list is");
        // Handed back by a step Fusion compiled: two numbers from the list's third on.
        (numbers[0], numbers[1], numbers[11], numbers[12], numbers[13]) = (-0.0, 7.5, 2.0, 1.0, -3.0);
        assert!(calls.kept_asked(&mut numbers).is_ok());
        assert_eq!(
            calls.kept[1].iter().map(|n| n.to_bits()).collect::<Vec<_>>(),
            [0.0, 1.0, -0.0, 7.5].map(f64::to_bits)
        );
        numbers[13] = -7.0;
        assert!(calls.kept_asked(&mut numbers).is_err(), "past the list's end");
        (numbers[12], numbers[13]) = (2.0, 0.0);
        assert!(calls.kept_asked(&mut numbers).is_err(), "no such field");

        // Two numbers after three units of something else, each low unit first.
        let written = [-0.0_f64, 1.5];
        let mut arena = vec![7_u16; 3];
        for number in written {
            arena.extend((0..4).map(|unit| (number.to_bits() >> (16 * unit)) as u16));
        }
        let record = Record { op: 80, handle: 1, a: 2.0, text: 3, ..Record::default() };
        calls.kept_written(&record, &arena).unwrap();
        assert_eq!(calls.kept[1].iter().map(|n| n.to_bits()).collect::<Vec<_>>(), written.map(f64::to_bits));
        // One that says it is longer than the arena, or names no field, is refused.
        assert!(calls.kept_written(&Record { a: 3.0, ..record }, &arena).is_err());
        assert!(calls.kept_written(&Record { handle: 2, ..record }, &arena).is_err());
    }
}
