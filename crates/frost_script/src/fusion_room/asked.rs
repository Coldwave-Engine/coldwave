//! What a step's compiled code asks of the engine while it runs, answered with the world
//! whose memory it runs over (`fusion_room.rs`): every address the code gave is an offset
//! into that memory and is held to its length before anything is read or written there.
use frost_core::World;

use crate::csharp::calls::{Answer, Calls, ROOM};

/// What a call from outside the memory is refused with.
const OUTSIDE: &str = "Fusion's compiled step handed the engine a call from outside the memory it was lent, which the game's own code cannot do; export the game again";

/// Answers one call of the engine the game's code made: `asked` is the eight words of the
/// module's `engine.call`, every address an offset into the world's memory. Below 0 when it
/// is refused (the step then stops on the line that asked, and `calls.failure` says why):
/// by the engine, or because an address is outside the memory, which the game's own code
/// never gives.
pub(super) fn answered(world: &mut World, calls: &mut Calls, asked: [i32; 8]) -> i32 {
    let [word, numbers, texts, lengths, many, back, room, line] = asked;
    let op = calls.sited(word);
    let memory = world.memory();
    let within = |at: i32, bytes: usize| {
        let at = usize::try_from(at).ok()?;
        memory.get(at..at.checked_add(bytes)?).map(|_| at)
    };
    let many = usize::try_from(many).unwrap_or(usize::MAX);
    let read = (|| {
        let numbers = within(numbers, ROOM * 8)?;
        let lengths = within(lengths, many.checked_mul(4)?)?;
        let units = memory.get(usize::try_from(texts).ok()?..)?;
        let given = calls.texts(&memory[lengths..lengths + many * 4], units)?;
        // Where the text of an answer goes, for a call that asks for it: so many units.
        let room = usize::try_from(room).unwrap_or(0);
        Some((numbers, within(back, room.checked_mul(2)?)?, room, given))
    })();
    let Some((at, back, room, given)) = read else {
        calls.failure = OUTSIDE.to_owned();
        return -1;
    };
    let mut buffer = [0.0; ROOM];
    for (number, bytes) in buffer.iter_mut().zip(memory[at..at + ROOM * 8].as_chunks::<8>().0) {
        *number = f64::from_le_bytes(*bytes);
    }
    let answer = calls.answer(world, None, op, &mut buffer, &given, line.max(0) as u32);
    // The memory is as long as it was: nothing a call does moves it (`World::hold_memory`).
    let memory = world.memory_mut();
    for (number, bytes) in buffer.iter().zip(memory[at..at + ROOM * 8].as_chunks_mut::<8>().0) {
        *bytes = number.to_le_bytes();
    }
    match answer {
        Ok(Answer::Numbers) => 0,
        // As much of the text as the call has room for (none, for a call that asks for no
        // text), and how long all of it is: what the engine's function for C# answers.
        Ok(Answer::Text(text)) => {
            let units: Vec<u16> = text.encode_utf16().collect();
            for (unit, bytes) in units.iter().take(room).zip(memory[back..].as_chunks_mut::<2>().0) {
                *bytes = unit.to_le_bytes();
            }
            units.len() as i32
        }
        Err(message) => {
            calls.failure = message;
            -1
        }
    }
}

/// Answers a read by a site's key ([`Calls::read`]): the call's first three numbers are the
/// thing's place and uses and the key; the number goes back as the first, and whether it was
/// read as the second (0: the module asks by the names). Below 0 for numbers outside the memory.
pub(super) fn read(world: &mut World, calls: &mut Calls, asked: [i32; 8]) -> i32 {
    calls.sited(asked[0]);
    let place =
        usize::try_from(asked[1]).ok().filter(|at| world.memory().get(*at..).is_some_and(|m| m.len() >= 24));
    let Some(at) = place else {
        calls.failure = OUTSIDE.to_owned();
        return -1;
    };
    let given = world.memory()[at..at + 24].as_chunks::<8>().0;
    let given = [given[0], given[1], given[2]].map(f64::from_le_bytes);
    let read = calls.read(world, given);
    let numbers = &mut world.memory_mut()[at..at + 16];
    numbers[..8].copy_from_slice(&read.unwrap_or(0.0).to_le_bytes());
    numbers[8..].copy_from_slice(&f64::from(u8::from(read.is_some())).to_le_bytes());
    0
}
