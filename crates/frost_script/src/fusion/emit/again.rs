//! A module from its trees, written once and, when what was written asks for more, again:
//! with the engine's imports before its own functions, and with the routines of two lanes
//! its loops four rows at a time want (`src/fusion/lanes.ir`).
use super::{written, Emitted, Expr, Module, Options};
use crate::fusion::fold::{self, Rewrite};

pub fn emit(module: &Module, options: &Options) -> Result<Emitted, String> {
    // Nothing made in a step may outlive it (`escape.rs`).
    crate::fusion::escape::held(module)?;
    // What a `try` calls has a copy that gives its stop back (`caught.rs`).
    let copied = crate::fusion::copies::copied(module);
    let module = copied.as_ref().unwrap_or(module);
    let engine = asks(module);
    let emitted = written(module, options, engine, false)?;
    // A loop four rows at a time that asks musl's sine or cosine of a `double` was written
    // with a call of nothing where the module had no routine to ask two rows of it at once:
    // it is written again with the routines asked, so only a module that uses one has one.
    if !emitted.lanes.is_empty() {
        let mut more = module.clone();
        let mut lanes = crate::fusion::lanes(&emitted.lanes)?;
        more.functions.append(&mut lanes.functions);
        more.structs.append(&mut lanes.structs);
        let emitted = written(&more, options, engine, false)?;
        return engined(&more, options, engine, emitted);
    }
    engined(module, options, engine, emitted)
}

/// Whether a module's trees ask the engine anything: an `(engine ...)` or a `(math ...)`.
/// Such a module has its own functions two further on, after the two it brings in, and is
/// written so the first time (it was written once more to move them: at 300 scripts, two
/// fifths of emitting). What was written says whether it did ask; [`engined`] holds to it.
fn asks(module: &Module) -> bool {
    struct Asks(bool);
    impl Rewrite for Asks {
        fn after(&mut self, expr: Expr) -> Expr {
            self.0 |= matches!(expr, Expr::Engine(..) | Expr::Math(..));
            expr
        }
    }
    let mut found = Asks(false);
    for function in &module.functions {
        fold::block(&mut found, &function.body);
        if found.0 {
            break;
        }
    }
    found.0
}

/// A module that asks nothing of the engine brings nothing in, and is byte for byte what it
/// was before there were calls. One that asks has its own functions two further on, after
/// the two it brings in; one with chunks of rows (`wide/chunks.rs`), one more. Written with
/// them elsewhere (`engine`, what the trees seemed to ask), it is written again.
fn engined(module: &Module, options: &Options, engine: bool, emitted: Emitted) -> Result<Emitted, String> {
    if emitted.engine != engine || !emitted.cut.is_empty() {
        return written(module, options, emitted.engine, !emitted.cut.is_empty());
    }
    Ok(emitted)
}

/// Where each static field is in the statics area, from the area's start, as [`emit`] lays
/// them out: where a player reads a counter of the engine's library (`kept.rs`, `COUNTERS`).
pub fn laid(module: &Module) -> Result<std::collections::HashMap<String, u32>, String> {
    Ok(super::statics::layout(module)?.0.into_iter().map(|(name, (at, _))| (name, at)).collect())
}
