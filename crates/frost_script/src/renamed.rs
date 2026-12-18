//! Names the engine renamed to what a person guesses first, whose old spelling still works
//! for one release: each use is said once, with the line that used it, as `W0314`, which
//! names the new spelling. Nothing about the game changes: the old and the new do the same.

use mlua::Lua;

use crate::api::Context;

/// Says once, for the script line that called, that `old` is now `new`.
pub(crate) fn said(lua: &Lua, ctx: &mut Context, old: &str, new: &str) {
    let place = (1..8).find_map(|level| {
        lua.inspect_stack(level, |frame| {
            let source = frame.source();
            if source.what == "C" {
                return None;
            }
            let file = source.short_src?.into_owned();
            Some(format!("{file}:{}", frame.current_line().unwrap_or(0)))
        })?
    });
    let place = place.unwrap_or_else(|| "a script".to_owned());
    let line = format!(
        "W0314 {place}: `{old}` is now `{new}`. The old name works for one more release; write `{new}`. See `frost reference`."
    );
    if !ctx.renamed.contains(&line) {
        ctx.renamed.push(line);
    }
}
