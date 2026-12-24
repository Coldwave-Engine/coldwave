//! `profile.summary`, `profile.spikes` and `profile.watch`: what the profiler keeps,
//! answered for a reader. The numbers are `frost_profile`'s; what is made here is which
//! of them matter and the sentences that say so, in one place, so the protocol, the MCP
//! tools and `frost profile summary` say the same.
//!
//! A summary leads with what bounds the frame (the graphics card, the processor, or the
//! display's refresh when both fit in it), then the costs ranked by their share of the
//! median frame and named where they are (a pass by its graph name, a script's cost by
//! `FILE:LINE`), the work a frame does, the spikes, and what changed since the summary
//! before. A number that is not measured is null with the reason, never 0.

use std::cell::RefCell;

use frost_profile::{Cause, FrameRow, Spike, Spread, Whose};
use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::commands::milliseconds;
use crate::{RemoteError, Session};

/// The frames a summary covers when not told: the last 600, ten seconds at 60 a second.
const RECENT: u64 = 600;
/// How many costs a summary ranks.
const TOP: usize = 8;
/// How many of the scripts' functions a summary names.
const FUNCTIONS: usize = 5;
/// How many spans and passes a spike in `profile.spikes` names: the longest.
const SPIKE_PARTS: usize = 3;
/// The most bytes an answer for an agent is held to (`profile.summary`, `profile.spikes`
/// with its default `worst`, `optimize.try`): a few kilobytes, never a trace.
pub const ANSWER_BYTES: usize = 4_096;
/// What waits for the display rather than doing work: never a cost.
const WAITS: [&str; 3] = frost_profile::WAITS;
/// A change smaller than this share, or than [`STEADY_NS`], is not said to have changed.
const STEADY: f64 = 0.2;
const STEADY_NS: u64 = 100_000;

/// A summary's median frame and its costs by name.
type Said = (u64, Vec<(String, u64)>);

thread_local! {
    /// The last summary's: what the next one says changed.
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    static LAST: RefCell<Option<Said>> = const { RefCell::new(None) };
}

/// One cost a summary ranks.
#[derive(Clone, Debug)]
struct Cost {
    name: String,
    /// Nanoseconds a frame: a span's own time (without what ran inside it) over the
    /// frames of the range, or a pass's median.
    ns: u64,
    kind: &'static str,
    at: Option<String>,
}

fn bad(command: &str, problem: String) -> RemoteError {
    RemoteError::BadParams { command: command.into(), problem }
}

fn whole(args: &Args, command: &str, name: &str) -> Result<Option<u64>, RemoteError> {
    match args.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value.as_u64().map(Some).ok_or_else(|| {
            bad(command, format!("\"{name}\" is {value}, and it is a whole number, 0 or more."))
        }),
    }
}

fn ms(ns: u64) -> String {
    let value = ns as f64 / 1e6;
    if value >= 10.0 {
        format!("{value:.1}")
    } else {
        format!("{value:.2}")
    }
}

/// Why the graphics card's time is not known, for a session: none when it is.
fn no_gpu(session: &Session, timed: bool) -> Option<&'static str> {
    match (timed, session.times_passes()) {
        (true, _) => None,
        (false, None) if session.blind => Some("this machine has no graphics adapter (E0201): the steps were played and nothing was drawn, so neither the card's part of a frame nor the processor's part of drawing it was measured"),
        (false, None) => Some("nothing is drawn in this session, so the graphics card does no work for it"),
        (false, Some(false)) => Some("this graphics device has no timestamp queries (WebGL2, the iOS simulator, or a driver without them)"),
        (false, Some(true)) => Some("no frame in the range had its graphics card's time back yet"),
    }
}

pub(crate) fn profile_summary(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let to = whole(args, "profile.summary", "to")?.unwrap_or(u64::MAX);
    let last = frost_profile::frame_number().saturating_sub(1).min(to);
    let from = whole(args, "profile.summary", "from")?.unwrap_or(last.saturating_sub(RECENT - 1).max(1));
    Ok(summary(session, from, last))
}

/// The summary of frames `from` to `to`, as `profile.summary` answers.
pub fn summary(session: &mut Session, from: u64, to: u64) -> Value {
    let frames = frost_profile::frames(from, to);
    let rows = frost_profile::frame_rows(frames.from, frames.to);
    if rows.is_empty() {
        return json!({
            "from": 0, "to": 0, "frames": 0,
            "text": "No frames are kept in this range. Step the game, then ask for the recent frames.",
            "bound": null, "frame": null, "top": [], "counters": {}, "spikes": 0, "gpu_unavailable": null,
            "gpu_overlapped": null, "scripts": null, "sky": null, "fur": null, "window": null, "display": crate::commands::display(session), "kept": frost_profile::kept(),
        });
    }
    let n = rows.len() as u64;
    let mut totals: Vec<u64> = rows.iter().map(|row| row.total_ns).collect();
    totals.sort_unstable();
    let p99 = totals[((totals.len() * 99).div_ceil(100)).saturating_sub(1)];
    let median = frames.total.median_ns;
    let wait =
        |name: &str| frames.spans.iter().find(|span| span.name == name).map_or(0, |span| span.median_ns);
    let cpu = median.saturating_sub(WAITS.iter().map(|name| wait(name)).sum());
    let gpu = frames.gpu.as_ref().map(|gpu| gpu.median_ns);
    let period = frost_profile::period();
    let presenting = rows.iter().filter(|row| row.present_ns > 0).count() * 2 > rows.len();
    let bound = bound(Pace { median, cpu, gpu, period, missed: frames.missed, presenting });
    let mut top = costs(&frames.passes, &rows, n);
    // The scripts apart, whatever else is larger: what the collector takes, and the functions
    // that take most themselves.
    let collector = top.iter().find(|cost| cost.name == frost_profile::COLLECT).map(|cost| cost.ns);
    let function = |cost: &&Cost| cost.name == frost_profile::FUNCTION || cost.name.ends_with("()");
    let functions: Vec<Cost> = top.iter().filter(function).take(FUNCTIONS).cloned().collect();
    top.truncate(TOP);
    // A frame's work over the frames that did it: what was drawn over those that drew a
    // picture, the scripts' over those that stepped (a request that only reads does
    // neither, and is no frame of the game's).
    let medians = |of: fn(&FrameRow) -> bool, pick: fn(&FrameRow) -> u64| {
        let mut values: Vec<u64> = rows.iter().filter(|row| of(row)).map(pick).collect();
        values.sort_unstable();
        values.get(values.len() / 2).copied().unwrap_or(0)
    };
    let drew = |row: &FrameRow| row.drew.is_some();
    let stepped = |row: &FrameRow| row.steps.is_some();
    let (draws, triangles, work) = (
        medians(drew, |row| row.draw_calls),
        medians(drew, |row| row.triangles),
        medians(stepped, |row| row.script_work),
    );
    let spikes: Vec<Spike> = frost_profile::spikes()
        .into_iter()
        .filter(|spike| spike.until >= frames.from && spike.frame <= frames.to)
        .collect();
    let reason = no_gpu(session, gpu.is_some());
    let overlapped = rows.iter().any(|row| row.gpu_overlapped);

    let mut text = vec![format!(
        "Frames {}–{} ({n}): median {} ms, p99 {} ms, worst {} ms{}.",
        frames.from,
        frames.to,
        ms(median),
        ms(p99),
        ms(frames.total.max_ns),
        match frames.missed {
            0 => String::new(),
            missed => format!(", {missed} refreshes of the display missed"),
        }
    )];
    if let Some(((width, height), scale, vsync)) = session.window() {
        let points = |pixels: u32| (f64::from(pixels) / f64::from(scale.max(0.01))).round();
        text.push(format!(
            "The window draws {width}x{height} pixels ({}x{} points, {scale} pixels a point){}.",
            points(width),
            points(height),
            if vsync { "" } else { ", uncapped" }
        ));
    }
    text.push(shown(session.displayed(), session.tier()));
    text.push(match (bound, gpu) {
        ("vsync", gpu) => format!(
            "Paced by the display: the processor's {} ms{} fit in the {} ms frame it shows.",
            ms(cpu),
            gpu.map_or(String::new(), |gpu| format!(" and the graphics card's {} ms", ms(gpu))),
            ms(median)
        ),
        ("gpu", Some(gpu)) => {
            format!(
                "GPU-bound: the graphics card takes {} ms of the median frame, the processor {} ms.",
                ms(gpu),
                ms(cpu)
            )
        }
        (_, Some(gpu)) => {
            format!(
                "CPU-bound: the processor takes {} ms of the median frame, the graphics card {} ms.",
                ms(cpu),
                ms(gpu)
            )
        }
        (_, None) if session.blind => {
            format!("The steps take {} ms of the processor; {}.", ms(cpu), reason.unwrap_or_default())
        }
        (_, None) => format!(
            "The processor takes {} ms of the median frame; the graphics card's time is not known: {}.",
            ms(cpu),
            reason.unwrap_or("not measured")
        ),
    });
    if !top.is_empty() {
        let named: Vec<String> = top
            .iter()
            .take(4)
            .map(|cost| {
                let at = cost.at.as_ref().map_or(String::new(), |at| format!(" at {at}"));
                let share = cost.ns as f64 * 100.0 / median.max(1) as f64;
                format!("{} {} ms{at} ({share:.0}%, {})", cost.name, ms(cost.ns), cost.kind)
            })
            .collect();
        text.push(format!("The largest costs a frame: {}.", named.join(", ")));
        if overlapped && top.iter().take(4).any(|cost| cost.kind == "gpu") {
            text.push(
                "The card began passes before the ones before them ended: a pass's time is what it added after them."
                    .to_owned(),
            );
        }
    }
    text.push(if session.blind {
        format!("A median step: {work} script work.")
    } else {
        format!(
            "A median frame drawn: {draws} draw calls, {triangles} triangles; a median step: {work} script work."
        )
    });
    if !functions.is_empty() {
        let named = functions.iter().take(3).filter_map(|cost| Some((cost.at.as_ref()?, cost.ns)));
        let named: Vec<String> = named.map(|(at, ns)| format!("{at} {} ms", ms(ns))).collect();
        text.push(format!(
            "In the scripts, the functions that take most themselves, a frame: {}; Luau's collector {} ms.",
            named.join(", "),
            ms(collector.unwrap_or(0))
        ));
    }
    // The physical sky (`frost_render`'s `sky` span): what it takes, and how often its light
    // was worked out again (`sky.slice`), which a sky that does not change never needs.
    let span = |name: &str| frames.spans.iter().find(|span| span.name == name);
    let sky = span("sky").map(|sky| (sky, span("sky.slice").map_or(0, |slice| slice.frames)));
    if let Some((sky, sliced)) = sky {
        text.push(format!(
            "The physical sky takes {} ms of the processor a frame ({} ms at most); its light was worked out again on {sliced} of {} frames.",
            ms(sky.median_ns),
            ms(sky.max_ns),
            sky.frames
        ));
    }
    let fur = fur(session);
    if let Some(fur) = &fur {
        let things = fur["things"].as_array().into_iter().flatten().take(3);
        let named = things.map(|thing| {
            let name = thing["name"].as_str().or(thing["entity"].as_str()).unwrap_or_default();
            format!("{name} {}", thing["tufts"])
        });
        text.push(format!(
            "Fur draws {} tufts now, each a ribbon of up to eight hairs, on {} thing{}; the most: {}.",
            fur["tufts"],
            fur["drawn"],
            if fur["drawn"] == 1 { "" } else { "s" },
            named.collect::<Vec<_>>().join(", ")
        ));
    }
    if let Some(worst) = spikes.first() {
        text.push(format!(
            "{} spike{}; the worst at frame {}{}: {} ms against a {} ms median. {}",
            spikes.len(),
            if spikes.len() == 1 { "" } else { "s" },
            worst.frame,
            worst.row.drew.map_or(String::new(), |step| format!(" (step {step})")),
            ms(worst.row.total_ns.max(worst.row.gpu_ns.unwrap_or(0))),
            ms(worst.median_ns),
            why(worst) + &replay(worst)
        ));
    }
    let load = load();
    if let Some(busy) = busy(&load) {
        text.push(busy);
    }
    if let Some(changed) = changes(median, &top) {
        text.push(changed);
    }
    LAST.with_borrow_mut(|last| {
        *last = Some((median, top.iter().map(|cost| (cost.name.clone(), cost.ns)).collect()))
    });

    let spread = |spread: &Option<Spread>| spread.as_ref().map(|spread| milliseconds(spread.median_ns));
    json!({
        "from": frames.from,
        "to": frames.to,
        "frames": n,
        "text": text.join(" "),
        // What bounds a frame that was not drawn is not known.
        "bound": (!session.blind).then_some(bound),
        "frame": {
            "median_ms": milliseconds(median),
            "p99_ms": milliseconds(p99),
            "max_ms": milliseconds(frames.total.max_ns),
            "cpu_ms": milliseconds(cpu),
            "gpu_ms": spread(&frames.gpu),
            "present_ms": spread(&frames.present),
            "missed": frames.missed,
            "period_ms": milliseconds(period),
        },
        "top": top.iter().map(|cost| json!({
            "name": cost.name,
            "ms": milliseconds(cost.ns),
            "share": (cost.ns as f64 / median.max(1) as f64 * 1000.0).round() / 1000.0,
            "kind": cost.kind,
            "at": cost.at,
        })).collect::<Vec<_>>(),
        "scripts": (!functions.is_empty()).then(|| json!({
            "collector_ms": milliseconds(collector.unwrap_or(0)),
            "functions": functions.iter().map(|cost| json!({"at": cost.at, "ms": milliseconds(cost.ns)})).collect::<Vec<_>>(),
        })),
        "counters": {
            "draw_calls": draws,
            "triangles": triangles,
            "script_work": work,
            "levels": frost_profile::levels().into_iter().map(|(name, value)| (name.to_owned(), json!(value))).collect::<serde_json::Map<_, _>>(),
        },
        "sky": sky.map(|(sky, sliced)| json!({
            "median_ms": milliseconds(sky.median_ns),
            "max_ms": milliseconds(sky.max_ns),
            "frames": sky.frames,
            "worked_out": sliced,
        })),
        "fur": fur,
        "spikes": spikes.len(),
        "gpu_unavailable": reason,
        "gpu_overlapped": gpu.map(|_| overlapped),
        "window": crate::commands::window(session),
        "display": crate::commands::display(session),
        "kept": frost_profile::kept(),
        "load": load,
    })
}

/// The tufts of hair a picture of the world as it stands draws, in all and of the five things
/// that have the most: worked out, not drawn, so it needs no graphics card. None with no fur.
fn fur(session: &mut Session) -> Option<Value> {
    let game = &mut session.game;
    #[cfg(feature = "render")]
    let drawn = game.painter.tufts(&game.world);
    #[cfg(not(feature = "render"))]
    let drawn: Vec<(frost_core::Entity, u32)> = Vec::new();
    let things = drawn.iter().take(5).map(|(entity, tufts)| {
        json!({
            "entity": crate::commands::id(*entity),
            "name": game.world.name_of(*entity),
            "tufts": tufts,
        })
    });
    let all: u64 = drawn.iter().map(|(_, tufts)| u64::from(*tufts)).sum();
    (!drawn.is_empty())
        .then(|| json!({"tufts": all, "drawn": drawn.len(), "things": things.collect::<Vec<_>>()}))
}

/// The sentence that names the cap and the scale the frames were drawn under: a frame's
/// time means nothing without them.
fn shown(display: frost_core::Display, tier: Option<&str>) -> String {
    let cap = match display.fps {
        0 => "no cap on its pictures (as many as the display shows)".to_owned(),
        fps => format!("at most {fps} pictures a second"),
    };
    let scale = match display.scale {
        scale if scale < 1.0 => format!("a scene drawn at {scale} of the frame each way"),
        _ => "its scene at the frame's own pixels (scale 1)".to_owned(),
    };
    let tier = tier.map_or(String::new(), |tier| format!(", in its tier \"{tier}\""));
    format!("The game asks for {cap} and {scale}{tier}.")
}

/// What a range of frames is paced by, as [`bound`] reads it: the median frame, the
/// processor's and the card's work in it, the display's period, the refreshes missed,
/// and whether most frames presented a picture to a display.
#[derive(Clone, Copy, Debug)]
struct Pace {
    median: u64,
    cpu: u64,
    gpu: Option<u64>,
    period: u64,
    missed: u32,
    presenting: bool,
}

/// What bounds the frame: `vsync` when the display paces it, `gpu` or `cpu` when one of
/// them does. A frame that presents to a display, whose processor and card each work
/// under four fifths of it, waits for the display, whatever its refresh rate: a game that
/// holds 120 frames a second with 0.4 ms of work is paced by the display, not the
/// processor. Without the card's time, only a frame of about the display's period, with
/// none missed and the processor's work under four fifths of it, is said to be paced.
fn bound(pace: Pace) -> &'static str {
    let Pace { median, cpu, gpu, period, missed, presenting } = pace;
    let under = |work: u64, of: u64| work * 10 < of * 8;
    let waits = presenting && gpu.is_some_and(|gpu| under(cpu, median) && under(gpu, median));
    let at_period = missed == 0
        && median.abs_diff(period) * 10 <= period
        && under(cpu, period)
        && gpu.is_none_or(|gpu| under(gpu, period));
    match gpu {
        _ if waits || at_period => "vsync",
        Some(gpu) if gpu > cpu => "gpu",
        _ => "cpu",
    }
}

/// The costs of a range of frames, the largest first: each span's own time (what ran
/// inside it taken off), over the steps the frames ran, a frame's share; and each GPU
/// pass's median.
fn costs(passes: &[Spread], rows: &[FrameRow], frames: u64) -> Vec<Cost> {
    let mut costs: Vec<Cost> = passes
        .iter()
        .map(|pass| Cost { name: pass.name.clone(), ns: pass.median_ns, kind: "gpu", at: None })
        .collect();
    let steps = rows.iter().filter_map(|row| row.steps);
    let (first, last) = steps.fold((u64::MAX, 0), |(first, last), (a, b)| (first.min(a), last.max(b)));
    if first <= last {
        let totals = frost_profile::step_totals(first, last);
        let mut own: Vec<u64> = totals.spans.iter().map(|span| span.total_ns).collect();
        for span in &totals.spans {
            if let Some(parent) = span.parent {
                own[parent] = own[parent].saturating_sub(span.total_ns);
            }
        }
        for (span, own) in totals.spans.iter().zip(own) {
            if WAITS.contains(&span.name.as_str()) || own == 0 {
                continue;
            }
            let cost =
                Cost { name: span.name.clone(), ns: own / frames.max(1), kind: "cpu", at: span.at.clone() };
            match costs
                .iter_mut()
                .find(|known| known.name == cost.name && known.at == cost.at && known.kind == "cpu")
            {
                Some(known) => known.ns += cost.ns,
                None => costs.push(cost),
            }
        }
    }
    costs.retain(|cost| cost.ns > 0);
    costs.sort_by_key(|cost| std::cmp::Reverse(cost.ns));
    costs
}

/// What changed against the summary before, beyond [`STEADY`]: none the first time, or
/// when nothing did.
fn changes(median: u64, top: &[Cost]) -> Option<String> {
    let moved = |was: u64, now: u64| {
        let by = was.abs_diff(now);
        by > STEADY_NS && by as f64 > STEADY * was.max(1) as f64
    };
    LAST.with_borrow(|last| {
        let (was_median, was_top) = last.as_ref()?;
        let mut said = Vec::new();
        if moved(*was_median, median) {
            said.push(format!("the median frame {} → {} ms", ms(*was_median), ms(median)));
        }
        for cost in top {
            match was_top.iter().find(|(name, _)| *name == cost.name) {
                Some((_, was)) if moved(*was, cost.ns) => {
                    said.push(format!("{} {} → {} ms", cost.name, ms(*was), ms(cost.ns)))
                }
                None => said.push(format!("{} is new among the largest ({} ms)", cost.name, ms(cost.ns))),
                _ => {}
            }
        }
        Some(match said.is_empty() {
            true => "Since the summary before: nothing changed by more than a fifth.".to_owned(),
            false => format!("Since the summary before: {}.", said.join("; ")),
        })
    })
}

/// How many frames before a spike's are drawn as it is played again, so that its picture is
/// drawn after the one before it, as it was; and how many times it is played, unless a first
/// is no slower than its neighbours by more than [`STEADY`].
const LEAD: u64 = 4;
const AGAIN: usize = 3;

/// Plays the steps of `spike` again on the game's recording, drawn and waited for as `frost
/// profile` does, and keeps the least they took beside the least of the frames before them:
/// whose time it was, whatever else the machine does meanwhile, since a step's work comes
/// back with it and nothing else does. Leaves the game at the spike's step; no step played
/// here is kept in the profile, whose records it would write over. One that does not repeat ([`Spike::repeats`]) is not played.
/// Answers whose it was.
#[cfg(feature = "render")]
pub fn play_again(session: &mut Session, mut spike: Spike) -> Result<Option<Whose>, RemoteError> {
    let Some((first, last)) = spike.row.steps.filter(|_| spike.repeats()) else { return Ok(spike.whose()) };
    let (mut least, mut beside) = (u64::MAX, spike.median_ns);
    for _ in 0..AGAIN {
        session.seek_as(first.saturating_sub(LEAD + 1), frost_profile::Run::Aside)?;
        session.run_as(frost_profile::Run::Aside, |session| {
            while session.steps() < last {
                let began = std::time::Instant::now();
                session.step_recorded()?;
                while session.steps() >= first && session.steps() < last {
                    session.step_recorded()?;
                }
                session.draw_and_wait()?;
                let took = began.elapsed().as_nanos() as u64;
                // The first picture after the game was put back is no ordinary one.
                match session.steps() {
                    step if step == last => least = least.min(took),
                    step if step + LEAD > first => beside = beside.min(took),
                    _ => {}
                }
            }
            Ok::<_, RemoteError>(())
        })?;
        if least as f64 <= beside as f64 * (1.0 + STEADY) {
            break;
        }
    }
    frost_profile::spike_again(spike.frame, least, beside);
    spike.again = Some((least, beside));
    Ok(spike.whose())
}

/// The sentences that say why a spike was slow, and whose time it was.
pub fn why(spike: &Spike) -> String {
    let (collected, median) = spike.collected();
    match (spike.whose(), spike.again) {
        (Some(Whose::Collector), _) => format!(
            "Luau's garbage collector took {} ms of it against its {} ms median, for what the scripts allocated.",
            ms(collected),
            ms(median)
        ),
        (Some(Whose::Game), Some((again, beside))) => format!(
            "{} Played again it is as slow, {} ms where the frames before it take {} ms: the game's work.",
            grew(spike),
            ms(again),
            ms(beside)
        ),
        (Some(Whose::Machine), Some((again, beside))) => format!(
            "The machine's: played again it takes {} ms, and the frames before it {} ms.",
            ms(again),
            ms(beside)
        ),
        (None, _) => format!(
            "{} Whether that is the game's work or the machine's, `frost profile summary` tells by playing it again.",
            grew(spike)
        ),
        _ => grew(spike),
    }
}

/// The sentence that says what grew in a spike.
fn grew(spike: &Spike) -> String {
    let verdict = spike.verdict();
    let span = |with_median: bool| {
        verdict.span.as_ref().map_or(String::new(), |span| {
            let at = span.at.as_ref().map_or(String::new(), |at| format!(" at {at}"));
            match with_median {
                true => format!(
                    "{}{at} took {} ms against its {} ms median",
                    span.name,
                    ms(span.ns),
                    ms(span.median_ns)
                ),
                false => format!("{}{at} took {} ms", span.name, ms(span.ns)),
            }
        })
    };
    let said = match verdict.cause {
        Cause::GameWork => {
            let grew: Vec<String> = verdict
                .grew
                .iter()
                .map(|(name, value, median)| format!("{name} {value} against a median of {median}"))
                .collect();
            let went = if verdict.span.is_some() { format!("; {}", span(true)) } else { String::new() };
            format!("The game did more: {}{went}.", grew.join(", "))
        }
        Cause::Gpu => {
            let pass = verdict.pass.as_ref().map_or(String::new(), |(name, ns, median)| {
                format!("; pass {name} took {} ms against its {} ms median", ms(*ns), ms(*median))
            });
            format!(
                "The graphics card took {} ms against a {} ms median{pass}.",
                ms(spike.row.gpu_ns.unwrap_or(0)),
                ms(spike.gpu_median_ns.unwrap_or(0))
            )
        }
        Cause::Loading => format!(
            "The view ring took the time, bringing the levels of the models' pictures this view reads: {}.",
            span(false)
        ),
        Cause::OneOff => format!("Something that does not run every frame took the time: {}.", span(false)),
        Cause::Cpu => format!(
            "{} with the same work counted (script_work {} against {}).",
            span(true),
            spike.row.script_work,
            spike.work_medians[0]
        ),
        Cause::Present => format!(
            "The frame kept to its {} ms budget ({} ms{}) but the display skipped {} refresh{}: the picture was held up after it was done.",
            ms(spike.budget_ns),
            ms(spike.row.total_ns),
            spike.row.gpu_ns.map_or(String::new(), |gpu| format!(", the card {} ms", ms(gpu))),
            spike.row.missed,
            if spike.row.missed == 1 { "" } else { "es" }
        ),
        Cause::Outside => match &verdict.waited {
            Some(wait) => format!(
                "The time went waiting: {} took {} ms against its {} ms median, while no work grew and the graphics card's own time{} explains less than half of it: it was held up outside the game (the card busy with another program's work, or the system).",
                wait.name,
                ms(wait.ns),
                ms(wait.median_ns),
                match (spike.row.gpu_ns, spike.gpu_median_ns) {
                    (Some(gpu), Some(median)) => format!(" ({} ms against {} ms)", ms(gpu), ms(median)),
                    (Some(gpu), None) => format!(" ({} ms)", ms(gpu)),
                    _ => String::new(),
                }
            ),
            None => "Nothing measured grew: no span took much longer and no work counter rose, so the time went outside the engine's spans (another program, the system).".to_owned(),
        },
    };
    said
}

/// The sentence that says a spike's step plays again: what to ask next.
fn replay(spike: &Spike) -> String {
    spike.row.steps.map_or(String::new(), |(_, last)| {
        format!(" Step {last} plays again exactly as it was: profile.frame {{step: {last}}} has its parts.")
    })
}

pub(crate) fn profile_spikes(_: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let since = whole(args, "profile.spikes", "since")?.unwrap_or(0);
    let worst = whole(args, "profile.spikes", "worst")?.unwrap_or(3);
    if worst > frost_profile::SPIKES as u64 {
        return Err(bad(
            "profile.spikes",
            format!("\"worst\" is {worst}, and at most {} are kept.", frost_profile::SPIKES),
        ));
    }
    whole(args, "profile.spikes", "wait_ms")?;
    Ok(spikes_answer(since, worst as usize))
}

/// What `profile.spikes` answers: the spikes that went on past frame `since`, at most
/// `worst` of them, the most severe first.
pub fn spikes_answer(since: u64, worst: usize) -> Value {
    let all = frost_profile::spikes();
    let latest = all.iter().map(|spike| spike.until).max().unwrap_or(0);
    let listed: Vec<&Spike> = all.iter().filter(|spike| spike.until > since).collect();
    let rule = frost_profile::rule();
    let text = match listed.first() {
        None => format!("No spike since frame {since}."),
        Some(spike) => {
            let mut causes: Vec<(&str, usize)> = Vec::new();
            for listed in &listed {
                let cause = listed.verdict().cause.name();
                match causes.iter_mut().find(|(name, _)| *name == cause) {
                    Some((_, count)) => *count += 1,
                    None => causes.push((cause, 1)),
                }
            }
            let causes: Vec<String> = causes.iter().map(|(name, count)| format!("{count} {name}")).collect();
            format!(
                "{} spike{} since frame {since} ({}); the worst at frame {}: {} ms against a {} ms median, cause {}, why in its record.{}",
                listed.len(),
                if listed.len() == 1 { "" } else { "s" },
                causes.join(", "),
                spike.frame,
                ms(spike.row.total_ns.max(spike.row.gpu_ns.unwrap_or(0))),
                ms(spike.median_ns),
                spike.verdict().cause.name(),
                replay(spike)
            )
        }
    };
    let load = load();
    let text = match busy(&load) {
        Some(busy) if !listed.is_empty() => format!("{text} {busy}"),
        _ => text,
    };
    json!({
        "load": load,
        "spikes": listed.iter().take(worst).map(|spike| spike_value(spike)).collect::<Vec<_>>(),
        "count": listed.len(),
        "latest": latest,
        "text": text,
        "rule": {
            "ratio": rule.ratio,
            "budget_ms": rule.budget_ns.map(milliseconds),
            "held_to_ms": milliseconds(frost_profile::budget()),
        },
    })
}

fn spike_value(spike: &Spike) -> Value {
    let verdict = spike.verdict();
    let first = spike.around.first().map_or(spike.from, |row| row.number);
    let last = spike.around.last().map_or(spike.until, |row| row.number);
    json!({
        "frame": spike.frame,
        "from": spike.from,
        "until": spike.until,
        "steps": spike.row.steps.map(|(a, b)| [a, b]),
        "drew": spike.row.drew,
        "total_ms": milliseconds(spike.row.total_ns),
        "median_ms": milliseconds(spike.median_ns),
        "gpu_ms": spike.row.gpu_ns.map(milliseconds),
        "gpu_median_ms": spike.gpu_median_ns.map(milliseconds),
        "missed": spike.row.missed,
        "ratio": (spike.severity() * 100.0).round() / 100.0,
        "whose": spike.whose().map(Whose::name),
        "again_ms": spike.again.map(|(least, _)| milliseconds(least)),
        "cause": verdict.cause.name(),
        "why": why(spike),
        // Condensed: an agent's answer is held to 4 KB; profile.frame {step} has the rest.
        "spans": spike.spans.iter().take(SPIKE_PARTS).map(|span| json!({
            "name": span.name, "at": span.at,
            "ms": milliseconds(span.ns), "median_ms": milliseconds(span.median_ns),
        })).collect::<Vec<_>>(),
        "passes": spike.passes.iter().take(SPIKE_PARTS).map(|(name, ns, median)| json!({
            "name": name, "ms": milliseconds(*ns), "median_ms": milliseconds(*median),
        })).collect::<Vec<_>>(),
        "counters": {
            "script_work": [spike.row.script_work, spike.work_medians[0]],
            "draw_calls": [spike.row.draw_calls, spike.work_medians[1]],
            "triangles": [spike.row.triangles, spike.work_medians[2]],
        },
        "around": {"from": first, "to": last},
    })
}

pub(crate) fn profile_watch(_: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let mut rule = frost_profile::rule();
    if let Some(ratio) = args.get("ratio").filter(|value| !value.is_null()) {
        rule.ratio = ratio.as_f64().filter(|ratio| *ratio >= 1.0 && ratio.is_finite()).ok_or_else(|| {
            bad("profile.watch", format!("\"ratio\" is {ratio}, and it is a number, 1 or more."))
        })?;
    }
    match args.get("budget_ms") {
        None => {}
        Some(Value::Null) => rule.budget_ns = None,
        Some(budget) => {
            let budget =
                budget.as_f64().filter(|budget| *budget >= 0.0 && budget.is_finite()).ok_or_else(|| {
                    bad(
                        "profile.watch",
                        format!("\"budget_ms\" is {budget}, and it is milliseconds, 0 or more, or null."),
                    )
                })?;
            rule.budget_ns = Some((budget * 1e6) as u64);
        }
    }
    frost_profile::spike_rule(rule);
    Ok(json!({
        "ratio": rule.ratio,
        "budget_ms": rule.budget_ns.map(milliseconds),
        "held_to_ms": milliseconds(frost_profile::budget()),
    }))
}

/// Whether a request is a `profile.spikes` that may wait, and for how long and since
/// which frame: in the protocol's words or as an MCP tool's call.
pub(crate) fn waits(line: &str) -> Option<(u64, std::time::Duration)> {
    if !line.contains("profile.spikes") || !line.contains("wait_ms") {
        return None;
    }
    let request: Value = serde_json::from_str(line).ok()?;
    let params = match request["method"].as_str()? {
        "profile.spikes" => &request["params"],
        "tools/call" if request["params"]["name"].as_str()? == "profile.spikes" => {
            &request["params"]["arguments"]
        }
        _ => return None,
    };
    let wait = params["wait_ms"].as_u64()?.min(MOST_WAIT_MS);
    (wait > 0).then(|| (params["since"].as_u64().unwrap_or(0), std::time::Duration::from_millis(wait)))
}

/// The longest a `profile.spikes` waits for one, in milliseconds.
pub(crate) const MOST_WAIT_MS: u64 = 60_000;

/// Whether a spike went on past frame `since`.
pub(crate) fn spiked_since(since: u64) -> bool {
    frost_profile::spikes().iter().any(|spike| spike.until > since)
}

/// What the graphics card took for frame `number`'s work: `{total_ms, passes}`, each pass
/// `{name, ms}`; null when its times are not back (or never come: no timestamps).
pub(crate) fn gpu_of(number: u64) -> Value {
    let Some(row) = frost_profile::frame_rows(number, number).pop() else { return Value::Null };
    let Some(total) = row.gpu_ns else { return Value::Null };
    let passes = frost_profile::gpu_passes(number);
    json!({
        "total_ms": milliseconds(total),
        "overlapped": row.gpu_overlapped,
        "passes": passes.iter().map(|(name, ns)| json!({"name": name, "ms": milliseconds(*ns)})).collect::<Vec<_>>(),
    })
}

/// What each pass took on the graphics card in the latest frame whose times are back,
/// by the pass's name: empty when none are.
pub(crate) fn latest_passes() -> Vec<(String, u64)> {
    let last = frost_profile::frame_number().saturating_sub(1);
    let rows = frost_profile::frame_rows(last.saturating_sub(16), last);
    rows.iter()
        .rev()
        .find(|row| row.gpu_ns.is_some())
        .map_or_else(Vec::new, |row| frost_profile::gpu_passes(row.number))
}

/// The machine's load: `{average, cores}`, the one-minute load average (null where the
/// system does not say) and the processors there are. Asked of the system at most once
/// every five seconds.
pub(crate) fn load() -> Value {
    thread_local! {
        // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
        #[allow(clippy::missing_const_for_thread_local)]
        static ASKED: RefCell<Option<(std::time::Instant, Option<f64>)>> = const { RefCell::new(None) };
    }
    let average = ASKED.with_borrow_mut(|asked| match asked {
        Some((when, average)) if when.elapsed().as_secs() < 5 => *average,
        _ => {
            let average = load_average();
            *asked = Some((std::time::Instant::now(), average));
            average
        }
    });
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    json!({"average": average, "cores": cores})
}

/// The one-minute load average: `/proc/loadavg` on Linux, `sysctl vm.loadavg` on macOS.
fn load_average() -> Option<f64> {
    let text = match std::fs::read_to_string("/proc/loadavg") {
        Ok(text) => text,
        Err(_) => {
            let out = std::process::Command::new("sysctl").args(["-n", "vm.loadavg"]).output().ok()?;
            String::from_utf8_lossy(&out.stdout).into_owned()
        }
    };
    text.split_whitespace().find_map(|word| word.trim_matches(['{', '}']).parse().ok())
}

/// A sentence when the machine is busy (a load average over half its processors): a
/// slow step or frame then may be the machine's, not the game's.
pub(crate) fn busy(load: &Value) -> Option<String> {
    let (average, cores) = (load["average"].as_f64()?, load["cores"].as_u64().unwrap_or(1).max(1));
    (average > cores as f64 / 2.0).then(|| {
        format!(
            "The machine is busy (load {average:.1} on {cores} processors): a slow step may be the machine's, not the game's. Its work is the same in every run: game.seek to the step before and profile.frame {{step}} times it again, or profile.ab compares on the same steps."
        )
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn a_busy_machine_is_said_and_a_quiet_one_is_not() {
        assert!(super::busy(&json!({"average": 12.0, "cores": 16})).unwrap().contains("load 12.0 on 16"));
        assert_eq!(super::busy(&json!({"average": 3.0, "cores": 16})), None);
        assert_eq!(super::busy(&json!({"average": null, "cores": 16})), None);
    }
}

#[cfg(test)]
mod paced {
    use super::{bound, Pace};

    const MS: u64 = 1_000_000;

    fn pace(median: f64, cpu: f64, gpu: Option<f64>) -> Pace {
        let ns = |ms: f64| (ms * MS as f64) as u64;
        Pace {
            median: ns(median),
            cpu: ns(cpu),
            gpu: gpu.map(ns),
            period: 16_666_667,
            missed: 0,
            presenting: true,
        }
    }

    /// A 2D game in C# and Bunnymark on a 120 Hz screen: 8.3 ms frames, under a
    /// millisecond of work, a 60 Hz period assumed and refreshes counted as missed.
    #[test]
    fn a_summary_names_the_cap_and_the_scale_its_frames_were_drawn_under() {
        let said = |fps, scale| super::shown(frost_core::Display { fps, scale, tier: 0 }, None);
        assert_eq!(
            said(0, 1.0),
            "The game asks for no cap on its pictures (as many as the display shows) and its scene at the frame's own pixels (scale 1)."
        );
        assert_eq!(
            said(30, 0.75),
            "The game asks for at most 30 pictures a second and a scene drawn at 0.75 of the frame each way."
        );
        let low = frost_core::Display { fps: 30, scale: 1.0, tier: 1 };
        assert!(super::shown(low, Some("low")).ends_with("(scale 1), in its tier \"low\"."));
    }

    #[test]
    fn a_game_holding_the_display_with_little_work_is_paced_by_it_whatever_its_rate() {
        let koi = Pace { missed: 300, ..pace(8.3, 0.6, Some(0.3)) };
        assert_eq!(bound(koi), "vsync");
        assert_eq!(bound(pace(8.3, 3.4, Some(0.7))), "vsync", "Bunnymark");
        assert_eq!(bound(pace(16.7, 2.4, Some(16.9))), "gpu", "Bistro fills its frame on the card");
        assert_eq!(bound(pace(14.4, 14.3, Some(12.3))), "cpu", "Night City fills it on the processor");
        assert_eq!(bound(pace(41.1, 30.3, Some(39.3))), "gpu");
    }

    /// A session with no display (a frame a request) is never paced by one, and without
    /// the card's time only a frame of the display's period is.
    #[test]
    fn with_no_display_or_no_card_time_little_work_is_not_called_paced() {
        assert_eq!(bound(Pace { presenting: false, ..pace(40.0, 0.5, Some(0.2)) }), "cpu");
        assert_eq!(bound(pace(8.3, 0.6, None)), "cpu");
        assert_eq!(bound(pace(16.7, 0.6, None)), "vsync");
    }
}
