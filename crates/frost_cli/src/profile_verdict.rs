//! A small terminal view of profile.summary and optimize.levers. No timing decisions
//! are duplicated here: the summary owns the measurements and the CPU/GPU attribution.
use serde_json::{json, Value};

pub(crate) fn answer(summary: &Value, levers: &Value, target: &str, budget: f64) -> Value {
    let frame = &summary["frame"];
    let number = |name| frame[name].as_f64().unwrap_or(0.0);
    let (median, p99, worst) = (number("median_ms"), number("p99_ms"), number("max_ms"));
    let over = p99 > budget;
    // Steps that were not drawn (no graphics adapter) are a part of the frame: they can break
    // its budget and cannot say that it holds.
    let part = !frame.is_null() && summary["bound"].is_null();
    let verdict = if part && !over {
        format!(
            "NOT KNOWN whether it fits the {target} budget: the steps alone leave {:.1} ms of it, and drawing was not measured,",
            budget - p99
        )
    } else if over {
        format!("OVER the {target} budget by {:.1} ms", p99 - budget)
    } else {
        format!("FITS the {target} budget with {:.1} ms to spare", budget - p99)
    };
    // Every frame was drawn here: a phone's or a browser's budget is held to this
    // machine's frames, and the line says so.
    let measured = match target {
        "phone" => "measured on this machine, not on a phone: only the budget is a phone's",
        "web" => "measured on this machine, not in a browser: only the budget is a browser's (a page measures itself with frost.frames)",
        _ => "measured on this machine",
    };
    // A frame's time is of the cap and the scale it was drawn under: the line names both.
    let display = &summary["display"];
    let cap = match display["fps"].as_u64() {
        Some(0) | None => "no cap".to_owned(),
        Some(fps) => format!("a cap of {fps} pictures a second"),
    };
    let tier = display["tier"].as_str().map_or(String::new(), |tier| format!(", in tier \"{tier}\""));
    let under = format!("under {cap} at scale {}{tier}", display["scale"].as_f64().unwrap_or(1.0));
    let line = format!("{verdict} at p99 (median {median:.1} ms, p99 {p99:.1} ms, worst {worst:.1} ms; budget {budget:.1} ms), {measured}, {under}");
    let top: Vec<_> = summary["top"].as_array().into_iter().flatten().take(3).cloned().collect();
    let levers: Vec<_> = levers["levers"].as_array().into_iter().flatten().take(3).cloned().collect();
    let next = if levers.is_empty() {
        "frost profile summary  (inspect the full profile)"
    } else {
        "frost optimize try  (after trying the first lever)"
    };
    json!({"verdict": if over {"over"} else if part {"unknown"} else {"fits"}, "line": line, "target": target,
        "measured_on": "this machine", "target_measured": target == "desktop",
        "budget_ms": budget, "bound": summary["bound"], "display": display, "frame": frame, "top": top,
        "levers": levers, "gpu_unavailable": summary["gpu_unavailable"], "load": summary["load"], "next": next})
}

pub(crate) fn text(answer: &Value) -> String {
    let mut text = String::new();
    text += &format!("bound by {}", answer["bound"].as_str().unwrap_or("unknown").to_uppercase());
    if let Some(top) = answer["top"].as_array() {
        let stages: Vec<_> = top
            .iter()
            .map(|cost| {
                format!(
                    "{} {:.0} %",
                    cost["name"].as_str().unwrap_or_default(),
                    cost["share"].as_f64().unwrap_or(0.0) * 100.0
                )
            })
            .collect();
        text += &format!(": {}\n", stages.join(", "));
        text += "\n  cost                          own ms   share   where\n";
        for cost in top {
            text += &format!(
                "  {:<29} {:>6.2}   {:>3.0} %   {}\n",
                cost["name"].as_str().unwrap_or_default(),
                cost["ms"].as_f64().unwrap_or(0.0),
                cost["share"].as_f64().unwrap_or(0.0) * 100.0,
                cost["at"].as_str().unwrap_or_else(|| cost["kind"].as_str().unwrap_or("engine"))
            );
        }
    }
    if let Some(reason) = answer["gpu_unavailable"].as_str() {
        text += &format!("GPU timing: {reason}\n");
    }
    if let Some(load) = answer["load"]["average"].as_f64() {
        text += &format!("machine load: {load:.1}\n");
    }
    for (at, lever) in answer["levers"].as_array().into_iter().flatten().enumerate() {
        text += &format!(
            "\nlever {}: {} · picture: {}\n  {}\n",
            at + 1,
            lever["name"].as_str().unwrap_or_default(),
            lever["picture"].as_str().unwrap_or_default(),
            lever["how"].as_str().unwrap_or_default()
        );
    }
    text += &format!("\n{}\n", answer["line"].as_str().unwrap_or_default());
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_costs_and_result_last() {
        let summary = json!({"bound":"cpu", "display":{"fps":30,"scale":0.75}, "frame":{"median_ms":14.8,"p99_ms":20.4,"max_ms":24.0},
            "top":[{"name":"script","at":"Road.cs:212","ms":1.0,"share":0.6},
                {"name":"physics","ms":0.3,"share":0.2},{"name":"render","ms":0.2,"share":0.1},{"name":"fourth"}]});
        let answer = answer(&summary, &json!({"levers":[]}), "phone", 11.0);
        let text = text(&answer);
        let last = text.lines().last().unwrap();
        assert!(last.starts_with("OVER the phone budget by 9.4 ms at p99"), "{last}");
        assert!(
            last.ends_with("measured on this machine, not on a phone: only the budget is a phone's, under a cap of 30 pictures a second at scale 0.75"),
            "{last}"
        );
        assert_eq!(
            (&answer["measured_on"], &answer["target_measured"]),
            (&json!("this machine"), &json!(false))
        );
        // Measured in a tier, the line names it.
        let mut tiered = summary.clone();
        tiered["display"]["tier"] = json!("low");
        let line = super::answer(&tiered, &json!({"levers":[]}), "phone", 11.0)["line"].clone();
        assert!(line.as_str().unwrap().ends_with("at scale 0.75, in tier \"low\""), "{line}");
        let here = super::answer(&summary, &json!({"levers":[]}), "desktop", 14.0);
        let line = here["line"].as_str().unwrap();
        assert!(line.contains("; budget 14.0 ms), measured on this machine, under a cap of 30"), "{line}");
        let none = super::answer(&json!({"frame":{}}), &json!({"levers":[]}), "desktop", 14.0);
        assert!(none["line"].as_str().unwrap().ends_with("under no cap at scale 1"), "{none}");
        assert_eq!(here["target_measured"], true);
        assert!(text.contains("Road.cs:212") && !text.contains("fourth"));
        assert!(!text.contains("next:"));
        assert!(text.lines().count() < 40 && answer.to_string().len() <= 4096);
    }

    #[test]
    fn oversized_records_are_refused_whole() {
        let answer = answer(&json!({"top":[{"name":"雪".repeat(5000)}]}), &json!({}), "phone", 11.0);
        assert!(crate::golden::emit(true, &answer, &text(&answer)).is_err());
        assert!(crate::golden::emit(false, &answer, &text(&answer)).is_err());
    }
}
