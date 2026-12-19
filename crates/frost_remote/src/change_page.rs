//! Bounded change answers. Keep whole differences, earliest first (the most useful
//! causes to fix), and replay the same comparison for the next page. No result cache.
//! The budget bounds how many records join the first; a page is never empty of them.
use serde_json::{json, Map, Value};

use crate::error::RemoteError;

const BYTES: usize = 4096;

pub(crate) fn page(
    command: &str,
    params: &Map<String, Value>,
    mut answer: Value,
) -> Result<Value, RemoteError> {
    // `with` explicitly asks for each change alone and its five-step history. That
    // existing detail contract exceeds the default-answer budget on its own. Keep
    // it whole, outside the budget for the newly added unexpected-part diagnostics.
    let pointer = if command == "change.prove" { "/test/differs" } else { "/differs" };
    let comparison = answer
        .pointer_mut(pointer)
        .and_then(Value::as_object_mut)
        .and_then(|differs| differs.remove("comparison"));
    let mut answer = bounded(command, params, answer)?;
    if let Some(comparison) = comparison {
        answer.pointer_mut(pointer).unwrap()["comparison"] = comparison;
    }
    Ok(answer)
}

fn bounded(command: &str, params: &Map<String, Value>, mut answer: Value) -> Result<Value, RemoteError> {
    if !matches!(command, "change.test" | "change.prove") {
        return Ok(answer);
    }
    let after = params.get("after").and_then(Value::as_u64).unwrap_or(0) as usize;
    let Some(parts) = answer["differs_all"].as_array().cloned() else { return Ok(answer) };
    if after == 0 && answer.to_string().len() <= BYTES {
        return Ok(answer);
    }
    // These sentences repeat the records below, sometimes three times. Keep the
    // first failure whole, but give subsequent differences only as whole records.
    first_line(&mut answer["line"]);
    if let Some(test) = answer.get_mut("test") {
        first_line(&mut test["line"]);
    }
    for stage in answer.get_mut("stages").and_then(Value::as_array_mut).into_iter().flatten() {
        first_line(&mut stage["line"]);
    }
    let mut asked = params.clone();
    // Edits can be a whole script. The proof already kept them at this folder; the
    // caller of this function replaces them with that folder before paging.
    asked.remove("after");
    let total = parts.len();
    let start = after.min(total);
    // The last page has no continuation args and can fit even when a smaller
    // page plus those args would not. Try it before the growing prefixes.
    let mut count = total - start;
    let mut whole = true;
    let mut fitting = None;
    loop {
        let end = start + count;
        answer["differs_all"] = json!(&parts[start..end]);
        answer["remaining"] = json!(total - end);
        answer["total"] = json!(total);
        if command == "change.test" {
            let mut says: Vec<String> = params
                .get("says")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            for part in &parts[start..end] {
                if let Some(part) = part["part"].as_str() {
                    says.push(part.to_owned());
                }
                says.extend(
                    part["parts"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .map(str::to_owned),
                );
            }
            answer["says"] = json!(says.join(","));
        }
        answer["next"] = if end < total {
            asked.insert("after".into(), json!(end));
            json!([{"tool": command.replace('.', "_"), "args": asked,
                "why": "Read the next whole unexpected parts; keep the compared files unchanged between pages."}])
        } else {
            json!([{"tool": null, "args": null,
                "why": "All unexpected parts have been read. Review each before adding it to says."}])
        };
        if answer.to_string().len() > BYTES {
            if whole && count > 1 {
                whole = false;
                count = 1;
                continue;
            }
            // A page always holds one whole record, however long the engine's own
            // sentence about it: refusing it would leave the caller nothing to say.
            return Ok(fitting.unwrap_or(answer));
        }
        if end == total {
            return Ok(answer);
        }
        fitting = Some(answer.clone());
        count += 1;
    }
}

fn first_line(value: &mut Value) {
    if let Some(text) = value.as_str() {
        *value = json!(text.lines().next().unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_keep_whole_records_and_reach_beyond_the_old_ten_part_limit() {
        let parts: Vec<Value> = (0..35)
            .map(|n| {
                json!({
                    "part": format!("thing{n}.Transform.x"), "step": n,
                    "writer": "script.luau:8", "was": n, "value": n + 1,
                    "explanation": "a complete record with unicode: é雪".repeat(5),
                })
            })
            .collect();
        for command in ["change.test", "change.prove"] {
            let full = json!({"passes": false, "differs_all": parts,
                "line": "The first failure.\nMore details.".repeat(100),
                "says": "a huge suggestion".repeat(100), "next": []});
            let mut params = json!({"says": [], "folder": "changed"}).as_object().unwrap().clone();
            let mut read = Vec::new();
            loop {
                let result = page(command, &params, full.clone()).unwrap();
                assert!(result.to_string().len() <= BYTES, "{result}");
                let rows = result["differs_all"].as_array().unwrap();
                assert!(!rows.is_empty());
                read.extend(rows.iter().cloned());
                assert_eq!(read.len() + result["remaining"].as_u64().unwrap() as usize, parts.len());
                if result["remaining"] == 0 {
                    break;
                }
                params = result["next"][0]["args"].as_object().unwrap().clone();
                assert_eq!(params["after"], read.len());
            }
            assert_eq!(read, parts);
        }
    }

    #[test]
    fn an_oversized_record_is_given_whole_and_alone_with_the_next_page_named() {
        let long = json!({"part": "random", "said": "雪".repeat(4096)});
        let answer = json!({"differs": long, "line": "x".repeat(3000),
            "differs_all": [long, {"part": "Sprite.h", "said": "short"}]});
        let params = json!({"says": ["entities"]});
        let first = page("change.test", params.as_object().unwrap(), answer.clone()).unwrap();
        assert_eq!(first["differs_all"], json!([long]));
        assert_eq!((&first["remaining"], &first["next"][0]["args"]["after"]), (&json!(1), &json!(1)));
        let params = first["next"][0]["args"].as_object().unwrap().clone();
        let second = page("change.test", &params, answer).unwrap();
        assert_eq!(second["differs_all"][0]["part"], "Sprite.h");
        assert_eq!(second["remaining"], 0);
    }

    #[test]
    fn a_last_page_can_fit_when_the_continuation_would_not() {
        let parts = json!([{"part": "a", "value": "x".repeat(500)},
            {"part": "b", "value": "x".repeat(500)}]);
        let full = json!({"differs_all": parts, "line": "context".repeat(300),
            "next": [{"args": "old suggestion".repeat(200)}]});
        let params = json!({"says": ["long_name".repeat(250)]});
        let answer = page("change.prove", params.as_object().unwrap(), full).unwrap();
        assert_eq!(answer["differs_all"], parts);
        assert_eq!(answer["remaining"], 0);
        assert!(answer.to_string().len() <= BYTES);
    }
}
