//! What the static fields of a script's `[FusionCompile]` classes hold, kept with the
//! world under .NET: the script's generated code hands them out after each call and takes
//! them back before one (`dotnet/Fusion.Kept.cs`), over the script API's one call
//! (`calls.rs`, `Statics` and `StaticsBack`); these two say what goes each way.

use std::borrow::Cow;

use frost_core::{Data, World};

use super::calls::Calls;
use crate::lent::Keeping;
use crate::ScriptError;

/// Before a script .NET runs is called: what it is to put its static fields back to first,
/// when the world keeps others than its code has (the game was put back to another
/// moment, its last step stopped part way, or its code is new). The script's generated
/// code asks for it (`dotnet/Fusion.Kept.cs`); `fresh` is as they were before any step.
pub(super) fn before(calls: &mut Calls, keeping: &Keeping, world: &World) {
    calls.statics = None;
    calls.statics_held = keeping.statics_kept(world).is_some();
    calls.statics_back = keeping
        .statics_wanted(world)
        .map(|held| held.as_ref().and_then(Data::text).map_or_else(|| "fresh".to_owned(), Cow::into_owned));
}

/// What a script's generated code handed out after a call (`dotnet/Fusion.Kept.cs`, `Keep`).
pub(super) enum Handed {
    /// The run of numbers, which is the text of the static fields wherever the world is read,
    /// as Fusion's is.
    Whole(Data),
    /// Nothing changed but the library's counters: each counter that changed as its place in
    /// the last run and its number, to be written in.
    Counters(Vec<f64>),
}

/// The counter of the steps of each kind the generated code hands over, by the number it
/// hands with them (`Kept.Quiet` and the reasons after it in `dotnet/Fusion.KeptRuntime.cs`):
/// a step not walked, and a step walked because it is the first since the world was put back
/// or the code was loaded, the library's state changed (a frame ran, a list or a number of
/// its changed), a field of the script's changed, a frame of the library's holds an object,
/// or the runtime's lists keep no count of their changes. `frost bench` prints them.
pub(crate) const HANDED: [&str; 6] = [
    "csharp.kept.quiet",
    "csharp.kept.walked.first",
    "csharp.kept.walked.library",
    "csharp.kept.walked.script",
    "csharp.kept.walked.frame",
    "csharp.kept.walked.unversioned",
];

/// After it: what it said its static fields hold now, for the world to keep. A call that did
/// not finish said nothing, and its fields are put back before it next runs.
pub(super) fn after(calls: &mut Calls, keeping: &mut Keeping, finished: bool) -> Option<Handed> {
    calls.statics_back = None;
    let how = std::mem::take(&mut calls.statics_how);
    let handed = calls.statics.take().filter(|_| finished);
    if !finished {
        keeping.statics_stale();
    }
    let handed = handed?;
    if let Some(name) = HANDED.get((how as usize).wrapping_sub(1)) {
        frost_profile::count(name, 1);
    }
    Some(if how == 1.0 { Handed::Counters(handed) } else { Handed::Whole(Data::Numbers(handed.into())) })
}

/// Keeps in the world what was handed out: the run, or the last run with the counters written
/// in. The generated code hands counters only when the engine said before the call that the
/// world keeps the last run (`before`), so a world without it is a fault of the engine's.
pub(super) fn keep(
    keeping: &mut Keeping,
    world: &mut World,
    numbers: &[f64],
    lists: &[Vec<f64>],
    handed: Handed,
    script: &str,
) -> Result<(), ScriptError> {
    match handed {
        Handed::Whole(held) => keeping.keep_statics(world, numbers, lists, held),
        Handed::Counters(pairs) => {
            if !keeping.statics_written(world, numbers, lists, &pairs) {
                let message = "the static fields were handed over without a walk, and the world does not keep the run to write their counters into; this is a fault of the engine's";
                return Err(ScriptError::Csharp {
                    script: script.to_owned(),
                    line: None,
                    column: None,
                    message: message.to_owned(),
                });
            }
        }
    }
    Ok(())
}
