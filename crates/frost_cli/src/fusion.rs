//! `frost fusion inspect GAME.toml [--json]`: what Fusion made of a game's C#, for whoever
//! wrote it (docs/fusion-native.md, "The inspector").
//!
//! ```text
//! $ frost fusion inspect benches/fusion/game.toml
//! Fusion compiles integrate.cs, bounds.cs, nested.cs: a module of 4,812 bytes; 3 of 4 loops over rows go four rows at a time.
//!   integrate.cs:8   integrate_step  four rows at a time
//!   nested.cs:10     nested_step     one row at a time: a loop inside it
//!   nested.cs:14     nested_step     four rows at a time
//! ```
//!
//! A line a loop over a part's rows: its file and line, the method it is compiled in (a
//! method folded into another is said there, at its own line), and whether it goes four
//! rows at a time, or the first thing in the way of that. There is no switch to make a
//! loop go faster by letting its numbers differ: the same bits on every machine is the
//! engine's rule, and a sum of floats is added in the rows' order.

use std::path::PathBuf;

use crate::run::RunError;

#[cfg(feature = "dotnet")]
mod functions;

const USAGE: &str = "Usage: frost fusion inspect [--json] [--functions] GAME.toml";

/// What was asked: the game, whether the answer is JSON, and whether it says each function.
fn parse(args: &[String]) -> Result<(PathBuf, bool, bool), RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let Some(("inspect", rest)) = args.split_first().map(|(verb, rest)| (verb.as_str(), rest)) else {
        return Err(wrong("`frost fusion` has one verb, `inspect`.".to_owned()));
    };
    let (mut game, mut json, mut each) = (None, false, false);
    for arg in rest {
        match arg.as_str() {
            "--json" => json = true,
            "--functions" => each = true,
            flag if flag.starts_with("--") => {
                return Err(wrong(format!("`{flag}` is not an option of `frost fusion inspect`.")))
            }
            place if game.is_none() => game = Some(PathBuf::from(place)),
            more => return Err(wrong(format!("`{more}` is a second game; give one."))),
        }
    }
    let game = game.ok_or_else(|| wrong("Give the game's project file.".to_owned()))?;
    Ok((game, json, each))
}

/// A number with its thousands apart.
fn grouped(number: usize) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(feature = "dotnet")]
pub(crate) fn fusion(args: &[String]) -> Result<(), RunError> {
    use serde_json::json;
    let (game, as_json, each) = parse(args)?;
    let session = frost_remote::Session::load(&game)?;
    // What an export compiles, with the loops of the scripts' own files (`fusion.inspect`).
    let frost_remote::FusionInspected { scripts: marked, game: made, module_ms, .. } =
        session.fusion_inspected()?;
    let wide = made.loops.iter().filter(|one| one.why.is_none()).count();
    if as_json {
        let loops: Vec<_> = made
            .loops
            .iter()
            .map(|one| {
                json!({
                    "script": one.script,
                    "line": one.line,
                    "method": one.method,
                    "rows_at_a_time": if one.why.is_none() { 4 } else { 1 },
                    "why": one.why,
                    "next": one.why.as_deref().and_then(frost_remote::fusion_next),
                    "by_hand": one.hand,
                    "on_threads": one.threads,
                    "looks_up": one.looks,
                })
            })
            .collect();
        let mut said = json!({
            "scripts": marked,
            "module_bytes": made.bytes.len(),
            "asks_the_engine": made.engine,
            "loops": loops,
            "fast_math": false,
        });
        if each {
            if let (Some(said), serde_json::Value::Object(more)) =
                (said.as_object_mut(), functions::said(&made, module_ms))
            {
                said.extend(more);
            }
        }
        println!("{said}");
        return Ok(());
    }
    println!(
        "Fusion compiles {}: a module of {} bytes; {wide} of {} loops over rows go four rows at a time.",
        marked.join(", "),
        grouped(made.bytes.len()),
        made.loops.len()
    );
    let places: Vec<String> = made.loops.iter().map(|one| format!("{}:{}", one.script, one.line)).collect();
    let (place, method) = (
        places.iter().map(String::len).max().unwrap_or(0),
        made.loops.iter().map(|one| one.method.len()).max().unwrap_or(0),
    );
    for (one, at) in made.loops.iter().zip(&places) {
        println!("  {at:place$}  {:method$}  {}", one.method, frost_remote::fusion_said(one));
    }
    // Each method's function, its size in the module, and its machine code's place here.
    if each {
        let said = functions::said(&made, module_ms);
        for one in said["functions"].as_array().into_iter().flatten() {
            let script = one["script"].as_str().filter(|s| !s.is_empty()).unwrap_or("the engine's library");
            let lines = match (one["first"].as_u64(), one["last"].as_u64()) {
                (Some(first), Some(last)) if first > 0 => format!(":{first}-{last}"),
                _ => String::new(),
            };
            let code = match (&one["symbol"], one["inlined"].as_bool()) {
                (serde_json::Value::String(symbol), _) => format!("machine code {symbol}"),
                (_, Some(true)) => "taken into its caller by the C compiler".to_owned(),
                _ => "no machine code here".to_owned(),
            };
            let bytes = match (&one["twin_of"]["method"], one["bytes"].as_u64()) {
                (serde_json::Value::String(method), _) => {
                    let of = one["twin_of"]["script"].as_str().filter(|s| !s.is_empty());
                    format!(
                        "the same function as {} {method}, written once",
                        of.unwrap_or("the engine's library")
                    )
                }
                (_, Some(bytes)) => format!("{} bytes", grouped(bytes as usize)),
                _ => String::new(),
            };
            println!(
                "  {script}{lines}  {}  function {}  {bytes}  {code}",
                one["method"].as_str().unwrap_or(""),
                one["function"]
            );
        }
        if let Some(why) = said["machine"]["why_none"].as_str() {
            println!("no machine code: {why}");
        }
        println!(
            "took {} ms to the module, {} ms to machine code",
            said["took_ms"]["module"], said["took_ms"]["machine"]
        );
    }
    Ok(())
}

#[cfg(not(feature = "dotnet"))]
pub(crate) fn fusion(args: &[String]) -> Result<(), RunError> {
    parse(args)?;
    let _ = grouped;
    Err(RunError::Usage(
        "This `frost` was built without C#: `frost fusion inspect` compiles a game's C#, which needs a `frost` built with the `dotnet` feature and the .NET SDK.".to_owned(),
        USAGE,
    ))
}

#[cfg(test)]
mod tests {
    use super::{grouped, parse};

    #[test]
    fn the_arguments_are_one_verb_one_game_and_json() {
        let words = |text: &str| text.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        let (game, json, each) = parse(&words("inspect --json a/game.toml")).unwrap();
        assert_eq!((game.to_str(), json, each), (Some("a/game.toml"), true, false));
        assert!(!parse(&words("inspect game.toml")).unwrap().1);
        assert!(parse(&words("inspect --functions --json game.toml")).unwrap().2);
        for wrong in ["", "look game.toml", "inspect", "inspect a.toml b.toml", "inspect --fast-math a.toml"]
        {
            assert!(parse(&words(wrong)).is_err(), "{wrong}");
        }
        assert_eq!(
            (grouped(7), grouped(1234), grouped(1234567)),
            ("7".into(), "1,234".into(), "1,234,567".into())
        );
    }
}
