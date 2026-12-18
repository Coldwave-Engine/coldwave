//! Where a script's call into the engine was made: the line that called and the
//! functions that called it, as a world that keeps its writers names a write
//! ([`crate::api::Context::sign`]). Asked at every such call, a hundred thousand a step in
//! a game that moves a city, so with the tools' debugging interface it is one question a
//! frame and nothing copied (`debug::callers`); without it, the binding's own.

use mlua::Lua;

use crate::api::{Frame, Quick, FRAMES};

/// The place in a context's `sources` of a chunk's name as the interpreter holds it, by
/// where its bytes are and how many.
pub(crate) type Chunks = std::collections::HashMap<(usize, usize), usize, Quick>;

/// The chunks seen: the cache of their names' places, their names, their code.
type Seen<'a> = (&'a mut Chunks, &'a mut Vec<String>, &'a mut Vec<Option<std::rc::Rc<str>>>);

/// The place in `sources` of a chunk by its name as a message has it (`short`), found by
/// where the interpreter holds its name (`held`) when that was seen since the last load.
fn chunk(
    (chunks, sources, texts): Seen<'_>,
    held: Option<(usize, usize)>,
    short: impl FnOnce() -> Option<String>,
) -> Option<usize> {
    if let Some(index) = held.and_then(|held| chunks.get(&held)) {
        return Some(*index);
    }
    let chunk = short()?;
    // The chunk's code as it was loaded last: the code that runs now.
    let index = sources.iter().rposition(|known| *known == chunk).unwrap_or_else(|| {
        sources.push(chunk);
        texts.push(None);
        sources.len() - 1
    });
    if let Some(held) = held {
        chunks.insert(held, index);
    }
    Some(index)
}

/// The Luau functions on the running stack from the one that called the engine
/// outwards, at most [`FRAMES`], and how many there are: each its chunk's place in
/// `sources` plus one, the line it is defined at and the line it is at. Level 1 is the
/// script function that called the engine's; above it are its callers, among them
/// functions that are not Luau's (`pcall`), which are passed.
pub(crate) fn walk(
    lua: &Lua,
    chunks: &mut Chunks,
    sources: &mut Vec<String>,
    texts: &mut Vec<Option<std::rc::Rc<str>>>,
) -> ([Frame; FRAMES], usize) {
    let mut site = [(0, 0, 0); FRAMES];
    let mut taken = 0;
    #[cfg(feature = "debug")]
    crate::debug::callers(lua, 2 * FRAMES, |called| {
        let Some(called) = called else { return true };
        let short = || called.short.map(|short| short.to_string_lossy().into_owned());
        if let Some(index) = chunk((&mut *chunks, &mut *sources, &mut *texts), called.held, short) {
            site[taken] = (index as u32 + 1, called.defined, called.line);
            taken += 1;
        }
        taken < FRAMES
    });
    #[cfg(not(feature = "debug"))]
    {
        let mut level = 1;
        while taken < FRAMES && level <= 2 * FRAMES {
            let seen = (&mut *chunks, &mut *sources, &mut *texts);
            let at = lua.inspect_stack(level, |debug| {
                let source = debug.source();
                if source.what == "C" {
                    return None;
                }
                let line = (source.line_defined.unwrap_or(0), debug.current_line().unwrap_or(0));
                // The name's bytes, as the interpreter holds them, find its place without
                // comparing names; a name not seen since the last load is looked up.
                let held = match &source.source {
                    Some(std::borrow::Cow::Borrowed(name)) => Some((name.as_ptr() as usize, name.len())),
                    _ => None,
                };
                let short = source.short_src;
                Some((chunk(seen, held, || short.map(std::borrow::Cow::into_owned))?, line))
            });
            level += 1;
            let Some(found) = at else { break };
            let Some((index, (defined, line))) = found else { continue };
            site[taken] = (index as u32 + 1, defined as u32, line as u32);
            taken += 1;
        }
    }
    (site, taken)
}
