//! `frost bench`: how long a game's steps take, stage by stage.
//!
//! ```text
//! $ frost bench stress/sprites/game.toml
//! stress/sprites/game.toml: 600 steps, 2412 steps a second, world checksum 5a0c...
//!   load average 1.9, loaded in 81.2 ms, memory 61.3 MB, scripts 9.8 MB
//!   span              median      p99    worst   (ms a step)
//!   step               0.402    0.731    1.204
//!   scripts            0.377    0.690    1.150
//! ```
//!
//! The game is played on its recorded input, as `frost run` plays it, and every step is
//! timed by the spans the engine already takes (`frost_profile`): one for the whole step,
//! one for each stage of it, and those the subsystems take inside theirs. With `--draw`
//! each step is also drawn off-screen, which adds the renderer's spans and the frame's
//! quads, draw calls and triangles, and the frame waits for the graphics card to finish
//! it (`gpu.wait`): `frame` is then the frame's whole cost, the card's work too, and not
//! only the program's side of it (`gpu.submit`), which the card runs later. Where the
//! device has timestamps the card's own time is a row too: `gpu` for the frame, from its
//! first pass's beginning to its last's end, and `gpu PASS` for each pass: what the pass
//! added after the passes before it ended (Apple's GPUs begin a pass during the one before
//! it, so its own timestamps would hold the earlier pass's time too). `frame` is then a
//! waited frame, the processor's work and the card's one after the other, which no window
//! is; `frame.overlapped` is the larger of the two, where a window overlaps them. A span inside
//! another is counted in both, so the rows do not add up to the step.
//!
//! What it cannot say: how many allocations a step makes (the engine has no counting
//! allocator), and anything about a machine that is busy with something else: the load
//! average is printed so a reader can tell.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use frost_platform::slashed;
use frost_remote::Session;
use serde_json::{json, Value};

use crate::run::RunError;

const USAGE: &str =
    "Usage: frost bench [--steps N] [--warm N] [--draw] [--sound] [--json] [--check] [--set NAME=VALUE]... [GAME.toml | FOLDER]...";

/// Steps run when the game has no `replay` to say how many.
const STEPS: u64 = 600;

/// How far over its budget a number may be before `--check` fails, in percent, when
/// `budgets.toml` has no `perf.tolerance_percent`.
const TOLERANCE: f64 = 10.0;

/// The spans a report lists first, in the order a step runs them.
const ORDER: [&str; 14] = [
    "frame",
    "frame.overlapped",
    "step",
    "input",
    "ui",
    "physics",
    "scripts",
    "animation",
    "layout",
    "events",
    "sound",
    "draw",
    "gpu.wait",
    "gpu",
];

#[derive(Debug, Default, PartialEq)]
struct Options {
    steps: Option<u64>,
    warm: u64,
    draw: bool,
    sound: bool,
    json: bool,
    check: bool,
    /// Tuning values to measure with in place of the project's, as `frost run --set`.
    set: Vec<(String, String)>,
    places: Vec<PathBuf>,
}

fn parse(args: &[String]) -> Result<Options, RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let mut options = Options { warm: 30, ..Options::default() };
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut number = |flag: &str| -> Result<u64, RunError> {
            let text = rest.next().ok_or_else(|| wrong(format!("`{flag}` needs a number after it.")))?;
            text.parse().map_err(|_| wrong(format!("`{flag} {text}` is not a whole number of steps.")))
        };
        match arg.as_str() {
            "--steps" => options.steps = Some(number("--steps")?),
            "--warm" => options.warm = number("--warm")?,
            "--draw" => options.draw = true,
            "--sound" => options.sound = true,
            "--json" => options.json = true,
            "--check" => options.check = true,
            "--set" => {
                let text = rest.next().cloned().unwrap_or_default();
                let named = crate::run::tuning_value(&text);
                options.set.push(named.ok_or_else(|| wrong(crate::run::not_tuning("--set", &text)))?);
            }
            flag if flag.starts_with("--") => {
                return Err(wrong(format!("`{flag}` is not an option of `frost bench`.")))
            }
            place => options.places.push(PathBuf::from(place)),
        }
    }
    if options.steps == Some(0) {
        return Err(wrong("`--steps 0` measures nothing. Give at least one step.".into()));
    }
    Ok(options)
}

/// What one span, or one counter, came to over the measured steps.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub(crate) name: String,
    pub(crate) median: f64,
    pub(crate) p99: f64,
    pub(crate) worst: f64,
}

/// The median, the 99th percentile and the largest of `values`, which it sorts. A step
/// a span did not run in counts as 0, so `steps` is how many there were.
fn spread(name: &str, values: &mut Vec<u64>, steps: usize, scale: f64) -> Row {
    values.resize(steps.max(values.len()), 0);
    values.sort_unstable();
    let at = |share: f64| values[((values.len() - 1) as f64 * share).round() as usize] as f64 / scale;
    Row { name: name.to_owned(), median: at(0.5), p99: at(0.99), worst: at(1.0) }
}

/// The slowest measured step: a worst number is only worth chasing with its place.
#[derive(Clone, Debug, PartialEq)]
struct Slowest {
    /// The game's step: `frost run --steps` and `game.seek` take it.
    step: u64,
    ms: f64,
    /// The stage of the step (or the draw) that took the most of it, and how much.
    stage: (String, f64),
    /// The longest span inside that stage: one script, one part of the physics.
    span: Option<(String, f64)>,
}

impl Slowest {
    /// From the spans of one frame, in nanoseconds.
    fn of(step: u64, took: u64, spans: &[frost_profile::SpanStat]) -> Self {
        let whole = |name: &str| ["step", "frame"].contains(&name);
        let stage = |name: &str| ORDER.contains(&name) && !whole(name);
        let longest = |of: &dyn Fn(&str) -> bool| {
            let found = spans.iter().filter(|span| of(&span.name)).max_by_key(|span| span.total_ns);
            found.map(|span| (span.name.clone(), span.total_ns as f64 / 1e6))
        };
        let stage = longest(&stage).unwrap_or_default();
        // A span is of the stage whose name it starts with: `physics.solve`, one script
        // of `scripts`, the renderer's and the device's of the draw.
        let starts: &[&str] = match stage.0.as_str() {
            "scripts" => &["script "],
            "draw" => &["render.", "gpu."],
            name => &[name],
        };
        let inside = |name: &str| name != stage.0 && starts.iter().any(|start| name.starts_with(start));
        let span = longest(&inside);
        Self { step, ms: took as f64 / 1e6, stage, span }
    }

    fn text(&self) -> String {
        let span =
            self.span.as_ref().map_or(String::new(), |(name, ms)| format!(", of which {name} {ms:.3} ms"));
        format!("{:.3} ms at step {}: {} {:.3} ms{span}", self.ms, self.step, self.stage.0, self.stage.1)
    }

    fn json(&self) -> Value {
        json!({
            "step": self.step,
            "ms": self.ms,
            "stage": self.stage.0,
            "stage_ms": self.stage.1,
            "span": self.span.as_ref().map(|(name, _)| name),
            "span_ms": self.span.as_ref().map(|(_, ms)| ms),
        })
    }

    fn from_json(said: &Value) -> Option<Self> {
        Some(Self {
            step: said["step"].as_u64()?,
            ms: said["ms"].as_f64()?,
            stage: (said["stage"].as_str()?.to_owned(), said["stage_ms"].as_f64()?),
            span: said["span"].as_str().map(str::to_owned).zip(said["span_ms"].as_f64()),
        })
    }
}

/// One game, measured.
#[derive(Debug)]
pub(crate) struct Report {
    game: PathBuf,
    /// The key this game's budgets go by: `sprites` for `sprites/game.toml`, and
    /// `sprites_50k` for `sprites/50k.toml`.
    pub(crate) key: String,
    steps: u64,
    warm: u64,
    checksum: u64,
    load_ms: f64,
    /// Milliseconds the load spent compiling the game's screens (UI 2, `tsx.compile`),
    /// for a game with screens: held to `perf.KEY_compile_ms`.
    compile_ms: Option<f64>,
    /// Steps a second, the steps alone: the measured steps over the time their `step`
    /// spans took together, a frame drawn after each (`--draw`) or not.
    per_second: f64,
    /// Milliseconds a step, by span.
    pub(crate) spans: Vec<Row>,
    /// What a frame came to, by counter (quads, draw calls). Empty without `--draw`.
    counters: Vec<Row>,
    script_bytes: usize,
    /// What the game held after its last step, as the engine counts it: entities,
    /// bodies, joints. A counted allocation would go here too.
    sizes: Vec<(String, u64)>,
    /// The most memory the process was seen to hold, in bytes, and how often it was
    /// looked at. `None` where `ps` cannot be asked.
    memory: Option<(u64, usize)>,
    /// What the process held when the game was loaded and nothing had been drawn.
    loaded: Option<u64>,
    /// The slowest measured step, with its draw when frames are drawn.
    slowest: Option<Slowest>,
    load: Option<f64>,
    drawn: bool,
    /// With `--sound`: the largest sample of the run's sound as the mixer summed it,
    /// where 1 is full scale and more was cut off.
    peak: Option<f64>,
}

/// The process's resident memory now, in bytes, by asking `ps`: no system call of our
/// own. `None` on a system with no such `ps`.
pub(crate) fn resident() -> Option<u64> {
    let id = std::process::id().to_string();
    let out = Command::new("ps").args(["-o", "rss=", "-p", &id]).output().ok()?;
    let kibibytes: u64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
    Some(kibibytes * 1024)
}

/// The machine's load average over the last minute, from `uptime`. `None` where there
/// is no such command.
pub(crate) fn load_average() -> Option<f64> {
    let out = Command::new("uptime").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let after = text.rsplit_once("load average")?.1;
    let first = after.trim_start_matches(['s', ':', ' ']).split([' ', ',']).next()?;
    first.replace(',', ".").parse().ok()
}

fn key_of(game: &Path) -> String {
    let stem = game.file_stem().and_then(|stem| stem.to_str()).unwrap_or("game");
    let folder = game.parent().and_then(Path::file_name).and_then(|name| name.to_str()).unwrap_or("game");
    let word = |text: &str| text.replace(|c: char| !c.is_ascii_alphanumeric(), "_").to_lowercase();
    match stem {
        "game" => word(folder),
        stem => format!("{}_{}", word(folder), word(stem)),
    }
}

fn measure(game: &Path, options: &Options) -> Result<Report, RunError> {
    let load = load_average();
    let started = Instant::now();
    let tuned: Vec<(String, f64)> =
        options.set.iter().map(|(name, value)| (name.clone(), value.parse().unwrap_or(f64::NAN))).collect();
    let mut session = Session::load_keeping_tuned(game, |_, _| None, &tuned)?;
    let load_ms = started.elapsed().as_secs_f64() * 1e3;
    if options.sound {
        session.tape_sound();
    }
    let steps = options.steps.or(session.replay().map(|replay| replay.steps)).unwrap_or(STEPS);
    let warm = options.warm.min(steps.saturating_sub(1));
    let loaded = resident();
    let mut memory = loaded.map(|bytes| (bytes, 1));
    let mut slowest: Option<(u64, Slowest)> = None;
    let mut spans: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    let mut counters: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    let mut frames = Vec::new();
    // The frames whose card's times are still to come back, by the profiler's number, with
    // their place among the measured ones; and those times as they come.
    let mut waiting: std::collections::VecDeque<(u64, usize)> = std::collections::VecDeque::new();
    let mut gpu: BTreeMap<String, Vec<(usize, u64)>> = BTreeMap::new();
    // Memory is looked at sixteen times on the way, between steps, never inside one.
    let look = (steps / 16).max(1);
    frost_profile::end_frame();
    // The load's frame: what compiling the screens took, when the game has screens.
    let compiled: u64 = frost_profile::last_frame()
        .spans
        .iter()
        .filter(|span| span.name == "tsx.compile")
        .map(|span| span.total_ns)
        .sum();
    let compile_ms = (compiled > 0).then(|| compiled as f64 / 1e6);
    for step in 0..steps {
        let began = Instant::now();
        let number = frost_profile::frame_number();
        session.step_recorded()?;
        if options.draw {
            {
                let _span = frost_profile::span("draw");
                session.draw_as_played()?;
            }
            session.wait_for_device();
        }
        let took = began.elapsed().as_nanos() as u64;
        frost_profile::end_frame();
        came_back(&mut waiting, &mut gpu, false);
        if step >= warm {
            if options.draw {
                waiting.push_back((number, frames.len()));
            }
            let frame = frost_profile::last_frame();
            let at = frames.len();
            frames.push(took);
            if slowest.as_ref().is_none_or(|(most, _)| took > *most) {
                slowest = Some((took, Slowest::of(session.steps(), took, &frame.spans)));
            }
            for span in frame.spans {
                let row = spans.entry(span.name).or_default();
                row.resize(at, 0);
                row.push(span.total_ns);
            }
            for counter in frame.counters {
                let row = counters.entry(counter.name).or_default();
                row.resize(at, 0);
                row.push(counter.value);
            }
        }
        if (step + 1) % look == 0 {
            if let (Some((most, looks)), Some(now)) = (&mut memory, resident()) {
                (*most, *looks) = ((*most).max(now), *looks + 1);
            }
        }
    }
    // The last frames' times come back over the next two submits: two more draws of the
    // last step, not measured.
    if options.draw {
        for _ in 0..2 {
            session.draw_as_played()?;
            session.wait_for_device();
            frost_profile::end_frame();
        }
        came_back(&mut waiting, &mut gpu, true);
    }
    if let Some(overlapped) = overlapped(&frames, spans.get("gpu.wait"), gpu.get("gpu")) {
        spans.insert("frame.overlapped".to_owned(), overlapped);
    }
    for (name, times) in gpu {
        // A frame whose time never came back is left out, not counted as nothing.
        spans.insert(name, times.into_iter().map(|(_, ns)| ns).collect());
    }
    let measured = frames.len();
    let stepping: u64 = spans.get("step").map(|row| row.iter().sum()).unwrap_or(0);
    let per_second = if stepping == 0 { 0.0 } else { measured as f64 / (stepping as f64 / 1e9) };
    spans.insert("frame".to_owned(), frames);
    let place = |name: &str| ORDER.iter().position(|known| *known == name).unwrap_or(ORDER.len());
    // The card's rows are over the frames whose times came back, not padded with nothing.
    let card = |name: &str| name == "gpu" || name.starts_with("gpu ") || name == "frame.overlapped";
    let mut rows: Vec<Row> = spans
        .iter_mut()
        .map(|(name, values)| {
            let over = if card(name) { values.len() } else { measured };
            spread(name, values, over, 1e6)
        })
        .collect();
    rows.sort_by(|a, b| place(&a.name).cmp(&place(&b.name)).then(a.name.cmp(&b.name)));
    Ok(Report {
        game: game.to_owned(),
        key: key_of(game),
        steps,
        warm,
        checksum: session.checksum(),
        load_ms,
        compile_ms,
        per_second,
        spans: rows,
        counters: counters.iter_mut().map(|(name, values)| spread(name, values, measured, 1.0)).collect(),
        script_bytes: session.script_memory(),
        sizes: session.sizes().into_iter().map(|(name, size)| (name.to_owned(), size)).collect(),
        memory,
        loaded,
        slowest: slowest.map(|(_, slowest)| slowest),
        load,
        drawn: options.draw,
        peak: session.taped_peak().map(f64::from),
    })
}

/// What each frame whose card's time came back would take where the processor's work and
/// the card's overlap, as in a window without vsync: the larger of the processor's part
/// (the frame less its wait for the card, `gpu.wait`) and the card's (`gpu`). The bench
/// waits each frame out, so its `frame` is the two one after the other: Night City's 27.7
/// ms against a window's 14.4 to 17.4. None with no card's time.
fn overlapped(
    frames: &[u64],
    waits: Option<&Vec<u64>>,
    card: Option<&Vec<(usize, u64)>>,
) -> Option<Vec<u64>> {
    let card = card.filter(|card| !card.is_empty())?;
    let wait = |at: usize| waits.and_then(|waits| waits.get(at)).copied().unwrap_or(0);
    Some(card.iter().map(|(at, gpu)| frames[*at].saturating_sub(wait(*at)).max(*gpu)).collect())
}

/// Takes the card's times of the frames in `waiting` that have come back (all that ever
/// will when `last`), into `gpu` by row name: `gpu` for the frame, `gpu PASS` per pass.
fn came_back(
    waiting: &mut std::collections::VecDeque<(u64, usize)>,
    gpu: &mut BTreeMap<String, Vec<(usize, u64)>>,
    last: bool,
) {
    let now = frost_profile::frame_number();
    while let Some(&(number, at)) = waiting.front() {
        // A waited frame's times are back two frames on: copied by the next frame's
        // commands, read by the one after's.
        if !last && number + 3 > now {
            break;
        }
        waiting.pop_front();
        let Some(row) = frost_profile::frame_rows(number, number).pop() else { continue };
        let Some(total) = row.gpu_ns else { continue };
        gpu.entry("gpu".to_owned()).or_default().push((at, total));
        for (pass, ns) in frost_profile::gpu_passes(number) {
            gpu.entry(format!("gpu {pass}")).or_default().push((at, ns));
        }
    }
}

/// Measures one game in a process of its own: this program again, asked for JSON.
fn apart(game: &Path, options: &Options) -> Result<Report, RunError> {
    let failed =
        |reason: String| RunError::Usage(format!("{} could not be measured: {reason}", slashed(game)), USAGE);
    let frost = std::env::current_exe().map_err(|error| failed(error.to_string()))?;
    let mut child = Command::new(frost);
    child.args(["bench", "--json", "--warm", &options.warm.to_string()]);
    if let Some(steps) = options.steps {
        child.args(["--steps", &steps.to_string()]);
    }
    for (name, value) in &options.set {
        child.args(["--set", &format!("{name}={value}")]);
    }
    child.args(options.draw.then_some("--draw")).args(options.sound.then_some("--sound")).arg(game);
    let out = child.output().map_err(|error| failed(error.to_string()))?;
    if !out.status.success() {
        return Err(failed(String::from_utf8_lossy(&out.stderr).trim().to_owned()));
    }
    let said: Value = serde_json::from_slice(&out.stdout).map_err(|error| failed(error.to_string()))?;
    Report::from_json(game, &said["games"][0], options.draw)
        .ok_or_else(|| failed("its report was not whole".into()))
}

impl Report {
    /// A report as [`Report::json`] wrote it.
    fn from_json(game: &Path, said: &Value, drawn: bool) -> Option<Self> {
        let rows = |rows: &Value| -> Option<Vec<Row>> {
            let row = |row: &Value| {
                Some(Row {
                    name: row["name"].as_str()?.to_owned(),
                    median: row["median"].as_f64()?,
                    p99: row["p99"].as_f64()?,
                    worst: row["worst"].as_f64()?,
                })
            };
            rows.as_array()?.iter().map(row).collect()
        };
        Some(Self {
            game: game.to_owned(),
            key: said["key"].as_str()?.to_owned(),
            steps: said["steps"].as_u64()?,
            warm: said["warm"].as_u64()?,
            checksum: u64::from_str_radix(said["world_checksum"].as_str()?, 16).ok()?,
            load_ms: said["load_ms"].as_f64()?,
            compile_ms: said["compile_ms"].as_f64(),
            per_second: said["steps_per_second"].as_f64()?,
            spans: rows(&said["spans_ms"])?,
            counters: rows(&said["counters"])?,
            script_bytes: said["script_bytes"].as_u64()? as usize,
            sizes: said["sizes"]
                .as_object()?
                .iter()
                .map(|(name, size)| Some((name.clone(), size.as_u64()?)))
                .collect::<Option<_>>()?,
            memory: said["memory_bytes"]
                .as_u64()
                .zip(said["memory_looks"].as_u64().map(|looks| looks as usize)),
            loaded: said["memory_loaded_bytes"].as_u64(),
            slowest: Slowest::from_json(&said["slowest"]),
            load: said["load_average"].as_f64(),
            drawn,
            peak: said["sound_peak"].as_f64(),
        })
    }

    fn text(&self) -> String {
        let megabytes = |bytes: f64| bytes / 1e6;
        // The number is the steps' own time either way: with frames drawn, the draws are
        // not in it.
        let alone = if self.drawn { "the steps alone, the draws not counted" } else { "with nothing drawn" };
        let mut out = format!(
            "{}: {} steps ({} to warm up, not measured), {:.0} steps a second {alone}, as a played game steps (not checksumming the world each step, as `frost run` and `frost test` do), world checksum {:016x}\n",
            slashed(&self.game),
            self.steps,
            self.warm,
            self.per_second,
            self.checksum
        );
        let load = self.load.map_or("not known".to_owned(), |load| format!("{load:.2}"));
        // Drawing takes a graphics device, which a game that is only stepped never has:
        // the number to hold beside a plain run is the one before it.
        let before = self.loaded.filter(|_| self.drawn).map_or(String::new(), |loaded| {
            format!(
                " and {:.1} MB once loaded, before the first draw: the rest is the graphics device, its buffers and the pictures on it, and what the steps took",
                megabytes(loaded as f64)
            )
        });
        // What the engine put on the graphics device, by its own count: on a machine whose
        // card shares the processor's memory (Apple silicon) the process's resident size
        // above leaves it out, so it is said beside it.
        let counted = |name: &str| self.counters.iter().find(|row| row.name == name).map(|row| row.worst);
        let device = match (counted("gpu.texture_bytes"), counted("gpu.buffer_bytes"), counted("gpu.target_bytes")) {
            (Some(pictures), Some(buffers), Some(targets)) if self.drawn => format!(
                "; the graphics device holds {:.1} MB the engine counted (pictures {:.1}, buffers {:.1}, targets {:.1}), which the process's figure leaves out where the card shares its memory",
                megabytes(pictures + buffers + targets),
                megabytes(pictures),
                megabytes(buffers),
                megabytes(targets)
            ),
            _ => String::new(),
        };
        let memory = self.memory.map_or("not known".to_owned(), |(most, looks)| {
            format!(
                "{:.1} MB at most (the process, seen {looks} times){before}{device}",
                megabytes(most as f64)
            )
        });
        let compiled =
            self.compile_ms.map_or(String::new(), |ms| format!(" (its screens compiled in {ms:.2} ms)"));
        out += &format!(
            "  load average {load}, loaded in {:.1} ms{compiled}, memory {memory}, scripts {:.2} MB, allocations: not counted\n",
            self.load_ms,
            megabytes(self.script_bytes as f64)
        );
        if let Some(peak) = self.peak {
            let over = if peak > 1.0 { ": over it, the sound is cut off (W0438)" } else { "" };
            out += &format!("  sound peak {peak:.3} of full scale{over}\n");
        }
        let sizes: Vec<String> = self.sizes.iter().map(|(name, size)| format!("{name} {size}")).collect();
        out += &format!("  at the end: {}\n", sizes.join(", "));
        if let Some(slowest) = &self.slowest {
            out += &format!("  slowest: {}\n", slowest.text());
        }
        out += &format!("  {:<28}{:>10}{:>10}{:>10}   (ms a step)\n", "span", "median", "p99", "worst");
        for row in &self.spans {
            out += &format!("  {:<28}{:>10.3}{:>10.3}{:>10.3}\n", row.name, row.median, row.p99, row.worst);
        }
        if self.drawn {
            out += match self.spans.iter().any(|row| row.name == "gpu") {
                true => "  frame waits for the graphics card (gpu.wait); gpu is the card's own time by its timestamps, gpu PASS what each pass added after the ones before it ended\n  frame is waited: step, draw and the card one after another, which no window does; frame.overlapped is the larger of the processor's part and the card's, near what a window without vsync makes a frame in\n",
                false => "  frame waits for the graphics card (gpu.wait); the card's own time is not known: this device has no timestamps\n",
            };
            // Byte counters run to ten digits and more: a column wide enough to keep them apart.
            out += &format!("  {:<28}{:>14}{:>14}{:>14}   (a frame)\n", "counter", "median", "p99", "worst");
            for row in &self.counters {
                out +=
                    &format!("  {:<28}{:>14.0}{:>14.0}{:>14.0}\n", row.name, row.median, row.p99, row.worst);
            }
            if let Some(sizes) = counted("size_draws").filter(|sizes| *sizes > 0.0) {
                out += &sized(sizes);
            }
        }
        out
    }

    fn json(&self) -> Value {
        let rows = |rows: &[Row]| -> Vec<Value> {
            rows.iter()
                .map(
                    |row| json!({"name": row.name, "median": row.median, "p99": row.p99, "worst": row.worst}),
                )
                .collect()
        };
        json!({
            "game": slashed(&self.game),
            "key": self.key,
            "steps": self.steps,
            "warm": self.warm,
            "world_checksum": format!("{:016x}", self.checksum),
            "steps_per_second": self.per_second,
            "load_ms": self.load_ms,
            "compile_ms": self.compile_ms,
            "load_average": self.load,
            "memory_bytes": self.memory.map(|(most, _)| most),
            "memory_looks": self.memory.map(|(_, looks)| looks),
            "memory_loaded_bytes": self.loaded,
            "slowest": self.slowest.as_ref().map(Slowest::json),
            "script_bytes": self.script_bytes,
            "sound_peak": self.peak,
            "sizes": self.sizes.iter().map(|(name, size)| (name.clone(), json!(size))).collect::<serde_json::Map<_, _>>(),
            "allocations": Value::Null,
            "spans_ms": rows(&self.spans),
            "counters": rows(&self.counters),
        })
    }

    /// A span's median in milliseconds, when the span ran.
    fn median(&self, name: &str) -> Option<f64> {
        self.spans.iter().find(|row| row.name == name).map(|row| row.median)
    }
}

/// Holds the reports to the `perf.*` keys of `budgets`: `perf.KEY_step_ms` is the most
/// a game's median step may take, `perf.KEY_draw_ms` its median draw and
/// `perf.KEY_compile_ms` how long its load compiles its screens (UI 2). Returns a
/// line for each key that has a report, and whether all of them held. A number may
/// be over its budget by `perf.tolerance_percent` (left out: 10), because a clock on a
/// shared machine is never still.
pub(crate) fn held(reports: &[Report], budgets: &BTreeMap<String, f64>) -> (Vec<String>, bool) {
    let tolerance = budgets.get("perf.tolerance_percent").copied().unwrap_or(TOLERANCE);
    let (mut lines, mut ok) = (Vec::new(), true);
    for report in reports {
        for (suffix, span) in [("step_ms", "step"), ("draw_ms", "draw"), ("compile_ms", "compile")] {
            let key = format!("perf.{}_{suffix}", report.key);
            let measured = if span == "compile" { report.compile_ms } else { report.median(span) };
            let (Some(limit), Some(median)) = (budgets.get(&key), measured) else { continue };
            let allowed = limit * (1.0 + tolerance / 100.0);
            let passed = median <= allowed;
            ok &= passed;
            lines.push(format!(
                "{}  {key} <= {limit}: {} {span} of {median:.3} ms{}",
                if passed { "ok  " } else { "FAIL" },
                if span == "compile" { "a" } else { "a median" },
                if passed {
                    String::new()
                } else {
                    format!(", over the {allowed:.3} ms that {tolerance}% allows")
                }
            ));
        }
    }
    (lines, ok)
}

/// `frost bench`: reads the arguments, measures and prints. `Ok(false)` means `--check`
/// found a number over its budget.
pub(crate) fn bench(args: &[String]) -> Result<bool, RunError> {
    let options = parse(args)?;
    let (mut games, mut skipped) = (Vec::new(), Vec::new());
    for place in &options.places {
        match place.is_dir() {
            true => crate::test::find(place, &mut games, &mut skipped),
            false => games.push(place.clone()),
        }
    }
    if games.is_empty() {
        return Err(RunError::Usage(
            "which game? Name a project file, or a folder that holds games.".into(),
            USAGE,
        ));
    }
    // What the scripts print is not part of a measurement.
    frost_script::hold_prints();
    let mut reports = Vec::new();
    for game in &games {
        // Each of several games is measured in a process of its own, so that the
        // memory one of them holds is not counted against the next.
        let report = match games.len() {
            1 => measure(game, &options)?,
            _ => apart(game, &options)?,
        };
        if !options.json {
            print!("{}", report.text());
        }
        reports.push(report);
        frost_script::hold_prints();
    }
    let mut checked = (Vec::new(), true);
    if options.check {
        let budgets = crate::budgets::here().map_err(|problem| RunError::Usage(problem, USAGE))?;
        checked = held(&reports, &budgets);
        if checked.0.is_empty() {
            checked
                .0
                .push("no `perf.` key in budgets.toml names one of these games: nothing is held yet".into());
        }
    }
    match options.json {
        true => {
            let games: Vec<Value> = reports.iter().map(Report::json).collect();
            println!(
                "{}",
                json!({"next": crate::next::command("bench"), "games": games, "checked": checked.0, "passed": checked.1})
            );
        }
        false => checked.0.iter().for_each(|line| println!("{line}")),
    }
    Ok(checked.1)
}

/// What draws that began only because the picture before was on a shelf it could not be
/// drawn with cost (`size_draws`), what makes them, and the two cures, a sentence each.
fn sized(sizes: f64) -> String {
    format!(
        "  {sizes:.0} draws a frame began where the picture before was on another shelf and was not drawn with it: a size past the 8 a draw binds together, a picture with levels, or a run of more than 16 quads of one size or a quad over 4,096 pixels, which are drawn alone because that is cheaper; pictures of 8 sizes or fewer are drawn together, with no pixel changed; an atlas file (docs/atlases.md) draws pictures of many sizes from one page, by its edge rule\n"
    )
}
#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    /// Night City's frame as the bench waits it out (27.7 ms: 15.8 of the processor's,
    /// 11.9 waiting for the card's 11.3) against the larger of the two, near a window's
    /// 14.4 to 17.4; a frame whose card's time never came back has no overlapped figure.
    #[test]
    fn an_overlapped_frame_is_the_larger_of_the_processor_s_part_and_the_card_s() {
        const MS: u64 = 1_000_000;
        let frames = [27_700_000, 20 * MS, 10 * MS];
        let waits = vec![11_900_000, 2 * MS, 0];
        let card = vec![(0, 11_300_000), (1, 19 * MS)];
        assert_eq!(overlapped(&frames, Some(&waits), Some(&card)), Some(vec![15_800_000, 19 * MS]));
        assert_eq!(overlapped(&frames, Some(&waits), Some(&Vec::new())), None, "no timestamps");
        assert_eq!(overlapped(&frames, None, None), None);
    }

    #[test]
    fn the_arguments_are_read_and_a_wrong_one_is_a_usage_error() {
        let options = parse(&args("--steps 90 --warm 5 --draw --json a/game.toml stress")).unwrap();
        assert_eq!((options.steps, options.warm, options.draw, options.json), (Some(90), 5, true, true));
        assert_eq!(options.places, [PathBuf::from("a/game.toml"), PathBuf::from("stress")]);
        for (line, says) in [
            ("--steps", "`--steps` needs a number"),
            ("--steps many", "`--steps many` is not a whole number"),
            ("--steps 0", "`--steps 0` measures nothing"),
            ("--fast", "`--fast` is not an option of `frost bench`"),
        ] {
            let message = parse(&args(line)).unwrap_err().to_string();
            assert!(message.starts_with("E0501: ") && message.contains(says), "{line}: {message}");
        }
    }

    #[test]
    fn a_spread_is_the_median_the_99th_and_the_worst_with_absent_steps_as_nothing() {
        let mut values: Vec<u64> = (1..=100).map(|n| n * 1_000_000).collect();
        let row = spread("step", &mut values, 100, 1e6);
        assert_eq!((row.median, row.p99, row.worst), (51.0, 99.0, 100.0));
        // A span that ran in one step of four: its median is nothing, its worst is that one.
        let row = spread("reload", &mut vec![8_000_000], 4, 1e6);
        assert_eq!((row.median, row.worst), (0.0, 8.0));
    }

    #[test]
    fn a_game_s_key_is_its_folder_and_any_other_file_name() {
        assert_eq!(key_of(Path::new("stress/sprites/game.toml")), "sprites");
        assert_eq!(key_of(Path::new("stress/sprites/50k.toml")), "sprites_50k");
        assert_eq!(key_of(Path::new("My Game/game-pad.toml")), "my_game_game_pad");
    }

    #[test]
    fn a_number_is_held_to_its_budget_with_a_tolerance_and_a_game_with_no_key_is_not_held() {
        let report = |key: &str, step: f64| Report {
            game: PathBuf::from("game.toml"),
            key: key.to_owned(),
            steps: 10,
            warm: 0,
            checksum: 0,
            load_ms: 0.0,
            compile_ms: None,
            per_second: 0.0,
            spans: vec![Row { name: "step".into(), median: step, p99: step, worst: step }],
            counters: Vec::new(),
            script_bytes: 0,
            sizes: Vec::new(),
            memory: None,
            loaded: None,
            slowest: None,
            load: None,
            drawn: false,
            peak: None,
        };
        let reports = [report("sprites", 1.05), report("bodies", 2.3), report("free", 99.0)];
        let budgets = BTreeMap::from([
            ("perf.sprites_step_ms".to_owned(), 1.0),
            ("perf.bodies_step_ms".to_owned(), 2.0),
            ("perf.sprites_draw_ms".to_owned(), 1.0),
        ]);
        let (lines, ok) = held(&reports, &budgets);
        assert!(!ok);
        assert_eq!(lines.len(), 2, "one line a key that has a number: {lines:?}");
        assert!(
            lines[0].starts_with("ok    perf.sprites_step_ms <= 1: a median step of 1.050 ms"),
            "{lines:?}"
        );
        assert!(lines[1]
            .starts_with("FAIL  perf.bodies_step_ms <= 2: a median step of 2.300 ms, over the 2.200 ms"));
        let loose = BTreeMap::from([
            ("perf.bodies_step_ms".to_owned(), 2.0),
            ("perf.tolerance_percent".to_owned(), 20.0),
        ]);
        assert!(held(&reports, &loose).1);
    }

    #[test]
    fn a_report_is_read_back_from_its_json_as_it_was() {
        let report = Report {
            game: PathBuf::from("stress/sprites/50k.toml"),
            key: "sprites_50k".into(),
            steps: 120,
            warm: 30,
            checksum: 0x6596_6290_478a_c7dd,
            load_ms: 252.5,
            compile_ms: Some(4.0),
            per_second: 97.25,
            spans: vec![Row { name: "step".into(), median: 8.5, p99: 41.25, worst: 44.5 }],
            counters: vec![
                Row { name: "quads".into(), median: 50000.0, p99: 50000.0, worst: 50000.0 },
                Row {
                    name: "gpu.texture_bytes".into(),
                    median: 1_996_596_528.0,
                    p99: 1_996_596_528.0,
                    worst: 1_996_596_528.0,
                },
                Row {
                    name: "gpu.buffer_bytes".into(),
                    median: 61_302_024.0,
                    p99: 61_302_024.0,
                    worst: 61_302_024.0,
                },
                Row {
                    name: "gpu.target_bytes".into(),
                    median: 33_382_400.0,
                    p99: 33_382_400.0,
                    worst: 33_382_400.0,
                },
            ],
            script_bytes: 520_000,
            sizes: vec![("bodies".into(), 0), ("entities".into(), 100_001)],
            memory: Some((87_600_000, 18)),
            loaded: Some(21_400_000),
            slowest: Some(Slowest {
                step: 77,
                ms: 44.5,
                stage: ("scripts".into(), 40.0),
                span: Some(("script sprites.luau".into(), 39.5)),
            }),
            load: Some(1.5),
            drawn: true,
            peak: Some(0.5),
        };
        let back = Report::from_json(&report.game, &report.json(), true).unwrap();
        assert_eq!(back.text(), report.text());
        let said = report.text();
        assert!(
            said.contains("  slowest: 44.500 ms at step 77: scripts 40.000 ms, of which script sprites.luau 39.500 ms\n"),
            "{said}"
        );
        assert!(
            said.contains(
                "87.6 MB at most (the process, seen 18 times) and 21.4 MB once loaded, before the first draw"
            ),
            "{said}"
        );
        // What the device holds by the engine's count, beside the process's figure, and
        // a ten-digit counter in a column of its own.
        assert!(
            said.contains("; the graphics device holds 2091.3 MB the engine counted (pictures 1996.6, buffers 61.3, targets 33.4)"),
            "{said}"
        );
        assert!(
            said.contains("  gpu.texture_bytes               1996596528    1996596528    1996596528\n"),
            "{said}"
        );
        // The slowest step is the one a span says it is, and a stage is not a span of it.
        let span = |name: &str, ns| frost_profile::SpanStat {
            name: name.into(),
            count: 1,
            total_ns: ns,
            max_ns: ns,
        };
        let spans = [
            span("step", 900),
            span("physics", 500),
            span("physics.solve", 300),
            span("scripts", 400),
            span("script a.luau", 390),
        ];
        let slowest = Slowest::of(12, 1000, &spans);
        assert_eq!(
            (slowest.stage.0.as_str(), slowest.span.unwrap().0.as_str()),
            ("physics", "physics.solve")
        );
        assert_eq!(Slowest::of(1, 5, &[]).span, None);
        assert_eq!(back.json(), report.json());
    }

    #[test]
    fn the_load_average_is_read_where_uptime_says_one() {
        // Not on every system; where it is, it is a number that is not negative.
        assert!(load_average().is_none_or(|load| load >= 0.0));
    }
}
