//! Functions equal by content, written once (docs/fusion-native.md, "Twins").
//!
//! Every script of a game is compiled with its own copy of the game's libraries and of the
//! engine's C# library (each under its script's names, `sN.`), so a game of fifty scripts had
//! fifty copies of most of them: of the 1,987 functions of the fifty-script bench
//! (`benches/bigcs`), 929 were distinct by their bytes alone. Two functions are twins when
//! they take and give the same, have the same locals and the same code, a call in one going
//! to a twin of what the other's calls. That is found as the coarsest such grouping: first
//! by everything but the callees, then split by the groups of the callees until no group
//! splits (so two that call themselves, or each other, are twins too). Each group is written
//! once, as its first, and every call goes there.
//!
//! A twin does what the other does, byte for byte, so nothing a game can see moves: the
//! world, a stop's line (a constant of the code, the same in both), what is kept. A function
//! the module gives out by name is never folded into another, nor another into it. The
//! emitter's list of functions by method keeps every method with the function it now is,
//! so the inspector and a stop's message name the author's method as before.
use std::collections::HashMap;

use super::held;
use crate::fusion::wasm::{uleb, Function};

/// What two twins have the same before their callees: what a function takes, gives and has
/// as locals, its code without the callees, and, for one given out by name, itself.
type Shape<'a> = (&'a [u8], &'a [u8], &'a [u8], Vec<u8>, Option<usize>);

/// Folds twins among `functions`, function `at` being the module's `at + base` (those
/// below `base` are brought in), and says each of `named` (a method and its function) with
/// the function it now is.
pub(super) fn fold(
    functions: &mut Vec<Function>,
    base: u32,
    named: &mut [(String, u32)],
) -> Result<(), String> {
    let calls: Vec<Vec<(usize, usize, u32)>> =
        functions.iter().map(|function| held::calls(&function.code)).collect::<Result<_, _>>()?;
    // The first groups: by everything but where the calls go.
    let mut first: HashMap<Shape, u32> = HashMap::new();
    let mut group: Vec<u32> = Vec::with_capacity(functions.len());
    for (at, function) in functions.iter().enumerate() {
        let mut code = Vec::with_capacity(function.code.len());
        let mut from = 0;
        for &(start, length, _) in &calls[at] {
            code.extend_from_slice(&function.code[from..start]);
            from = start + length;
        }
        code.extend_from_slice(&function.code[from..]);
        let alone = function.export.is_some().then_some(at);
        let key = (&function.params[..], &function.results[..], &function.locals[..], code, alone);
        let next = first.len() as u32;
        group.push(*first.entry(key).or_insert(next));
    }
    let mut groups = first.len();
    // Split by the groups of the callees until nothing splits.
    loop {
        let mut split: HashMap<(u32, Vec<u32>), u32> = HashMap::new();
        let next: Vec<u32> = (0..functions.len())
            .map(|at| {
                let callees = calls[at]
                    .iter()
                    .map(|&(_, _, callee)| {
                        let own = callee.checked_sub(base).and_then(|own| group.get(own as usize));
                        own.copied().unwrap_or(u32::MAX - callee)
                    })
                    .collect();
                let fresh = split.len() as u32;
                *split.entry((group[at], callees)).or_insert(fresh)
            })
            .collect();
        group = next;
        if split.len() == groups {
            break;
        }
        groups = split.len();
    }
    // Each group's first stays, in the order they were; every call goes to its callee's
    // group's first.
    let mut place: HashMap<u32, u32> = HashMap::new();
    let mut first = vec![false; group.len()];
    let moved: Vec<u32> = group
        .iter()
        .enumerate()
        .map(|(at, of)| {
            let fresh = place.len() as u32;
            *place.entry(*of).or_insert_with(|| {
                first[at] = true;
                fresh
            })
        })
        .collect();
    let kept = place.len() as u32;
    let written = std::mem::take(functions);
    for (at, mut function) in written.into_iter().enumerate().filter(|(at, _)| first[*at]) {
        let mut code = Vec::with_capacity(function.code.len());
        let mut from = 0;
        for &(start, length, callee) in &calls[at] {
            code.extend_from_slice(&function.code[from..start]);
            // Past the functions (a first writing's call of what is not there yet,
            // `again.rs`): as far past what stays.
            let to = match callee.checked_sub(base) {
                Some(own) if (own as usize) < moved.len() => moved[own as usize] + base,
                Some(own) => own - (moved.len() as u32 - kept) + base,
                None => callee,
            };
            uleb(&mut code, u64::from(to));
            from = start + length;
        }
        code.extend_from_slice(&function.code[from..]);
        function.code = code;
        functions.push(function);
    }
    for (_, at) in named {
        *at = moved[(*at - base) as usize] + base;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::fold;
    use crate::fusion::wasm::{Function, I32};

    fn function(code: &[u8], export: Option<&str>) -> Function {
        let results = vec![I32];
        Function {
            params: Vec::new(),
            results,
            locals: Vec::new(),
            code: code.to_vec(),
            export: export.map(str::to_owned),
        }
    }

    /// Two functions brought in, so a module's own start at 2.
    #[test]
    fn twins_are_written_once_callees_by_their_group_and_a_function_given_out_stays_itself() {
        let mut functions = vec![
            function(&[0x41, 0x07], None),          // 0: seven
            function(&[0x41, 0x07], None),          // 1: its twin
            function(&[0x10, 2], None),             // 2: calls 0
            function(&[0x10, 3], None),             // 3: calls 1, so a twin of 2
            function(&[0x10, 0], None),             // 4: calls what is brought in: not a twin of 2
            function(&[0x10, 7], None),             // 5: calls itself
            function(&[0x10, 8], None),             // 6: calls itself: a twin of 5
            function(&[0x41, 0x07], Some("seven")), // 7: given out: itself
        ];
        let mut named: Vec<(String, u32)> = (0..8).map(|at| (format!("m{at}"), at + 2)).collect();
        fold(&mut functions, 2, &mut named).unwrap();
        let codes: Vec<&[u8]> = functions.iter().map(|function| &function.code[..]).collect();
        assert_eq!(codes, [&[0x41, 0x07][..], &[0x10, 2], &[0x10, 0], &[0x10, 5], &[0x41, 0x07]]);
        assert_eq!(functions[4].export.as_deref(), Some("seven"));
        let at: Vec<u32> = named.iter().map(|(_, at)| *at).collect();
        assert_eq!(at, [2, 2, 3, 3, 4, 5, 5, 6]);
    }

    /// A function that calls past the end (a first writing that is written again,
    /// `again.rs`) keeps its distance past what stays.
    #[test]
    fn a_call_past_the_functions_stays_as_far_past_what_stays() {
        let mut functions =
            vec![function(&[0x41, 1], None), function(&[0x41, 1], None), function(&[0x10, 9], None)];
        fold(&mut functions, 0, &mut []).unwrap();
        assert_eq!(functions.len(), 2);
        assert_eq!(functions[1].code, [0x10, 8]);
    }
}
