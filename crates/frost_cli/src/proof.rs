//! The working tree's proof, using change.prove with the existing accepted/git reader.
use std::path::Path;

use frost_remote::Session;
use serde_json::{json, Value};

use crate::golden::{self, Baseline, Options};
use crate::run::RunError;

pub(crate) fn prove(options: Options) -> Result<u8, RunError> {
    let place = options.game.as_deref().unwrap_or(Path::new("."));
    let games = if place.is_dir() {
        crate::test::entries(place)
            .into_iter()
            .filter(|file| {
                file.extension().is_some_and(|ext| ext == "toml")
                    && std::fs::read_to_string(file).is_ok_and(|text| frost_remote::recorded(&text))
            })
            .collect::<Vec<_>>()
    } else {
        vec![place.to_owned()]
    };
    if games.is_empty() {
        return Err(golden::wrong("no recorded run here; name a project with a replay."));
    }
    let mut runs = Vec::new();
    let mut failed = false;
    for game in games {
        let game = golden::game(Some(&game))?;
        let baseline = Baseline::read(&game, options.against.as_deref())?;
        let mut session = Session::load(&game)?;
        let mut params = options.params.clone();
        params.insert("before".into(), json!({"folder": baseline.folder}));
        let mut answer = golden::call(&mut session, "change.prove", &params)?;
        let passed = answer["passes"] == true;
        // Reporting a change is successful. A broken run or an explicit gate is not.
        let broken = matches!(answer["test"]["failed"].as_str(), Some("loads" | "plays" | "put_back"))
            || answer["why_no_outcome"].is_string();
        let refused = !passed && (options.gate || broken);
        failed |= refused;
        answer["verdict"] = json!(if refused {
            "FAILED"
        } else if passed && options.gate {
            "PROVED"
        } else if passed {
            "SAME"
        } else {
            "CHANGED"
        });
        answer["baseline"] = json!(baseline.name);
        answer["game"] = json!(game);
        let continuation = answer["next"][0]["args"]["after"].as_u64();
        answer["next"] = json!(golden::command(
            if refused { "prove" } else { "land" },
            options.game.as_ref().map(|_| game.as_path())
        ));
        let after = options.params.get("after").and_then(Value::as_u64).unwrap_or(0);
        let count = answer["differs_all"].as_array().map_or(0, Vec::len) as u64;
        let total = answer["total"].as_u64().unwrap_or(after + count);
        let mut end = continuation.unwrap_or(after + count);
        loop {
            if end < total {
                answer["remaining"] = json!(total - end);
                answer["total"] = json!(total);
                answer["next"] = json!(continuation_command(&options, &game, end));
            }
            if answer.to_string().len() < 4096 && text(&answer, options.gate).len() <= 4096 {
                break;
            }
            let Some(parts) = answer["differs_all"].as_array_mut().filter(|parts| parts.len() > 1) else {
                break;
            };
            parts.pop();
            end -= 1;
        }
        runs.push(answer);
    }
    let text = runs.iter().map(|answer| text(answer, options.gate)).collect::<String>();
    let next = if runs.len() == 1 {
        runs[0]["next"].clone()
    } else {
        json!("frost prove GAME.toml  (inspect each recording)")
    };
    let answer =
        if runs.len() == 1 { runs.remove(0) } else { json!({"passes": !failed, "runs": runs, "next": next}) };
    golden::emit(options.json, &answer, &text)?;
    Ok(u8::from(failed))
}

fn continuation_command(options: &Options, game: &Path, after: u64) -> String {
    let mut next = golden::command("prove", Some(game));
    if let Some(against) = &options.against {
        next += &format!(" --against {}", crate::next::quote(against));
    }
    if options.gate {
        let says = options.params["says"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(",");
        next += &format!(" --says {}", crate::next::quote(&says));
    }
    next += &format!(" --after {after}");
    if options.json {
        next += " --json";
    }
    next
}

fn text(answer: &Value, gate: bool) -> String {
    let result = format!(
        "{}: {}\n",
        answer["verdict"].as_str().unwrap_or_default(),
        answer["line"].as_str().unwrap_or_default().lines().collect::<Vec<_>>().join(" ")
    );
    let mut text = format!(
        "{} · against {}\n",
        answer["game"].as_str().unwrap_or_default(),
        answer["baseline"].as_str().unwrap_or_default()
    );
    let parts: Vec<_> = answer["differs_all"].as_array().into_iter().flatten().collect();
    for part in &parts {
        text += &format!("  {:<30} from step {}", part["part"].as_str().unwrap_or_default(), part["first"]);
        let writer = &part["writer"];
        if let Some(file) = writer["file"].as_str() {
            text += &format!(
                "    {file}:{}  {}",
                writer["line"],
                writer["function"].as_str().unwrap_or_default()
            );
        }
        text += "\n";
    }
    if let Some(reason) = answer["test"]["shots_unavailable"].as_str() {
        text += &format!("  shots not checked: {reason}\n");
    }
    for shot in answer["test"]["shots"].as_array().into_iter().flatten() {
        text += &format!("  shot {shot}\n");
    }
    if !gate && !parts.is_empty() {
        let said: Vec<_> = parts.iter().filter_map(|part| part["part"].as_str()).collect();
        text += &format!(
            "\nhelp: if this is the change you meant, hold it:\n      frost prove --says {}\n",
            said.join(",")
        );
    }
    if let Some(remaining) = answer["remaining"].as_u64().filter(|n| *n > 0) {
        text += &format!("  {remaining} unexpected parts remain; read the next page before accepting.\n");
    }
    text += &result;
    text
}
