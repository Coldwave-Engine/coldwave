//! `fusion.inspect`: what Fusion made of a game's C#, for an agent that asks why code is
//! slow and what to change (docs/fusion-native.md, "The inspector"). The inspector's own
//! answer (`frost fusion inspect`, which reads it from here too): each loop over a part's
//! rows, four rows at a time or the first thing in the way, said with what change would
//! take that thing away; and each call of the engine a script's method makes, by its line,
//! with what one costs where that was measured. Nothing is analysed a second time: the
//! loops' reasons are the emitter's (`frost_script`'s `emit/wide/`), the calls are those
//! the emitter wrote (`frost_script::fusion::Call`), and a hint is looked up by the reason.

use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

/// What an export compiles of a game's C# with Fusion, as the inspector says it: the
/// scripts, the module (its loops and calls kept to those of the scripts' own files), and
/// how long the module took to make.
#[cfg(feature = "dotnet")]
pub struct Inspected {
    /// The scripts Fusion compiles, by name in the project's order.
    pub scripts: Vec<String>,
    /// Why Fusion does not compile the game whole, by script: none when it does.
    pub not_whole: Vec<(String, String)>,
    /// The module and what the emitter said of it.
    pub game: frost_script::fusion::Game,
    /// How long making the module took, in milliseconds.
    pub module_ms: u128,
}

#[cfg(feature = "dotnet")]
impl Session {
    /// What an export compiles of the game's C# with Fusion (`export/csharp.rs`, `fuse`):
    /// every script of a game Fusion compiles whole, marked or not, else the scripts marked
    /// `[FusionCompile]`; with the loops and calls kept to those on a line of the script's
    /// own file (a method of a library folded into a script has another file's lines).
    pub fn fusion_inspected(&self) -> Result<Inspected, RemoteError> {
        let verdicts = self.csharp_fusion_verdicts()?;
        let whole = !verdicts.is_empty() && verdicts.iter().all(|(_, why)| why.is_none());
        let not_whole: Vec<(String, String)> =
            verdicts.iter().filter_map(|(script, why)| Some((script.clone(), why.clone()?))).collect();
        let scripts = match whole {
            true => verdicts.into_iter().map(|(script, _)| script).collect(),
            false => self.csharp_fusion_marked(),
        };
        let started = std::time::Instant::now();
        let mut game = self.fusion_native(whole)?;
        let module_ms = started.elapsed().as_millis();
        let mut texts: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();
        let mut line_of = |script: &str, line: u32| -> String {
            let lines = texts.entry(script.to_owned()).or_insert_with(|| {
                let text = self.source().read(&self.folder().join(script)).unwrap_or_default();
                text.lines().map(str::to_owned).collect()
            });
            (line as usize).checked_sub(1).and_then(|at| lines.get(at)).cloned().unwrap_or_default()
        };
        game.loops.retain(|one| {
            let line = line_of(&one.script, one.line);
            line.contains("for") || line.contains("while")
        });
        game.calls.retain(|one| {
            named(one).is_some_and(|(class, _)| line_of(&one.script, one.line).contains(&format!("{class}.")))
        });
        Ok(Inspected { scripts, not_whole, game, module_ms })
    }
}

#[cfg(feature = "script")]
/// A loop's verdict in the inspector's words: how it goes four rows at a time, or "one row
/// at a time: " and the first thing in the way.
pub fn said(one: &frost_script::fusion::Loop) -> String {
    match &one.why {
        None if one.hand => "written by hand with vectors, four rows at a time".to_owned(),
        None if one.threads => "four rows at a time, on threads in chunks of 4,096 rows".to_owned(),
        None => match &one.looks {
            Some(part) => format!("four rows at a time, looking up `{part}`'s rows"),
            None => "four rows at a time".to_owned(),
        },
        Some(why) => format!("one row at a time: {why}"),
    }
}

#[cfg(feature = "script")]
/// The change that takes a reason out of a loop's way, read back from the reason's words
/// (`frost_script::fusion::Why`, the one list of reasons and their changes).
pub fn next(why: &str) -> Option<&'static str> {
    frost_script::fusion::Why::of(why).map(frost_script::fusion::Why::next)
}

#[cfg(feature = "dotnet")]
/// The engine's maths, in their order (`dotnet/Fusion.Engine.cs`'s `Carried`).
const MATHS: [&str; 16] = [
    "Sin", "Cos", "Tan", "Asin", "Acos", "Atan", "Atan2", "Sinh", "Cosh", "Tanh", "Exp", "Log", "Log2",
    "Log10", "Pow", "Cbrt",
];

#[cfg(feature = "dotnet")]
/// The libraries' classes a call's name in `Calls.cs` begins with; any other is `World`'s.
const CLASSES: [&str; 15] = [
    "Input", "Sound", "Music", "Scene", "Frame", "Quat", "Physics", "Save", "Data", "Ground", "Screen", "Ui",
    "Net", "Nav", "Haptic",
];

#[cfg(feature = "dotnet")]
/// A call's class and method as a script writes it (`World`, `Get`), or none for one the
/// engine makes for itself (`Why`, `Resolve`, a kept list, the statics).
fn named(call: &frost_script::fusion::Call) -> Option<(&'static str, &'static str)> {
    if call.how == "maths" {
        return MATHS.get(call.op as usize).map(|own| ("Maths", *own));
    }
    let name = frost_script::csharp_call_named(call.op)?;
    Some(match name {
        "Why" | "Resolve" | "KeptList" | "Statics" | "StaticsBack" => return None,
        "Events" => ("Events", "Read"),
        "Event" => ("Events", "At"),
        "Tuning" => ("Tuning", "Get"),
        "StreamLoaded" => ("Scene", "Loaded"),
        "StreamHold" => ("Scene", "Hold"),
        "MeshMake" => ("Mesh", "Make"),
        "MeshRewrite" => ("Mesh", "Rewrite"),
        _ => match CLASSES.iter().find(|class| name.starts_with(**class) && name.len() > class.len()) {
            Some(class) => (*class, &name[class.len()..]),
            None => ("World", name),
        },
    })
}

/// One call of the engine as Fusion's module asks it, and what one costs: the call as a
/// script writes it, how it is asked (`frost_script::fusion::Call`'s `how`), what is asked,
/// the instructions retired on Fusion's route and on .NET's ahead of time.
struct Cost {
    call: &'static str,
    how: &'static str,
    what: &'static str,
    fusion: u64,
    dotnet: u64,
}

/// When [`COSTS`] were measured: release `frost`, Apple M4 Max, a step of 100 such calls less a
/// step of none, `frost run` steps 300 to 1300, medians of three (docs/fusion-native.md, "What
/// a call costs the host, cut again" and "A `World.Get` read by its key").
const MEASURED_ON: &str = "2026-12-16";

/// The one table of what a call costs: `fusion.inspect` answers from it and the `optimize`
/// reference page prints it ([`costs_page`]). Every call not in it is "not measured".
const COSTS: &[Cost] = &[
    Cost {
        call: "World.Get",
        how: "key",
        what: "a number, read by its site's key",
        fusion: 290,
        dotnet: 123,
    },
    Cost {
        call: "World.Set",
        how: "number",
        what: "a number, written down by the module",
        fusion: 532,
        dotnet: 645,
    },
    Cost {
        call: "World.Set",
        how: "text",
        what: "a text the step made, the same as the step before",
        fusion: 1526,
        dotnet: 1687,
    },
    Cost {
        call: "World.Set",
        how: "written",
        what: "a text written in the code",
        fusion: 2865,
        dotnet: 2242,
    },
    Cost {
        call: "World.Find",
        how: "written",
        what: "a name written in the code",
        fusion: 635,
        dotnet: 1724,
    },
    Cost { call: "World.Find", how: "made", what: "a name the step made", fusion: 1591, dotnet: 1907 },
];

/// The table of [`COSTS`] for the `optimize` reference page (`docs/reference/optimize.md`),
/// which `scripts/reference --check` holds to the command's own.
pub(crate) fn costs_page() -> String {
    let mut out = format!(
        "\n## What a call of the engine costs in Fusion\n\n`fusion.inspect` answers each call of the engine a C# script makes with its `instructions` from\nthis table, measured on {MEASURED_ON} (`measured_on`; release `frost`, a step of 100 calls less a\nstep of none); every other call is \"not measured\". A made text that changes every step: 2,184.\n\n| call | how | what | Fusion | .NET ahead of time |\n| --- | --- | --- | ---: | ---: |\n"
    );
    for one in COSTS {
        out +=
            &format!("| `{}` | {} | {} | {} | {} |\n", one.call, one.how, one.what, one.fusion, one.dotnet);
    }
    out
}

/// `fusion.inspect`.
pub(crate) fn fusion_inspect(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let (script, method) = (args.text("script"), args.text("method"));
    let csharp: Vec<String> =
        session.scripts().iter().filter(|name| name.ends_with(".cs")).cloned().collect();
    if csharp.is_empty() {
        return Ok(json!({
            "scripts": [], "loops": [], "calls": [], "fast_math": false,
            "text": "This game has no C#: Fusion compiles none of it.",
        }));
    }
    #[cfg(not(feature = "dotnet"))]
    {
        let _ = (script, method);
        Err(RemoteError::NoCsharp { script: csharp[0].clone(), export: false })
    }
    #[cfg(feature = "dotnet")]
    {
        let inspected = session.fusion_inspected()?;
        if !script.is_empty() && !inspected.scripts.iter().any(|one| one == script) {
            return Err(RemoteError::BadParams {
                command: "fusion.inspect".into(),
                problem: format!(
                    "\"script\" is \"{script}\", which Fusion does not compile here. It compiles: {}.",
                    match inspected.scripts.is_empty() {
                        true => "none".to_owned(),
                        false => inspected.scripts.join(", "),
                    }
                ),
            });
        }
        let asked = |of: &str, its: &str| {
            (script.is_empty() || of == script)
                && (method.is_empty()
                    || its == method
                    || its.rsplit('_').next().is_some_and(|own| own.eq_ignore_ascii_case(method)))
        };
        let game = &inspected.game;
        let loops: Vec<Value> = game
            .loops
            .iter()
            .filter(|one| asked(&one.script, &one.method))
            .map(|one| {
                json!({
                    "script": one.script, "line": one.line, "method": one.method,
                    "rows_at_a_time": if one.why.is_none() { 4 } else { 1 },
                    "why": said(one),
                    "next": one.why.as_deref().and_then(next),
                })
            })
            .collect();
        // A call in a method folded into two others is one call, said with every method it runs in.
        let mut calls: Vec<Value> = Vec::new();
        for one in game.calls.iter().filter(|one| asked(&one.script, &one.method)) {
            let Some((class, own)) = named(one) else { continue };
            let call = format!("{class}.{own}");
            let same = |was: &&mut Value| {
                was["script"] == one.script.as_str()
                    && was["line"] == one.line
                    && was["call"] == call.as_str()
                    && was["how"] == one.how
            };
            if let Some(was) = calls.iter_mut().find(same) {
                if let Some(methods) = was["methods"].as_array_mut() {
                    methods.push(json!(one.method));
                }
                continue;
            }
            let cost = COSTS.iter().find(|cost| cost.call == call && cost.how == one.how);
            calls.push(json!({
                "script": one.script, "line": one.line, "methods": [one.method],
                "call": call, "how": one.how,
                "instructions": cost.map(|cost| cost.fusion),
                "measured_on": cost.map_or("not measured", |_| MEASURED_ON),
            }));
        }
        let wide = loops.iter().filter(|one| one["rows_at_a_time"] == 4).count();
        let costed = calls.iter().filter(|one| one["instructions"].is_u64()).count();
        let text = match (inspected.scripts.is_empty(), inspected.not_whole.first()) {
            (true, Some((script, why))) => {
                format!("Fusion compiles none of this game's C#: {script} is not whole ({why}), and no script is marked [FusionCompile].")
            }
            _ => format!(
                "Fusion compiles {}: {wide} of {} loops over rows go four rows at a time; {} calls of the engine, {costed} with a measured cost.",
                inspected.scripts.join(", "),
                loops.len(),
                calls.len()
            ),
        };
        Ok(json!({
            "scripts": inspected.scripts, "loops": loops, "calls": calls, "fast_math": false, "text": text,
        }))
    }
}
