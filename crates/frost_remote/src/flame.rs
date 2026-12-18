//! `profile.flame`: where a stretch of steps spent its work and its time, as two trees a
//! flame graph draws, and what changed against another stretch.
//!
//! The work tree is the scripts' stacks sampled by count of work (`frost_profile`'s
//! `samples`): the same in every run of a recording, so a diff of two stretches, or of
//! two builds on the same steps, shows only what changed. The time tree is the step's
//! spans (`step_totals`): stages, scripts, engine calls by line, the picture drawn. Both
//! are per step, so stretches of different lengths compare.

use std::collections::HashMap;

use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::{RemoteError, Session};

/// How many nodes a tree keeps when not told: the largest, with what they run inside.
const NODES: u64 = 24;
/// The most a request may ask for.
const MOST_NODES: u64 = 500;

/// One node of a tree: its place (its parent's index and its own name), what it took in
/// itself and in all, per step.
#[derive(Clone, Debug)]
struct Node {
    parent: Option<usize>,
    name: String,
    at: Option<String>,
    total: f64,
    own: f64,
    /// Of a function in the work tree: its own work by the line it was at.
    lines: Vec<(u32, f64)>,
}

fn bad(problem: String) -> RemoteError {
    RemoteError::BadParams { command: "profile.flame".into(), problem }
}

fn range(args: &Value, last: u64) -> Result<(u64, u64), RemoteError> {
    let whole = |name: &str| match args.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_u64()
            .map(Some)
            .ok_or_else(|| bad(format!("\"{name}\" is {value}, and it is a step, 1 or more."))),
    };
    let to = whole("to")?.unwrap_or(last).min(last);
    let from = whole("from")?.unwrap_or(to.saturating_sub(frost_profile::RECORDS as u64 - 1)).max(1);
    Ok((from, to))
}

/// The work tree of steps `from` to `to`: each function of a sampled stack, merged with
/// the same function under the same caller, named `FILE:LINE` by the line it begins on
/// (0 for a file's own code), with its own work by the line it was at. Work units a
/// step: samples times the sampling interval.
fn work(from: u64, to: u64, steps: f64) -> Vec<Node> {
    let mut nodes: Vec<Node> = Vec::new();
    let mut index: HashMap<(Option<usize>, String, u32), usize> = HashMap::new();
    let per = frost_profile::SAMPLE_EVERY as f64 / steps.max(1.0);
    for (frames, count) in frost_profile::samples(from, to) {
        let value = count as f64 * per;
        let mut parent = None;
        for (depth, frame) in frames.iter().enumerate() {
            let key = (parent, frame.file.clone(), frame.function);
            let at = *index.entry(key).or_insert_with(|| {
                let name = format!("{}:{}", frame.file, frame.function);
                nodes.push(Node { parent, name, at: None, total: 0.0, own: 0.0, lines: Vec::new() });
                nodes.len() - 1
            });
            let node = &mut nodes[at];
            node.total += value;
            if depth + 1 == frames.len() {
                node.own += value;
                match node.lines.iter_mut().find(|(line, _)| *line == frame.line) {
                    Some((_, own)) => *own += value,
                    None => node.lines.push((frame.line, value)),
                }
            }
            parent = Some(at);
        }
    }
    for node in &mut nodes {
        node.lines.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    }
    nodes
}

/// The time tree of the same steps, from their records: milliseconds a step.
fn time(totals: &frost_profile::Totals) -> Vec<Node> {
    let steps = totals.steps.max(1) as f64;
    let mut nodes: Vec<Node> = totals
        .spans
        .iter()
        .map(|span| Node {
            parent: span.parent,
            name: span.name.clone(),
            at: span.at.clone(),
            total: span.total_ns as f64 / 1e6 / steps,
            own: span.total_ns as f64 / 1e6 / steps,
            lines: Vec::new(),
        })
        .collect();
    for at in 0..nodes.len() {
        if let Some(parent) = nodes[at].parent {
            nodes[parent].own -= nodes[at].total;
        }
    }
    for node in &mut nodes {
        node.own = node.own.max(0.0);
    }
    nodes
}

/// A node's names from the root, its own last: what matches it in another tree.
type Way = Vec<(String, Option<String>)>;

/// A node's path of names from the root: what matches it in another tree.
fn path(nodes: &[Node], at: usize) -> Way {
    let mut path = Vec::new();
    let mut here = Some(at);
    while let Some(at) = here {
        path.push((nodes[at].name.clone(), nodes[at].at.clone()));
        here = nodes[at].parent;
    }
    path.reverse();
    path
}

/// The `keep` largest nodes by total, with every node they run inside, as the answer's
/// records: each with its parent's index in the same list, and with `was`, what the same
/// place took in `against`, when one is given.
fn answer(nodes: &[Node], against: Option<&[Node]>, keep: usize, round: fn(f64) -> f64) -> Vec<Value> {
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by(|a, b| nodes[*b].total.total_cmp(&nodes[*a].total));
    // What changed most is kept too, so a diff shows it even when it is small now.
    let was: Option<HashMap<Way, f64>> =
        against.map(|before| (0..before.len()).map(|at| (path(before, at), before[at].total)).collect());
    if let Some(was) = &was {
        let change = |at: usize| (nodes[at].total - was.get(&path(nodes, at)).copied().unwrap_or(0.0)).abs();
        order.sort_by(|a, b| {
            change(*b).total_cmp(&change(*a)).then(nodes[*b].total.total_cmp(&nodes[*a].total))
        });
    }
    let mut kept = vec![false; nodes.len()];
    for &at in order.iter().take(keep) {
        let mut here = Some(at);
        while let Some(at) = here.filter(|at| !kept[*at]) {
            kept[at] = true;
            here = nodes[at].parent;
        }
    }
    let listed: Vec<usize> = (0..nodes.len()).filter(|at| kept[*at]).collect();
    let place: HashMap<usize, usize> = listed.iter().enumerate().map(|(i, at)| (*at, i)).collect();
    listed
        .iter()
        .map(|&at| {
            let node = &nodes[at];
            let mut value = json!({
                "name": node.name,
                "at": node.at,
                "parent": node.parent.and_then(|parent| place.get(&parent)),
                "total": round(node.total),
                "own": round(node.own),
            });
            if let Some(was) = &was {
                value["was"] = json!(round(was.get(&path(nodes, at)).copied().unwrap_or(0.0)));
            }
            if !node.lines.is_empty() {
                let file = node.name.rsplit_once(':').map_or("", |(file, _)| file);
                let lines = node
                    .lines
                    .iter()
                    .take(3)
                    .map(|(line, own)| json!({"at": format!("{file}:{line}"), "own": round(*own)}));
                value["lines"] = json!(lines.collect::<Vec<_>>());
            }
            value
        })
        .collect()
}

fn units(value: f64) -> f64 {
    value.round()
}

fn ms(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

pub(crate) fn profile_flame(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let params = json!({
        "from": args.get("from"),
        "to": args.get("to"),
        "nodes": args.get("nodes"),
        "against": args.get("against"),
    });
    let last = session.steps();
    let (from, to) = range(&params, last)?;
    let keep = match params.get("nodes") {
        None | Some(Value::Null) => NODES,
        Some(value) => value
            .as_u64()
            .filter(|nodes| (1..=MOST_NODES).contains(nodes))
            .ok_or_else(|| bad(format!("\"nodes\" is {value}, and it is 1 to {MOST_NODES}.")))?,
    } as usize;
    let totals = frost_profile::step_totals(from, to);
    let steps = totals.steps as f64;
    let (work_now, time_now) = (work(from, to, steps), time(&totals));
    let against = match params.get("against") {
        None | Some(Value::Null) => None,
        Some(other) if other.is_object() => {
            let (from, to) = range(other, last)?;
            let totals = frost_profile::step_totals(from, to);
            Some((from, to, work(from, to, totals.steps as f64), time(&totals), totals.steps))
        }
        Some(other) => {
            return Err(bad(format!("\"against\" is {other}, and it is {{from, to}}, a stretch of steps.")))
        }
    };
    let work_tree = answer(&work_now, against.as_ref().map(|a| a.2.as_slice()), keep, units);
    let time_tree = answer(&time_now, against.as_ref().map(|a| a.3.as_slice()), keep, ms);
    let text =
        text(&work_now, &time_now, against.as_ref().map(|a| (a.2.as_slice(), a.3.as_slice())), totals.steps);
    Ok(json!({
        "from": totals.from,
        "to": totals.to,
        "steps": totals.steps,
        "every": frost_profile::SAMPLE_EVERY,
        "work": work_tree,
        "time": time_tree,
        "against": against.as_ref().map(|(from, to, _, _, steps)| json!({"from": from, "to": to, "steps": steps})),
        "text": text,
    }))
}

/// The sentences: the lines that do the most work and take the most time themselves,
/// and, against another stretch, what changed most.
fn text(work: &[Node], time: &[Node], against: Option<(&[Node], &[Node])>, steps: u64) -> String {
    if steps == 0 {
        return "No step of the range is kept: nothing to draw.".to_owned();
    }
    let top = |nodes: &[Node], show: &dyn Fn(f64) -> String| {
        let mut order: Vec<&Node> = nodes.iter().filter(|node| node.own > 0.0).collect();
        order.sort_by(|a, b| b.own.total_cmp(&a.own));
        order
            .iter()
            .take(3)
            .map(|node| format!("{} {}", node.name, show(node.own)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut said = vec![format!("{steps} steps.")];
    // The lines that did the most work themselves, whichever function they are in.
    let mut lines: Vec<(String, f64)> = work
        .iter()
        .flat_map(|node| {
            let file = node.name.rsplit_once(':').map_or("", |(file, _)| file).to_owned();
            node.lines.iter().map(move |(line, own)| (format!("{file}:{line}"), *own))
        })
        .collect();
    lines.sort_by(|a, b| b.1.total_cmp(&a.1));
    match lines.is_empty() {
        true => said.push(
            "No script work was sampled: the scripts did less than one sample's work, or none ran."
                .to_owned(),
        ),
        false => {
            let named: Vec<String> =
                lines.iter().take(3).map(|(at, own)| format!("{at} {own:.0} units")).collect();
            said.push(format!("Most script work a step, at the line: {}.", named.join(", ")));
        }
    }
    if !time.is_empty() {
        said.push(format!("Most time a step, its own: {}.", top(time, &|v| format!("{v:.3} ms"))));
    }
    if let Some((was_work, _)) = against {
        let mut changes: Vec<(String, f64, f64)> = work
            .iter()
            .enumerate()
            .map(|(at, node)| {
                let key = path(work, at);
                let was =
                    (0..was_work.len()).find(|w| path(was_work, *w) == key).map_or(0.0, |w| was_work[w].own);
                (node.name.clone(), was, node.own)
            })
            .filter(|(_, was, now)| (now - was).abs() >= 1.0)
            .collect();
        changes.sort_by(|a, b| (b.2 - b.1).abs().total_cmp(&(a.2 - a.1).abs()));
        said.push(match changes.is_empty() {
            true => {
                "Against the other stretch the scripts' work a step is the same, line for line.".to_owned()
            }
            false => format!(
                "Against the other stretch, work a step: {}.",
                changes
                    .iter()
                    .take(3)
                    .map(|(name, was, now)| format!("{name} {was:.0} → {now:.0}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        });
    }
    said.join(" ")
}

/// Kept so the arithmetic of a tree can be checked alone.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_node_s_own_time_is_its_total_less_what_ran_inside_it() {
        let totals = frost_profile::Totals {
            from: 1,
            to: 2,
            steps: 2,
            spans: vec![
                frost_profile::StepSpan {
                    name: "step".into(),
                    count: 2,
                    total_ns: 4_000_000,
                    parent: None,
                    at: None,
                },
                frost_profile::StepSpan {
                    name: "scripts".into(),
                    count: 2,
                    total_ns: 3_000_000,
                    parent: Some(0),
                    at: None,
                },
            ],
        };
        let nodes = time(&totals);
        assert_eq!((nodes[0].total, nodes[0].own, nodes[1].own), (2.0, 0.5, 1.5));
        // Against a stretch where scripts took nothing, scripts changed most: it is kept
        // first, with what it runs inside.
        let before = vec![Node { total: 2.0, ..nodes[0].clone() }];
        assert!(nodes[0].lines.is_empty());
        let listed = answer(&nodes, Some(&before), 1, ms);
        assert_eq!(listed.len(), 2, "what changed most and what it runs inside: {listed:?}");
        assert_eq!(
            (&listed[1]["name"], &listed[1]["parent"], &listed[1]["was"]),
            (&json!("scripts"), &json!(0), &json!(0.0))
        );
        assert_eq!(listed[0]["was"], 2.0);
    }
}
