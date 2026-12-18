//! `profile.ab`: two versions of a game played on the same recorded steps, compared
//! step by step.
//!
//! Every step is deterministic, so both sides play exactly the same game as long as
//! their checksums agree, and what differs between them is the code or data, never the
//! content. That makes three answers possible that a comparison of two separate runs
//! cannot give:
//!
//! - **identical**: whether the two play the same world at every step, and where they
//!   first part when they do not (then only the steps before are compared);
//! - **exact**: the scripts' work, step by step and by line (their stacks sampled by
//!   count of work), the same in every run, so any difference is real;
//! - **timed**: each step's time on one side against the same step's on the other, as
//!   pairs. Each side is played `rounds` times, alternately (A B, B A, ...) so that heat
//!   and load fall on both alike, and each step keeps its fastest round; the answer is the
//!   median of the per-step ratios with the quartiles around it. A change is faster or
//!   slower only when both quartiles say so.
//!
//! Each play is on a thread of its own: the profiler keeps a table per thread.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::{RemoteError, Session};

/// Rounds each side is played when not told.
const ROUNDS: u64 = 3;
/// The most steps compared: as many as the profiler keeps samples for.
const MOST_STEPS: u64 = frost_profile::RECORDS as u64;

fn bad(problem: String) -> RemoteError {
    RemoteError::BadParams { command: "profile.ab".into(), problem }
}

/// One side: the game's own files, a copy's, or a folder's read over the game's.
#[derive(Clone, Debug)]
enum Side {
    Game,
    Copy(String),
    Folder(PathBuf),
}

impl Side {
    fn of(value: Option<&Value>, name: &str) -> Result<Self, RemoteError> {
        match value {
            None | Some(Value::Null) => Ok(Self::Game),
            Some(Value::String(word)) if word == "game" => Ok(Self::Game),
            Some(Value::Object(side)) => {
                match (side.get("copy").and_then(Value::as_str), side.get("folder").and_then(Value::as_str)) {
                    (Some(copy), None) => Ok(Self::Copy(copy.to_owned())),
                    (None, Some(folder)) => Ok(Self::Folder(PathBuf::from(folder))),
                    _ => Err(bad(format!(
                        "\"{name}\" is {}: give {{copy: NAME}} or {{folder: PATH}}, or \"game\".",
                        Value::Object(side.clone())
                    ))),
                }
            }
            Some(other) => {
                Err(bad(format!("\"{name}\" is {other}: give \"game\", {{copy: NAME}} or {{folder: PATH}}.")))
            }
        }
    }

    fn named(&self) -> String {
        match self {
            Self::Game => "the game".to_owned(),
            Self::Copy(name) => format!("copy {name}"),
            Self::Folder(folder) => format!("the game with {} over it", frost_platform::slashed(folder)),
        }
    }

    fn load(&self, game: &Path) -> Result<Session, String> {
        let folder = game.parent().unwrap_or(Path::new("")).to_owned();
        match self {
            Self::Game => Session::load(game),
            Self::Copy(name) => {
                let file = game.file_name().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("game.toml"));
                Session::load(&folder.join(".frost/copies").join(name).join(file))
            }
            Self::Folder(over) => Session::load_over(game, std::slice::from_ref(over), &[], &folder),
        }
        .map_err(|error| error.to_string())
    }
}

/// What one play of a side measured: each step's time, work and checksum, and (on the
/// first play) its scripts' work by line.
struct Played {
    steps: Vec<(u64, u64, u64)>,
    lines: BTreeMap<String, u64>,
}

fn play(side: &Side, game: &Path, steps: u64, draw: bool, lines: bool) -> Result<Played, String> {
    let (side, game) = (side.clone(), game.to_owned());
    std::thread::spawn(move || {
        let mut session = side.load(&game)?;
        let mut each = Vec::with_capacity(steps as usize);
        while session.steps() < steps {
            let (work, started) = (session.script_work(), Instant::now());
            session.step_recorded().map_err(|error| error.to_string())?;
            if draw {
                session.draw_as_played().map_err(|error| error.to_string())?;
                session.wait_for_device();
            }
            let ns = started.elapsed().as_nanos() as u64;
            each.push((ns, session.script_work().saturating_sub(work), session.checksum()));
        }
        let mut by_line = BTreeMap::new();
        if lines {
            // The last step's samples are kept once another begins.
            let _ = session.step_recorded();
            for (frames, count) in frost_profile::samples(1, steps) {
                if let Some(frame) = frames.last() {
                    *by_line.entry(format!("{}:{}", frame.file, frame.line)).or_default() +=
                        count * frost_profile::SAMPLE_EVERY;
                }
            }
        }
        Ok(Played { steps: each, lines: by_line })
    })
    .join()
    .map_err(|_| "it stopped on the way".to_owned())?
}

fn quantile(sorted: &[f64], share: f64) -> f64 {
    sorted.get(((sorted.len().saturating_sub(1)) as f64 * share).round() as usize).copied().unwrap_or(1.0)
}

pub(crate) fn profile_ab(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let (a, b) = (Side::of(args.get("a"), "a")?, Side::of(args.get("b"), "b")?);
    let whole = |name: &str, low: u64, high: u64| match args.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .filter(|n| (low..=high).contains(n))
            .map(Some)
            .ok_or_else(|| bad(format!("\"{name}\" is {value}, and it is {low} to {high}."))),
    };
    let recorded = session.replay().map(|replay| replay.steps).unwrap_or(600);
    let steps = whole("steps", 1, MOST_STEPS)?.unwrap_or(recorded.min(MOST_STEPS));
    let rounds = whole("rounds", 1, 9)?.unwrap_or(ROUNDS);
    let draw = args.get("draw").and_then(Value::as_bool).unwrap_or(false);
    let game = session.path().to_owned();
    let failed = |side: &Side, why: String| bad(format!("{} cannot be played: {why}", side.named()));
    // A B, then B A, ...: each side's step keeps its fastest round.
    let (mut fastest_a, mut fastest_b): (Vec<u64>, Vec<u64>) = (Vec::new(), Vec::new());
    let (mut first_a, mut first_b) = (None, None);
    for round in 0..rounds {
        let order: [(&Side, bool); 2] =
            if round % 2 == 0 { [(&a, true), (&b, false)] } else { [(&b, false), (&a, true)] };
        for (side, is_a) in order {
            let played = play(side, &game, steps, draw, round == 0).map_err(|why| failed(side, why))?;
            let fastest = if is_a { &mut fastest_a } else { &mut fastest_b };
            if fastest.is_empty() {
                *fastest = played.steps.iter().map(|(ns, ..)| *ns).collect();
            } else {
                for (kept, (ns, ..)) in fastest.iter_mut().zip(&played.steps) {
                    *kept = (*kept).min(*ns);
                }
            }
            let first = if is_a { &mut first_a } else { &mut first_b };
            if first.is_none() {
                *first = Some(played);
            }
        }
    }
    let (first_a, first_b) = (first_a.expect("one round"), first_b.expect("one round"));
    // Where the two first play another world: only the steps before are the same game.
    let parted = first_a.steps.iter().zip(&first_b.steps).position(|(a, b)| a.2 != b.2);
    let same = parted.unwrap_or(steps as usize);
    let work = |played: &Played| played.steps[..same].iter().map(|(_, work, _)| work).sum::<u64>();
    let (work_a, work_b) = (work(&first_a), work(&first_b));
    let work_step = first_a.steps[..same].iter().zip(&first_b.steps[..same]).position(|(a, b)| a.1 != b.1);
    let mut lines: Vec<(String, u64, u64)> = first_a
        .lines
        .keys()
        .chain(first_b.lines.keys())
        .map(|line| {
            (
                line.clone(),
                first_a.lines.get(line).copied().unwrap_or(0),
                first_b.lines.get(line).copied().unwrap_or(0),
            )
        })
        .filter(|(_, was, now)| was != now)
        .collect();
    lines.sort_by(|x, y| y.1.abs_diff(y.2).cmp(&x.1.abs_diff(x.2)).then(x.0.cmp(&y.0)));
    lines.dedup_by(|x, y| x.0 == y.0);
    lines.truncate(5);
    let mut ratios: Vec<f64> = fastest_a[..same]
        .iter()
        .zip(&fastest_b[..same])
        .filter(|(a, _)| **a > 0)
        .map(|(a, b)| *b as f64 / *a as f64)
        .collect();
    ratios.sort_by(f64::total_cmp);
    let (low, median, high) = (quantile(&ratios, 0.25), quantile(&ratios, 0.5), quantile(&ratios, 0.75));
    let total = |fastest: &[u64]| fastest[..same].iter().sum::<u64>() as f64 / 1e6;
    let (ms_a, ms_b) = (total(&fastest_a), total(&fastest_b));
    let verdict = match () {
        _ if high < 1.0 => "faster",
        _ if low > 1.0 => "slower",
        _ => "within_noise",
    };
    let percent = |ratio: f64| (ratio - 1.0) * 100.0;
    let mut text = vec![match parted {
        None => {
            let first = a.named();
            let first = first[..1].to_uppercase() + &first[1..];
            format!("{first} and {} play the same world at every one of {steps} steps.", b.named())
        }
        Some(at) => format!("They part at step {}: only the {at} steps before it are compared.", at + 1),
    }];
    text.push(match (work_a == work_b, work_step) {
        (true, None) => {
            format!("The scripts' work is the same, step for step ({work_a} loop turns and calls).")
        }
        (_, step) => format!(
            "The scripts' work is {work_a} against {work_b} ({:+.2} %){}{}.",
            percent(work_b as f64 / work_a.max(1) as f64),
            step.map_or(String::new(), |at| format!(", first different at step {}", at + 1)),
            match lines.is_empty() {
                true => String::new(),
                false => format!(
                    "; by line (sampled): {}",
                    lines
                        .iter()
                        .take(3)
                        .map(|(line, was, now)| format!("{line} {was} → {now}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            }
        ),
    });
    text.push(format!(
        "Time, each step against the same step, the fastest of {rounds} rounds each: {} is {} ({:+.1} % at the median, {:+.1} % to {:+.1} % between the quartiles; {:.1} ms against {:.1} ms in all).",
        b.named(),
        verdict.replace('_', " "),
        percent(median),
        percent(low),
        percent(high),
        ms_b,
        ms_a
    ));
    let round3 = |value: f64| (value * 1000.0).round() / 1000.0;
    Ok(json!({
        "a": a.named(),
        "b": b.named(),
        "steps": steps,
        "rounds": rounds,
        "identical": parted.is_none(),
        "parted_at": parted.map(|at| at + 1),
        "exact": {
            "work": [work_a, work_b],
            "first_step": work_step.map(|at| at + 1),
            "lines": lines.iter().map(|(line, was, now)| json!({"at": line, "a": was, "b": now})).collect::<Vec<_>>(),
        },
        "timed": {
            "verdict": verdict,
            "ratio": round3(median),
            "quartiles": [round3(low), round3(high)],
            "ms": [round3(ms_a), round3(ms_b)],
        },
        "text": text.join(" "),
    }))
}
