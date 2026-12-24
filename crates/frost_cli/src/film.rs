//! `frost film`: a recorded run filmed from the cameras of a camera file, in one pass
//! forward through the run (`frost_remote::film` says how a frame is made). The run is
//! played once with no picture to plan, then again drawing every moment each film asks
//! for, each segment's frames piped raw to an ffmpeg of its own (`film/encode.rs`), and
//! the run held to its recording's checksum all the way: a film is of the recorded run,
//! or it is not made.

mod encode;

use frost_platform::slashed;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use frost_core::PlayerId;
use frost_remote::film::{self, CutRun, FilmError, Held, Lens, Overlaid, Plan, Sum};
use frost_remote::Session;

const USAGE: &str = "Usage: frost film GAME.toml --cameras FILE.toml [--cameras FILE.toml]... [--out DIR] [--size WxH] [--fps N] [--shutter K] [--angle DEGREES] [--only CAMERA]... [--player N] [--takes] [--codec x264|videotoolbox|prores] [--frames] [--check] [--still STEP]...";

/// What the command line asked.
struct Options {
    game: PathBuf,
    cameras: Vec<PathBuf>,
    out: Option<PathBuf>,
    size: (u32, u32),
    fps: f64,
    shutter: u16,
    angle: f64,
    only: Vec<String>,
    /// The player the run is filmed for (`For`).
    player: PlayerId,
    takes: bool,
    codec: String,
    frames: bool,
    check: bool,
    stills: Vec<u64>,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let usage = |said: String| format!("{said}\n{USAGE}");
    let mut options = Options {
        game: PathBuf::new(),
        cameras: Vec::new(),
        out: None,
        size: (1920, 1080),
        fps: 60.0,
        shutter: 8,
        angle: 360.0,
        only: Vec::new(),
        player: PlayerId(0),
        takes: false,
        codec: "x264".into(),
        frames: false,
        check: false,
        stills: Vec::new(),
    };
    let mut game = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value =
            |what: &str| args.next().cloned().ok_or_else(|| usage(format!("`{arg}` takes {what}.")));
        match arg.as_str() {
            "--cameras" => options.cameras.push(PathBuf::from(value("a camera file")?)),
            "--out" => options.out = Some(PathBuf::from(value("a folder")?)),
            "--size" => {
                let text = value("a size, WxH")?;
                let sides = text
                    .split_once('x')
                    .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)));
                options.size = sides.filter(|(w, h)| (2..=8192).contains(w) && (2..=8192).contains(h) && w % 2 == 0 && h % 2 == 0).ok_or_else(|| {
                    usage(format!("`--size {text}` is not a film's size. Write an even width and height, each from 2 to 8192, like `--size 3840x2160`."))
                })?;
            }
            "--fps" => {
                let text = value("frames a second")?;
                options.fps = text
                    .parse()
                    .ok()
                    .filter(|n: &f64| (1.0..=240.0).contains(n))
                    .ok_or_else(|| usage(format!("`--fps {text}` is frames a second, 1 to 240.")))?;
            }
            "--shutter" => {
                let text = value("moments a frame")?;
                options.shutter = text.parse().ok().filter(|n: &u16| (1..=64).contains(n)).ok_or_else(|| usage(format!("`--shutter {text}` is the moments drawn for each frame, 1 to 64 (1: no motion blur, for a preview).")))?;
            }
            "--angle" => {
                let text = value("degrees")?;
                options.angle = text.parse().ok().filter(|n: &f64| (1.0..=360.0).contains(n)).ok_or_else(|| usage(format!("`--angle {text}` is how long the shutter is open, in degrees of the frame: 1 to 360.")))?;
            }
            "--only" => options.only.push(value("a camera's name")?),
            "--player" => options.player = crate::run::player(&value("a player's number")?).map_err(usage)?,
            "--takes" => options.takes = true,
            "--codec" => {
                let text = value("x264, videotoolbox or prores")?;
                if !["x264", "videotoolbox", "prores"].contains(&text.as_str()) {
                    return Err(usage(format!("`--codec {text}` is x264 (the default), videotoolbox (a Mac's hardware) or prores (a master to edit).")));
                }
                options.codec = text;
            }
            "--frames" => options.frames = true,
            "--check" => options.check = true,
            "--still" => {
                let text = value("a step")?;
                options.stills.push(
                    text.parse().map_err(|_| usage(format!("`--still {text}` is a step of the run.")))?,
                );
            }
            flag if flag.starts_with("--") => {
                return Err(usage(format!("`{flag}` is not an option of frost film.")))
            }
            path => {
                if game.replace(PathBuf::from(path)).is_some() {
                    return Err(usage(format!("`{path}` is a second game: film one at a time.")));
                }
            }
        }
    }
    options.game = game.ok_or_else(|| usage("Name the game's project file.".into()))?;
    if options.cameras.is_empty() {
        return Err(usage("Name a camera file with `--cameras FILE.toml`.".into()));
    }
    if options.out.is_none() && !options.check {
        return Err(usage("Name the folder the films are written to with `--out DIR`.".into()));
    }
    Ok(options)
}

pub(crate) fn film(args: &[String]) -> Result<(), String> {
    let options = parse(args)?;
    let mut files = Vec::new();
    for file in &options.cameras {
        let text = fs::read_to_string(file).map_err(|error| format!("{}: {error}", slashed(file)))?;
        files.push((slashed(file), text));
    }
    let said = |error: FilmError| error.to_string();
    let track = film::read_all(&files).map_err(said)?;
    let started = Instant::now();
    let mut planning = load(&options)?;
    let plan = film::plan(&mut planning, track, options.takes, &options.only).map_err(said)?;
    drop(planning);
    let planned = started.elapsed().as_secs_f64();
    if options.check {
        print!("{}", summary(&plan, &options, planned));
        return Ok(());
    }
    let out = options.out.clone().expect("checked in parse");
    fs::create_dir_all(&out).map_err(|error| format!("{}: {error}", slashed(&out)))?;
    // Whole, so the lists ffmpeg reads name the same files from any folder.
    let out = std::path::absolute(&out).map_err(|error| format!("{}: {error}", slashed(&out)))?;
    if !options.stills.is_empty() {
        return stills(&options, &plan, &out);
    }
    let ffmpeg = if options.frames { None } else { Some(encode::ffmpeg()?) };
    let report = render(&options, &plan, &out, ffmpeg.as_deref())?;
    fs::write(out.join("film.txt"), &report)
        .map_err(|error| format!("{}: {error}", slashed(&out.join("film.txt"))))?;
    print!("{report}");
    Ok(())
}

/// The game as it is filmed: loaded, and shown to the player asked for.
fn load(options: &Options) -> Result<Session, String> {
    let mut game = Session::load(&options.game).map_err(|error| error.to_string())?;
    game.show_player(options.player).map_err(|error| error.to_string())?;
    Ok(game)
}

/// What `--check` prints: each camera's span, the outputs and their length, and the time
/// it would take at the size and shutter asked.
fn summary(plan: &Plan, options: &Options, planned: f64) -> String {
    let mut said = String::new();
    let _ = writeln!(
        said,
        "run: steps 0 to {} ({:.1} s), planned in {planned:.1} s",
        plan.end,
        plan.end as f64 / 60.0
    );
    for (at, camera) in plan.track.cameras.iter().enumerate() {
        let (from, to) = plan.span(at);
        let _ = writeln!(said, "camera {}: steps {from} to {to}", camera.name);
    }
    let mut moments = 0u64;
    for output in &plan.outputs {
        let frames: u32 = output.segments.iter().map(|s| plan.segments[*s].frames(options.fps)).sum();
        moments += u64::from(frames) * u64::from(options.shutter);
        let _ = writeln!(
            said,
            "{}.{}: {} segment(s), {frames} frames, {:.2} s",
            output.name,
            encode::extension(&options.codec),
            output.segments.len(),
            f64::from(frames) / options.fps
        );
    }
    let pixels = f64::from(options.size.0) * f64::from(options.size.1);
    // Measured on an Apple M4 Max: about 13 ms a moment at 1920x1080 on a light game.
    let estimate = moments as f64 * 0.013 * pixels / (1920.0 * 1080.0);
    let _ = writeln!(
        said,
        "estimate: {moments} moments at {}x{}, about {estimate:.0} s",
        options.size.0, options.size.1
    );
    said
}

/// The lens a camera of `plan` is evaluated with, at `size`.
fn lens(plan: &Plan, size: (u32, u32)) -> Lens {
    Lens { aspect: f64::from(size.0) / f64::from(size.1), flat: plan.flat }
}

/// `--still STEP`: each camera's picture at each step asked, one moment, as PNG files.
fn stills(options: &Options, plan: &Plan, out: &Path) -> Result<(), String> {
    let mut game = load(options)?;
    let mut steps = options.stills.clone();
    steps.sort_unstable();
    for step in steps {
        while game.steps() < step.min(plan.end) {
            game.step_recorded().map_err(|error| error.to_string())?;
        }
        for (at, camera) in plan.track.cameras.iter().enumerate() {
            if !options.only.is_empty() && !options.only.contains(&camera.name) {
                continue;
            }
            let p = game.steps() as f64;
            let shot = film::shot(&plan.track.cameras[at], &plan.paths, p, p, lens(plan, options.size));
            // One picture read back alone: a still, the same whichever others were asked.
            game.still();
            let rgba =
                game.film_picture(None, &shot, options.size, [0.0; 2]).map_err(|error| error.to_string())?;
            let file = out.join(format!("{}-{step}.png", camera.name));
            fs::write(&file, frost_assets::image::encode(options.size.0, options.size.1, &rgba))
                .map_err(|error| format!("{}: {error}", slashed(&file)))?;
            println!("{}", slashed(&file));
        }
    }
    Ok(())
}

/// Where a segment's frames go.
enum Sink {
    Encoder(encode::Encoder),
    Frames(PathBuf),
}

/// Draws every moment of every output in one pass forward, writes the films, and returns
/// the record (`film.txt`).
fn render(options: &Options, plan: &Plan, out: &Path, ffmpeg: Option<&Path>) -> Result<String, String> {
    let started = Instant::now();
    let mut game = load(options)?;
    game.tape_sound();
    let (size, fps, shutter) = (options.size, options.fps, options.shutter);
    let wanted: Vec<usize> = (0..plan.segments.len()).collect();
    let moments = plan.moments(&wanted, fps, shutter, options.angle);
    // The segments' films, in a folder of this run's own: only what it wrote is removed.
    let parts = out.join(format!(".parts-{}", std::process::id()));
    if ffmpeg.is_some() {
        fs::create_dir(&parts).map_err(|error| format!("{}: {error}", slashed(&parts)))?;
    }
    let mut sums: Vec<Option<Sum>> = (0..plan.segments.len()).map(|_| None).collect();
    let mut sinks: Vec<Option<Sink>> = (0..plan.segments.len()).map(|_| None).collect();
    let mut made: Vec<Option<PathBuf>> = vec![None; plan.segments.len()];
    let mut written = vec![0u32; plan.segments.len()];
    let mut before = frost_core::Moment::default();
    let mut held = Held::new(game.replay());
    held.add(0, game.checksum()).map_err(|error| error.to_string())?;
    let lens = lens(plan, size);
    let total: u32 = plan.segments.iter().map(|s| s.frames(fps)).sum();
    let (mut done, mut told) = (0u32, Instant::now());
    let mut drawing = 0.0f64;
    for moment in &moments {
        let to = if moment.p <= 0.0 { 0 } else { moment.p.ceil() as u64 };
        while game.steps() < to {
            game.film_moment(&mut before);
            game.step_recorded().map_err(|error| error.to_string())?;
            held.add(game.steps(), game.checksum()).map_err(|error| error.to_string())?;
        }
        let t = (moment.p - (to as f64 - 1.0)) as f32;
        let between = (to > 0 && t < 1.0).then_some((&mut before, t));
        let segment = &plan.segments[moment.segment as usize];
        let shot = film::shot(&plan.track.cameras[segment.camera], &plan.paths, moment.p, moment.c, lens);
        let shift = film::jitter(moment.k, shutter, size);
        let drew = Instant::now();
        let rgba = game.film_picture(between, &shot, size, shift).map_err(|error| error.to_string())?;
        drawing += drew.elapsed().as_secs_f64();
        let at = moment.segment as usize;
        let sum = sums[at].get_or_insert_with(|| Sum::new(size.0, size.1));
        sum.add(&rgba);
        if sum.count() < u32::from(shutter) {
            continue;
        }
        let frames = segment.frames(fps);
        let rgb = sum.finish(moment.frame, overlay(plan, segment.output, at, moment.frame, fps));
        if sinks[at].is_none() {
            let name = format!("{}-{at}", plan.outputs[segment.output].name);
            sinks[at] = Some(match ffmpeg {
                Some(ffmpeg) => Sink::Encoder(encode::Encoder::start(
                    ffmpeg,
                    &parts.join(format!("{name}.{}", encode::extension(&options.codec))),
                    size,
                    fps,
                    &options.codec,
                )?),
                None => {
                    let folder = out.join(&plan.outputs[segment.output].name);
                    fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", slashed(&folder)))?;
                    Sink::Frames(folder)
                }
            });
        }
        match sinks[at].as_mut().expect("made above") {
            Sink::Encoder(encoder) => encoder.frame(rgb)?,
            Sink::Frames(folder) => {
                let before: u32 = plan.outputs[segment.output]
                    .segments
                    .iter()
                    .take_while(|s| **s != at)
                    .map(|s| plan.segments[*s].frames(fps))
                    .sum();
                let file = folder.join(format!("frame_{:05}.png", before + moment.frame + 1));
                let rgba: Vec<u8> =
                    rgb.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
                fs::write(&file, frost_assets::image::encode(size.0, size.1, &rgba))
                    .map_err(|error| format!("{}: {error}", slashed(&file)))?;
            }
        }
        written[at] += 1;
        done += 1;
        if written[at] == frames {
            sums[at] = None;
            if let Some(Sink::Encoder(encoder)) = sinks[at].take() {
                made[at] = Some(encoder.finish()?);
            }
        }
        if told.elapsed().as_secs() >= 10 {
            told = Instant::now();
            let each = started.elapsed().as_secs_f64() / f64::from(done);
            eprintln!(
                "frost film: {done} of {total} frames, {:.0} ms a frame, about {:.0} s left",
                each * 1000.0,
                each * f64::from(total - done)
            );
        }
    }
    while game.steps() < held.until() {
        game.step_recorded().map_err(|error| error.to_string())?;
        held.add(game.steps(), game.checksum()).map_err(|error| error.to_string())?;
    }
    let tape = game.taped_sound().unwrap_or_default();
    let mut report = String::new();
    let _ = writeln!(report, "frost film {}", std::env::args().skip(2).collect::<Vec<_>>().join(" "));
    let _ = writeln!(report, "frost {} (commit {})", crate::changes::engine(), crate::COMMIT);
    match held.held() {
        Some(sum) => {
            let _ = writeln!(report, "run checksum: {sum:016x} at step {}, the recording's", held.until());
        }
        None => {
            let _ = writeln!(report, "run checksum: none held (the game has no `replay`)");
        }
    }
    if let Some(ffmpeg) = ffmpeg {
        let _ = writeln!(
            report,
            "{} ({})",
            encode::version(ffmpeg),
            encode::codec_args(&options.codec).join(" ")
        );
        for output in &plan.outputs {
            let parts: Vec<PathBuf> = output.segments.iter().filter_map(|s| made[*s].clone()).collect();
            let heard: Vec<(f64, bool, u32)> = output
                .segments
                .iter()
                .map(|s| {
                    let segment = &plan.segments[*s];
                    match segment.run {
                        CutRun::Steps { from, rate, .. } => (from, rate == 1.0, segment.frames(fps)),
                        CutRun::Hold { .. } => (0.0, false, segment.frames(fps)),
                    }
                })
                .collect();
            let wav = out.join(format!("{}.wav", output.name));
            fs::write(&wav, encode::sound(&tape, &heard, fps, plan.track.sound))
                .map_err(|error| format!("{}: {error}", slashed(&wav)))?;
            let file = out.join(format!("{}.{}", output.name, encode::extension(&options.codec)));
            encode::join(ffmpeg, &parts, Some(&wav), &file)?;
            if output.name != "film" {
                let _ = fs::remove_file(&wav);
            }
            let frames: u32 = heard.iter().map(|h| h.2).sum();
            let _ = writeln!(report, "{}: {frames} frames, {:.2} s", slashed(&file), f64::from(frames) / fps);
        }
    }
    for part in made.iter().flatten() {
        let _ = fs::remove_file(part);
    }
    let _ = fs::remove_dir(&parts);
    let seconds = started.elapsed().as_secs_f64();
    let _ = writeln!(
        report,
        "{} frames at {}x{}, {fps} a second, {shutter} moments a frame: {seconds:.1} s, {:.0} ms a frame ({:.0} ms drawing and reading back)",
        total,
        size.0,
        size.1,
        seconds * 1000.0 / f64::from(total.max(1)),
        drawing * 1000.0 / f64::from(total.max(1))
    );
    Ok(report)
}

/// The bars and the fade over frame `frame` of segment `at` of output `output`.
fn overlay(plan: &Plan, output: usize, at: usize, frame: u32, fps: f64) -> Overlaid {
    let overlay = plan.track.overlay;
    let segments = &plan.outputs[output].segments;
    let before: u32 = segments.iter().take_while(|s| **s != at).map(|s| plan.segments[*s].frames(fps)).sum();
    let total: u32 = segments.iter().map(|s| plan.segments[*s].frames(fps)).sum();
    let (from_start, to_end) =
        (f64::from(before + frame + 1) / fps, f64::from(total - before - frame - 1) / fps);
    let mut light = 1.0f64;
    if overlay.fade_in > 0.0 {
        light = light.min(from_start / overlay.fade_in);
    }
    if overlay.fade_out > 0.0 {
        light = light.min(to_end / overlay.fade_out);
    }
    Overlaid { letterbox: overlay.letterbox, light: light.clamp(0.0, 1.0) as f32 }
}
