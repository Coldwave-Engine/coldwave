//! `optimize.levers` and `optimize.try`: what an agent may change to make a game faster,
//! ranked by what its profile shows, and the one verdict on a change it tried.
//!
//! The levers are data (`optimize.toml`). The verdict is the engine's, never the
//! agent's: `optimize.try` runs `change.test` (the change plays the same game, or differs
//! only where it says, every shot within the bound) and `profile.ab` (paired, on the same
//! steps, from this binary, outside the copy the agent edits) and says one of
//! `accepted`, `trade` or `rejected`, with why.

use serde_json::{json, Map, Value};

use crate::catalogue::{self, Args, Trust};
use crate::{RemoteError, Session};

const LEVERS: &str = include_str!("optimize.toml");

fn bad(command: &str, problem: String) -> RemoteError {
    RemoteError::BadParams { command: command.into(), problem }
}

/// One lever as `optimize.toml` has it.
struct Lever {
    name: String,
    addresses: Vec<String>,
    picture: String,
    how: String,
}

fn levers() -> Vec<Lever> {
    use toml::de::{DeTable, DeValue};
    let Ok(root) = DeTable::parse(LEVERS) else { return Vec::new() };
    fn field<'i>(lever: &DeTable<'i>, key: &str) -> Option<DeValue<'i>> {
        lever.iter().find(|(name, _)| name.get_ref() == key).map(|(_, value)| value.get_ref().clone())
    }
    let text =
        |value: Option<DeValue<'_>>| value.as_ref().and_then(DeValue::as_str).unwrap_or_default().to_owned();
    let Some(all) = field(root.get_ref(), "lever") else { return Vec::new() };
    let Some(all) = all.as_array().cloned() else { return Vec::new() };
    all.iter()
        .filter_map(|lever| lever.get_ref().as_table().cloned())
        .map(|lever| Lever {
            name: text(field(&lever, "name")),
            addresses: field(&lever, "addresses")
                .and_then(|value| value.as_array().cloned())
                .map(|all| all.iter().filter_map(|a| a.get_ref().as_str().map(str::to_owned)).collect())
                .unwrap_or_default(),
            picture: text(field(&lever, "picture")),
            how: text(field(&lever, "how")),
        })
        .collect()
}

/// How much of the median frame what `address` names takes in `summary`, and a phrase
/// saying so: none when the profile shows none of it.
fn weight(address: &str, summary: &Value, counters: &[frost_profile::CounterStat]) -> Option<(f64, String)> {
    let top = summary["top"].as_array().cloned().unwrap_or_default();
    let share = |cost: &Value| cost["share"].as_f64().unwrap_or(0.0);
    let named = |cost: &Value| cost["name"].as_str().unwrap_or_default().to_owned();
    let counted = |name: &str| counters.iter().find(|c| c.name == name).map_or(0, |c| c.value);
    let frame = &summary["frame"];
    let median = frame["median_ms"].as_f64().unwrap_or(0.0).max(1e-9);
    match address {
        "gpu" if summary["bound"] == "gpu" => {
            let gpu = frame["gpu_ms"].as_f64().unwrap_or(0.0);
            Some((gpu / median, format!("the frame is GPU-bound: the card takes {gpu:.2} ms of {median:.2}")))
        }
        "triangles" => {
            let triangles = summary["counters"]["triangles"].as_u64().unwrap_or(0);
            let gpu = frame["gpu_ms"].as_f64().unwrap_or(0.0) / median;
            (triangles > 0).then(|| (gpu * 0.5, format!("{triangles} triangles a frame")))
        }
        "script" => {
            let scripts: Vec<&Value> = top.iter().filter(|cost| cost["at"].is_string()).collect();
            let all: f64 = scripts.iter().map(|cost| share(cost)).sum();
            scripts.first().map(|hot| {
                (
                    all,
                    format!(
                        "the scripts' own time is {:.0} % of the frame, the most at {}",
                        all * 100.0,
                        hot["at"].as_str().unwrap_or("")
                    ),
                )
            })
        }
        "physics" => {
            let physics: f64 = top.iter().filter(|cost| named(cost).starts_with("physics")).map(share).sum();
            (physics > 0.0).then(|| (physics, format!("physics is {:.0} % of the frame", physics * 100.0)))
        }
        "lights" => {
            let out = counted("lights.left_out");
            (out > 0).then(|| (0.05, format!("{out} lights reach the view past the 16 drawn")))
        }
        "texture_bytes" => {
            let bytes = counted("gpu.texture_bytes");
            (bytes > 256 << 20).then(|| (0.05, format!("{} MB of pictures on the card", bytes >> 20)))
        }
        pass if pass.starts_with("pass:") => {
            let prefix = &pass[5..];
            top.iter().find(|cost| cost["kind"] == "gpu" && named(cost).starts_with(prefix)).map(|cost| {
                (share(cost), format!("pass {} takes {:.0} % of the frame", named(cost), share(cost) * 100.0))
            })
        }
        _ => None,
    }
}

pub(crate) fn optimize_levers(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    let last = frost_profile::frame_number().saturating_sub(1);
    let summary = crate::profiling::summary(session, last.saturating_sub(599).max(1), last);
    let counters = frost_profile::last_frame().counters;
    let mut ranked: Vec<(f64, Value)> = levers()
        .into_iter()
        .filter_map(|lever| {
            let (score, why) = lever
                .addresses
                .iter()
                .filter_map(|address| weight(address, &summary, &counters))
                .max_by(|a, b| a.0.total_cmp(&b.0))?;
            Some((
                score,
                json!({"name": lever.name, "why": why, "how": lever.how, "picture": lever.picture, "score": (score * 1000.0).round() / 1000.0}),
            ))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
    let levers: Vec<Value> = ranked.into_iter().map(|(_, lever)| lever).take(6).collect();
    let text = match levers.first() {
        None => "No lever applies yet: play and draw the game first (the profile is empty), or nothing it shows is a known cost.".to_owned(),
        Some(first) => format!(
            "{} levers apply; the first: {} ({}). Try each in a copy (copy.make) and ask optimize.try: only its verdict counts.",
            levers.len(),
            first["name"].as_str().unwrap_or_default(),
            first["why"].as_str().unwrap_or_default()
        ),
    };
    Ok(json!({"bound": summary["bound"], "levers": levers, "text": text}))
}

pub(crate) fn optimize_try(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let copy = args.text("copy");
    let before = args.get("before").filter(|value| !value.is_null());
    if copy.is_empty() == before.is_none() {
        return Err(bad("optimize.try", "give copy, or before: {folder} for the unchanged game.".into()));
    }
    if !copy.is_empty() {
        crate::copies::list(session, &Args::of(&Map::new()))?;
    }
    let says = args.get("says").cloned().unwrap_or_else(|| json!([]));
    let metric = match args.get("metric").and_then(Value::as_str) {
        None => "time",
        Some(metric @ ("time" | "work")) => metric,
        Some(other) => return Err(bad("optimize.try", format!("\"metric\" is \"{other}\": time or work."))),
    };
    // The game's own test of the change: the same game, or only where it says.
    let mut asked = Map::new();
    if let Some(before) = before {
        asked.insert("before".into(), before.clone());
    } else {
        asked.insert("copy".into(), json!(copy));
    }
    asked.insert("says".into(), says.clone());
    let tested = catalogue::call(session, Trust::Read, "change.test", &asked)?;
    let stage = |name: &str| {
        tested["stages"]
            .as_array()
            .and_then(|stages| stages.iter().find(|stage| stage["name"] == name))
            .cloned()
    };
    let passes = |name: &str| stage(name).is_some_and(|stage| stage["passes"] == true);
    let line = tested["line"].as_str().unwrap_or_default().to_owned();
    // Then the time and work, on the same steps, from this binary.
    let mut measured = Map::new();
    if let Some(before) = before {
        measured.insert("a".into(), before.clone());
        measured.insert("b".into(), json!("game"));
    } else {
        measured.insert("b".into(), json!({"copy": copy}));
    }
    for name in ["steps", "rounds", "draw"] {
        if let Some(value) = args.get(name) {
            measured.insert(name.into(), value.clone());
        }
    }
    // A broken change has a verdict too; it cannot be timed.
    let ab = if passes("loads") && passes("plays") {
        crate::ab::profile_ab(session, &Args::of(&measured))?
    } else {
        json!({})
    };
    let (verdict, why) = verdict(&tested, &ab, metric);
    let shots = if verdict == "trade" {
        crate::prove::change_prove(session, &Args::of(&asked))?["test"]["shots"].clone()
    } else {
        tested["shots"].clone()
    };
    let text = format!("{}: {why} {}", verdict.to_uppercase(), ab["text"].as_str().unwrap_or_default());
    Ok(json!({
        "verdict": verdict,
        "why": why,
        "says": says,
        "test": {"passes": tested["passes"], "line": line, "shots": shots},
        "ab": {"identical": ab["identical"], "work": ab["exact"]["work"], "timed": ab["timed"]},
        "text": text,
    }))
}

/// One verdict for both the protocol and terminal, including a quality trade even
/// when the change declared the component that moved its pictures.
fn verdict(tested: &Value, ab: &Value, metric: &str) -> (&'static str, String) {
    let passes = |name| {
        tested["stages"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|stage| stage["name"] == name && stage["passes"] == true)
    };
    let line = tested["line"].as_str().unwrap_or_default();
    let (work_a, work_b) =
        (ab["exact"]["work"][0].as_u64().unwrap_or(0), ab["exact"]["work"][1].as_u64().unwrap_or(0));
    let faster = match metric {
        "work" => work_b < work_a,
        _ => ab["timed"]["verdict"] == "faster",
    };
    let pictures_same = passes("pictures")
        && tested["shots"].as_array().into_iter().flatten().all(|shot| shot["changed"] != true);
    match () {
        _ if !passes("loads") || !passes("plays") => {
            ("rejected", format!("the change does not play: {line}"))
        }
        _ if line.contains("shots skipped") => (
            "rejected",
            "the pictures could not be verified: run on a machine with a graphics adapter.".into(),
        ),
        _ if !passes("said") => ("rejected", format!("the change plays another game: {line}")),
        _ if !pictures_same && faster => (
            "trade",
            format!(
                "faster, and the pictures change: {line}. A quality trade: the game's maker says yes or no."
            ),
        ),
        _ if !pictures_same => ("rejected", format!("the pictures change and it is not faster: {line}")),
        _ if faster => {
            ("accepted", "the same game, every shot as it was, and faster beyond the noise.".to_owned())
        }
        _ => ("rejected", format!("the same game, but not faster beyond the noise by {metric}.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_changes_are_trades_only_after_the_whole_game_holds() {
        let mut tested = json!({"line":"holds", "shots":[], "stages":
            (["loads","plays","said","pictures"].map(|name| json!({"name":name,"passes":true})))});
        let ab = json!({"exact":{"work":[100,50]},"timed":{"verdict":"faster"}});
        assert_eq!(verdict(&tested, &ab, "time").0, "accepted");
        tested["shots"] = json!([{"changed":true,"diff":"shots/a.diff.png"}]);
        assert_eq!(verdict(&tested, &ab, "time").0, "trade");
        assert_eq!(verdict(&tested, &json!({"timed":{"verdict":"within_noise"}}), "time").0, "rejected");
        tested["stages"][2]["passes"] = json!(false);
        assert_eq!(verdict(&tested, &ab, "work").0, "rejected");
        tested["line"] = json!("shots skipped: no graphics adapter");
        assert!(verdict(&tested, &ab, "time").1.contains("could not be verified"));
    }

    #[test]
    fn every_lever_has_a_name_what_it_lowers_a_picture_and_how() {
        let levers = super::levers();
        assert!(levers.len() >= 8);
        for lever in levers {
            assert!(!lever.name.is_empty() && !lever.how.is_empty(), "{}", lever.name);
            assert!(["same", "trade"].contains(&lever.picture.as_str()), "{}", lever.name);
            assert!(!lever.addresses.is_empty(), "{}", lever.name);
        }
    }
}
