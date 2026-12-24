//! `frost profile summary`: why a game's frames take what they take, in sentences; and
//! `frost profile ab`: the game beside a copy or a folder of changes on the same recorded
//! steps (the protocol's `profile.ab`).
//!
//! ```text
//! $ frost profile summary fixtures/ballast/game.toml
//! Frames 31–600 (570): median 2.41 ms, p99 3.90 ms, worst 6.02 ms. CPU-bound: ...
//! ```
//!
//! The game is played on its recorded input as `frost bench --draw` plays it: each step
//! drawn off-screen and the frame waited for until the graphics card has finished it, so
//! a frame's time is its whole cost. On a machine with no graphics adapter (`E0201`), an
//! agent's sandbox, the steps are played and not drawn: their scripts and physics are
//! measured, and every answer says that drawing was not. What is printed is the protocol's `profile.summary`
//! and `profile.spikes` over the measured frames, made by the same code
//! (`frost_remote::profiling`), so a person at a terminal and an agent over MCP read the
//! same sentences.

use std::path::PathBuf;

use frost_remote::Session;
use serde_json::json;

use crate::run::RunError;

const USAGE: &str = "Usage: frost profile summary GAME.toml [--steps N] [--warm N] [--budget-ms MS] [--tier NAME] [--json]\n       frost profile ab GAME.toml (--copy NAME | --folder DIR) [--steps N] [--rounds N] [--draw] [--json]";

/// Steps played when the game has no `replay` to say how many.
const STEPS: u64 = 600;
/// How many spikes are told, the worst that are not the machine's first.
const WORST: usize = 3;
/// How many are played again at most to find them.
const LOOKED_AT: usize = 12;

#[derive(Debug, Default, PartialEq)]
struct Options {
    /// `ab` rather than `summary`.
    ab: bool,
    golden: bool,
    target: Option<String>,
    /// The tier of the project file's `[tiers]` the game is measured in.
    tier: Option<String>,
    copy: Option<String>,
    folder: Option<PathBuf>,
    rounds: Option<u64>,
    draw: bool,
    game: Option<PathBuf>,
    steps: Option<u64>,
    warm: u64,
    budget_ms: Option<f64>,
    json: bool,
}

fn parse(args: &[String]) -> Result<Options, RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let explicit = args.first().map(String::as_str);
    let ab = explicit == Some("ab");
    let golden = !matches!(explicit, Some("summary" | "ab"));
    let mut rest = args[usize::from(!golden)..].iter();
    let mut options = Options { warm: 30, ab, golden, ..Options::default() };
    while let Some(arg) = rest.next() {
        let mut value =
            |flag: &str| rest.next().ok_or_else(|| wrong(format!("`{flag}` needs a number after it.")));
        match arg.as_str() {
            "--steps" | "--warm" | "--rounds" => {
                let text = value(arg)?;
                let number = text
                    .parse()
                    .map_err(|_| wrong(format!("`{arg} {text}` is not a whole number of steps.")))?;
                match arg.as_str() {
                    "--steps" => options.steps = Some(number),
                    "--rounds" => options.rounds = Some(number),
                    _ => options.warm = number,
                }
            }
            "--copy" if ab => {
                options.copy = Some(
                    rest.next()
                        .ok_or_else(|| wrong("`--copy` needs a copy's name after it.".into()))?
                        .clone(),
                )
            }
            "--folder" if ab => {
                options.folder = Some(PathBuf::from(
                    rest.next().ok_or_else(|| wrong("`--folder` needs a folder after it.".into()))?,
                ))
            }
            "--draw" if ab => options.draw = true,
            "--budget-ms" => {
                let text = value(arg)?;
                let ms: f64 =
                    text.parse().map_err(|_| wrong(format!("`--budget-ms {text}` is not milliseconds.")))?;
                if !(ms >= 0.0 && ms.is_finite()) {
                    return Err(wrong(format!("`--budget-ms {text}`: a budget is 0 milliseconds or more.")));
                }
                options.budget_ms = Some(ms);
            }
            "--target" if golden => {
                let target = value(arg)?;
                if !["desktop", "phone", "web"].contains(&target.as_str()) {
                    return Err(wrong("--target is desktop, phone or web.".into()));
                }
                options.target = Some(target.clone());
            }
            "--tier" if !ab => {
                let name =
                    rest.next().ok_or_else(|| wrong("`--tier` needs a tier's name after it.".into()))?;
                options.tier = Some(name.clone());
            }
            "--json" => options.json = true,
            flag if flag.starts_with("--") => {
                return Err(wrong(format!("`{flag}` is not an option of `frost profile summary`.")))
            }
            game if options.game.is_none() => options.game = Some(PathBuf::from(game)),
            more => return Err(wrong(format!("one game at a time: `{more}` is a second."))),
        }
    }
    if options.steps == Some(0) {
        return Err(wrong("`--steps 0` measures nothing. Give at least one step.".into()));
    }
    if ab && options.copy.is_some() == options.folder.is_some() {
        return Err(wrong(
            "`frost profile ab` compares the game with one change: give `--copy NAME` or `--folder DIR`."
                .into(),
        ));
    }
    Ok(options)
}

/// `frost profile`: plays, measures and prints.
pub(crate) fn profile(args: &[String]) -> Result<(), RunError> {
    let options = parse(args)?;
    let game = crate::golden::game(options.game.as_deref())?;
    let game = &game;
    frost_script::hold_prints();
    let mut session = Session::load(game)?;
    if options.ab {
        return ab(&mut session, &options);
    }
    if let Some(tier) = &options.tier {
        session.ask_tier(tier).map_err(|said| RunError::Usage(said, USAGE))?;
    }
    if let Some(ms) = options.budget_ms {
        let rule = frost_profile::rule();
        frost_profile::spike_rule(frost_profile::Rule { budget_ns: Some((ms * 1e6) as u64), ..rule });
    }
    let steps = options.steps.or(session.replay().map(|replay| replay.steps)).unwrap_or(STEPS);
    if steps == 0 {
        return Err(RunError::Usage("the recording has no steps to measure; give --steps N.".into(), USAGE));
    }
    let warm = options.warm.min(steps.saturating_sub(1));
    frost_profile::end_frame();
    let (mut first, mut drawn) = (0, true);
    for step in 0..steps {
        if step == warm {
            first = frost_profile::frame_number();
        }
        session.step_recorded()?;
        drawn = session.draw_and_wait()?;
        frost_profile::end_frame();
    }
    let last = frost_profile::frame_number() - 1;
    // The last frames' times on the graphics card come back over two more submits.
    for _ in 0..2 {
        session.draw_and_wait()?;
        frost_profile::end_frame();
    }
    // At most the frames the profiler keeps: the last of them.
    let from = first.max(last.saturating_sub(frost_profile::kept() as u64 - 1));
    // Whose time the worst were, by playing them again: the sentences below say it. On a busy
    // machine most are the machine's: those with more work counted are looked at first.
    let mut told = 0;
    let mut worst = if options.golden { Vec::new() } else { frost_profile::spikes() };
    worst.retain(|spike| (from..=last).contains(&spike.frame));
    worst.sort_by_key(|spike| !spike.worked());
    for spike in worst.into_iter().take(LOOKED_AT) {
        let whose = frost_remote::profiling::play_again(&mut session, spike)?;
        told += usize::from(whose != Some(frost_profile::Whose::Machine));
        if told == WORST {
            break;
        }
    }
    let summary = frost_remote::profiling::summary(&mut session, from, last);
    let spikes = frost_remote::profiling::spikes_answer(from.saturating_sub(1), WORST);
    if options.golden {
        let levers = crate::golden::call(&mut session, "optimize.levers", &serde_json::Map::new())?;
        let target = options.target.as_deref().unwrap_or("desktop");
        let budget = options.budget_ms.unwrap_or(if target == "phone" { 11.0 } else { 14.0 });
        let mut answer = crate::profile_verdict::answer(&summary, &levers, target, budget);
        let verb = if answer["levers"].as_array().is_some_and(|levers| levers.is_empty()) {
            "profile summary"
        } else {
            "optimize try"
        };
        answer["next"] = json!(crate::golden::command(verb, options.game.as_deref()));
        crate::golden::emit(options.json, &answer, &crate::profile_verdict::text(&answer))?;
        return Ok(());
    }
    let mut text = format!(
        "{}: {steps} steps played, {} ({warm} to warm up, not summed up)\n",
        frost_platform::slashed(game),
        if drawn { "each drawn off-screen and waited for" } else { "none drawn" }
    );
    if let Some(listed) = spikes["spikes"].as_array().filter(|listed| !listed.is_empty()) {
        let rule = &spikes["rule"];
        text +=
            &format!("spikes (frames over {} ms and {}× the median):\n", rule["held_to_ms"], rule["ratio"]);
        for spike in listed {
            text += &format!(
                "  frame {} ({}): {} ms, {}\n",
                spike["frame"],
                spike["whose"].as_str().or(spike["cause"].as_str()).unwrap_or_default(),
                spike["total_ms"],
                spike["why"].as_str().unwrap_or_default()
            );
        }
    }
    text += &format!("{}\n", summary["text"].as_str().unwrap_or_default());
    let mut answer = json!({"next": "frost optimize try", "game": frost_platform::slashed(game), "summary": summary, "spikes": spikes});
    if options.json {
        fit(&mut answer);
    }
    crate::golden::emit(options.json, &answer, &text)?;
    Ok(())
}

/// Makes `answer` short enough for one: each spike then says its steps, whose it was and how
/// long it took, and `profile.frame {step}` has the rest; if that is not enough the least of
/// them go, and `count` says how many there are.
fn fit(answer: &mut serde_json::Value) {
    let long = |answer: &serde_json::Value| answer.to_string().len() >= frost_remote::profiling::ANSWER_BYTES;
    if !long(answer) {
        return;
    }
    if let Some(told) = answer["spikes"].as_object_mut() {
        told.remove("text");
    }
    for spike in answer["spikes"]["spikes"].as_array_mut().into_iter().flatten() {
        if let Some(parts) = spike.as_object_mut() {
            parts.retain(|name, _| {
                ["steps", "whose", "again_ms", "total_ms", "cause"].contains(&name.as_str())
            });
        }
    }
    while long(answer) && answer["spikes"]["spikes"].as_array_mut().and_then(Vec::pop).is_some() {}
}

/// `frost profile ab`: the protocol's `profile.ab`, printed.
fn ab(session: &mut Session, options: &Options) -> Result<(), RunError> {
    let b = match (&options.copy, &options.folder) {
        (Some(copy), _) => json!({"copy": copy}),
        (_, Some(folder)) => json!({"folder": folder.to_string_lossy()}),
        _ => unreachable!("parse asks for one"),
    };
    let mut params = json!({"b": b, "draw": options.draw});
    if let Some(steps) = options.steps {
        params["steps"] = json!(steps);
    }
    if let Some(rounds) = options.rounds {
        params["rounds"] = json!(rounds);
    }
    let params = params.as_object().cloned().unwrap_or_default();
    let mut answer = frost_remote::call(session, frost_remote::Trust::Read, "profile.ab", &params)
        .map_err(|error| RunError::Usage(error.to_string(), USAGE))?;
    answer["next"] = json!(crate::next::command("profile"));
    crate::golden::emit(
        options.json,
        &answer,
        &format!("{}\n", answer["text"].as_str().unwrap_or_default()),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn an_answer_too_long_for_one_keeps_whose_every_spike_was() {
        let spike = json!({"steps": [70, 70], "whose": "game", "again_ms": 35.1, "total_ms": 36.2, "cause": "cpu", "why": "x".repeat(600)});
        let whole = json!({"summary": {"text": "y"}, "spikes": {"count": 1, "text": "z", "spikes": [spike]}});
        let mut short = whole.clone();
        fit(&mut short);
        assert_eq!(short, whole, "nothing goes from one that fits");
        let mut long = json!({"summary": {"text": "y".repeat(3_000)}, "spikes": {"count": 3, "text": "z", "spikes": [spike, spike, spike]}});
        fit(&mut long);
        assert!(long.to_string().len() < frost_remote::profiling::ANSWER_BYTES);
        let told = long["spikes"]["spikes"].as_array().unwrap();
        assert!(told.len() == 3 && told.iter().all(|spike| spike["whose"] == "game"), "{long}");
    }

    #[test]
    fn the_arguments_are_read_and_a_wrong_one_is_a_usage_error() {
        let options = parse(&args("summary g/game.toml --steps 90 --warm 5 --budget-ms 0 --json")).unwrap();
        assert_eq!(
            options,
            Options {
                game: Some(PathBuf::from("g/game.toml")),
                steps: Some(90),
                warm: 5,
                budget_ms: Some(0.0),
                json: true,
                ..Options::default()
            }
        );
        let tiered = parse(&args("g.toml --target phone --tier low")).unwrap();
        assert_eq!((tiered.target.as_deref(), tiered.tier.as_deref()), (Some("phone"), Some("low")));
        for (line, says) in [
            ("summary --tier", "needs a tier's name"),
            ("ab g.toml --copy a --tier low", "is not an option"),
            ("record g.toml", "one game at a time"),
            ("ab g.toml", "give `--copy NAME` or `--folder DIR`"),
            ("ab g.toml --copy a --folder b", "give `--copy NAME` or `--folder DIR`"),
            ("summary --copy a", "is not an option"),
            ("summary --steps", "needs a number"),
            ("summary --steps 0", "measures nothing"),
            ("summary --budget-ms -1", "0 milliseconds or more"),
            ("summary a.toml b.toml", "one game at a time"),
            ("summary --fast", "is not an option"),
        ] {
            let error = parse(&args(line)).unwrap_err().to_string();
            assert!(error.contains(says), "{line}: {error}");
        }
    }
}
