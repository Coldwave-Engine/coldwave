//! `library` (and `require`, the same function) and `data`: what scripts share, looked up by
//! the name the project file gives it. Neither reads a file while the game runs.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Lua, LuaString, Result, Table, Value as LuaValue};

use crate::api::{timed, Context};

/// The file of the Luau code that called the engine's function, as the project names it:
/// the nearest frame that is not one of Luau's own (`pcall`). `None` from Rust.
fn caller(lua: &Lua) -> Option<String> {
    (1..=3).find_map(|level| {
        lua.inspect_stack(level, |frame| {
            let source = frame.source();
            let file = source.source.as_deref().filter(|_| source.what != "C")?;
            Some(file.strip_prefix('=').unwrap_or(file).to_owned())
        })
        .flatten()
    })
}

/// The path a library name stands for: `./x` and `../x` from the folder of `from` (the
/// file that takes it in), anything else as written; `.` and `..` parts worked out, so
/// `rush/./num.luau` and `rush/sim/../num.luau` are `rush/num.luau`. A `..` that climbs
/// above where it started is kept, as a project file may name `../lib/kit.luau`.
fn library_path(name: &str, from: Option<&str>) -> String {
    let relative = name.starts_with("./") || name.starts_with("../");
    let folder = match (relative, from) {
        (true, Some(from)) => from.rsplit_once('/').map_or("", |(folder, _)| folder),
        _ => "",
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in folder.split('/').chain(name.split('/')) {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|last| *last != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

/// Installs `library`, `require` and `data` into `globals`.
pub(crate) fn install(lua: &Lua, globals: &Table, context: &Rc<RefCell<Context>>) -> Result<()> {
    // `library` runs a library the host was given, in an environment of its own, and
    // returns what it returns. It reads no file: the name is looked up among the
    // libraries, and every call runs the library again, so two scripts share nothing.
    // A name that starts with `./` or `../` is from the folder of the file that calls
    // `library`; any other is as the project file writes it.
    let ctx = Rc::clone(context);
    let library = lua.create_function(move |lua, name: LuaString| {
        let _timed = timed(lua, "library");
        let name = name.to_str()?;
        let from = caller(lua);
        let wanted = library_path(&name, from.as_deref());
        let (known, source) = {
            let ctx = ctx.borrow();
            let found = ctx
                .libraries
                .iter()
                .find(|(known, _)| *known == *name)
                .or_else(|| ctx.libraries.iter().find(|(known, _)| library_path(known, None) == wanted));
            found.map(|(known, source)| (known.clone(), source.clone())).ok_or_else(|| {
                let names: Vec<&str> = ctx.libraries.iter().map(|(known, _)| known.as_str()).collect();
                let have = if names.is_empty() { "none".to_owned() } else { names.join(", ") };
                let read = match &from {
                    Some(from) if wanted != *name => format!(" (from {from}, that is \"{wanted}\")"),
                    _ => String::new(),
                };
                mlua::Error::runtime(format!(
                    "there is no library named \"{}\"{read}. The project's libraries: {have}. A library is a Luau file the project file lists under `libraries`, named by the path written there, or from the folder of the file that takes it in with `./` or `../`. See `frost reference library`.",
                    &*name
                ))
            })?
        };
        let environment = lua.create_table()?;
        let fallback = lua.create_table()?;
        fallback.raw_set("__index", lua.globals())?;
        environment.set_metatable(Some(fallback))?;
        crate::math::safe(&environment);
        // Named as the project writes it, so the names it takes in with `./` are from its folder.
        ctx.borrow_mut().loading(&known, &source);
        // Compiled once and run each time as a function of its own, in an environment of its own.
        let kept = ctx.borrow().compiled.iter().find(|(name, _)| *name == known).map(|(_, code)| code.clone());
        let code = match kept {
            Some(code) => code,
            None => {
                let kept = ctx.borrow().bytecode.clone();
                let code = crate::host::bytecode::function(lua, kept.as_ref(), (&known, &source), None)?;
                ctx.borrow_mut().compiled.push((known.clone(), code.clone()));
                code
            }
        };
        let chunk = code.deep_clone()?;
        chunk.set_environment(environment)?;
        #[cfg(feature = "debug")]
        if let Some(taken) = &mut ctx.borrow_mut().taken {
            taken.push((known.clone(), chunk.clone()));
        }
        chunk.call::<LuaValue>(())
    })?;
    // `require` is Luau's own spelling of the same: one function, two names.
    globals.raw_set("require", library.clone())?;
    globals.raw_set("library", library)?;

    // `data` hands a script a data file's values as a new plain table: a TOML file the
    // project lists under `data`, read when the game loaded. Every call makes a new table,
    // so a script that changes it changes only its own. Names as `library` takes them.
    let ctx = Rc::clone(context);
    let data = lua.create_function(move |lua, name: LuaString| {
        let name = name.to_str()?;
        let from = caller(lua);
        let wanted = library_path(&name, from.as_deref());
        let ctx = ctx.borrow();
        let found = ctx
            .data
            .iter()
            .find(|(known, _)| *known == *name)
            .or_else(|| ctx.data.iter().find(|(known, _)| library_path(known, None) == wanted));
        let Some((_, values)) = found else {
            let names: Vec<&str> = ctx.data.iter().map(|(known, _)| known.as_str()).collect();
            let have = if names.is_empty() { "none".to_owned() } else { names.join(", ") };
            let read = match &from {
                Some(from) if wanted != *name => format!(" (from {from}, that is \"{wanted}\")"),
                _ => String::new(),
            };
            return Err(mlua::Error::runtime(format!(
                "there is no data file named \"{}\"{read}. The project's data files: {have}. A data file is a TOML file the project file lists under `data`, named by the path written there, or from the folder of the file that reads it with `./` or `../`. See `frost reference data`.",
                &*name
            )));
        };
        let table = lua.create_table()?;
        crate::state::fill(lua, &table, values)?;
        Ok(table)
    })?;
    globals.raw_set("data", data)
}

#[cfg(test)]
mod tests {
    use super::library_path;

    #[test]
    fn a_library_name_with_dots_is_from_the_folder_of_the_file_that_takes_it_in() {
        assert_eq!(library_path("./num.luau", Some("rush/sim.luau")), "rush/num.luau");
        assert_eq!(library_path("../kit.luau", Some("rush/sim/more.luau")), "rush/kit.luau");
        assert_eq!(library_path("./maths/num.luau", Some("../shared/kit.luau")), "../shared/maths/num.luau");
        assert_eq!(library_path("./kit.luau", Some("main.luau")), "kit.luau");
        // Any other name is as the project writes it, `.` and `..` worked out.
        assert_eq!(library_path("rush/num.luau", Some("x/y.luau")), "rush/num.luau");
        assert_eq!(library_path("rush/./sim/../num.luau", None), "rush/num.luau");
        assert_eq!(library_path("../lib/kit.luau", None), "../lib/kit.luau");
    }
}
