//! The short author-facing verbs: clients of the same proof and optimization commands.
use std::fs;
use std::path::{Path, PathBuf};

use frost_remote::{Session, Trust};
use serde_json::{json, Map, Value};

use crate::run::RunError;

pub(crate) const USAGE: &str = "Usage: frost prove [GAME.toml|FOLDER] [--says PART,...] [--against REV|accepted] [--after N] [--json]\n       frost optimize try [GAME.toml] [--copy NAME] [--against REV|accepted] [--steps N] [--rounds N] [--draw] [--metric time|work] [--json]\n       frost land [GAME.toml] [--copy NAME] [--says PART,...] [--undo]\n       frost review [GAME.toml] [--copy NAME]";

pub(crate) fn wrong(problem: impl Into<String>) -> RunError {
    RunError::Usage(problem.into(), USAGE)
}

#[derive(Default)]
pub(crate) struct Options {
    pub game: Option<PathBuf>,
    pub params: Map<String, Value>,
    pub against: Option<String>,
    pub json: bool,
    pub gate: bool,
    pub undo: bool,
}

pub(crate) fn parse(verb: &str, args: &[String]) -> Result<Options, RunError> {
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" if verb != "review" => options.json = true,
            "--undo" if verb == "land" => options.undo = true,
            "--draw" if verb == "optimize" => {
                options.params.insert("draw".into(), json!(true));
            }
            "--after" | "--says" | "--against" | "--copy" | "--steps" | "--rounds" | "--metric" => {
                let allowed = match arg.as_str() {
                    "--after" => verb == "prove",
                    "--says" => verb != "review",
                    "--against" => matches!(verb, "prove" | "optimize"),
                    "--copy" => matches!(verb, "land" | "optimize" | "review"),
                    _ => verb == "optimize",
                };
                if !allowed {
                    return Err(wrong(format!("`{arg}` is not an option of `frost {verb}`.")));
                }
                let value = args.next().ok_or_else(|| wrong(format!("`{arg}` needs a value.")))?;
                match arg.as_str() {
                    "--against" => options.against = Some(value.clone()),
                    "--says" => {
                        options.gate = true;
                        let parts: Vec<_> = value.split(',').filter(|part| !part.is_empty()).collect();
                        for part in &parts {
                            crate::says::Said::read(part).map_err(wrong)?;
                        }
                        options
                            .params
                            .entry("says")
                            .or_insert(json!([]))
                            .as_array_mut()
                            .unwrap()
                            .extend(parts.into_iter().map(|part| json!(part)));
                    }
                    "--after" => {
                        let n = value
                            .parse::<u64>()
                            .map_err(|_| wrong("--after needs a whole record offset."))?;
                        options.params.insert("after".into(), json!(n));
                    }
                    "--steps" | "--rounds" => {
                        let n = value
                            .parse::<u64>()
                            .ok()
                            .filter(|n| *n > 0)
                            .ok_or_else(|| wrong(format!("`{arg}` needs a positive whole number.")))?;
                        options.params.insert(arg[2..].into(), json!(n));
                    }
                    _ => {
                        options.params.insert(arg[2..].into(), json!(value));
                    }
                }
            }
            flag if flag.starts_with('-') => return Err(wrong(format!("unknown option `{flag}`."))),
            _ if options.game.is_none() => options.game = Some(PathBuf::from(arg)),
            _ => return Err(wrong("name one game or folder.")),
        }
    }
    if options.params.contains_key("copy") && options.against.is_some() {
        return Err(wrong("give --copy or --against, not both."));
    }
    if options.undo && (options.gate || options.params.contains_key("copy")) {
        return Err(wrong("--undo takes back the last working-tree landing; give no --copy or --says."));
    }
    options.params.entry("says").or_insert(json!([]));
    Ok(options)
}

/// Resolve before reading a baseline, so a project named from its parent's folder has
/// the same name on disk and in git's file table.
pub(crate) fn game(path: Option<&Path>) -> Result<PathBuf, RunError> {
    let path = path.unwrap_or(Path::new("."));
    let path = if path.is_dir() { path.join("game.toml") } else { path.to_owned() };
    path.canonicalize().map_err(|error| {
        wrong(format!("{}: {error}. Name the game's project file.", frost_platform::slashed(&path)))
    })
}

/// Materialize the existing baseline reader's files for commands that take `before`.
/// No repository writes, and no new baseline format. The folder lives only for this call.
pub(crate) struct Baseline {
    pub folder: PathBuf,
    pub name: String,
}
impl Baseline {
    pub fn read(game: &Path, against: Option<&str>) -> Result<Self, RunError> {
        let accepted = || frost_remote::accepted_files(game, None).map(|(files, _)| files);
        let (files, name) = match against {
            Some("accepted") => (accepted(), "accepted".to_owned()),
            Some(rev) => (crate::differs::files_at(game, rev), rev.to_owned()),
            None => match accepted() {
                Some(files) => (Some(files), "accepted".into()),
                None => (crate::differs::files_at(game, "HEAD"), "HEAD".into()),
            },
        };
        if name == "accepted" {
            let manifest = frost_remote::accepted_folder(game).join("manifest.json");
            if let Ok(text) = fs::read_to_string(manifest) {
                let manifest: Value =
                    serde_json::from_str(&text).map_err(|error| wrong(error.to_string()))?;
                for file in
                    manifest["files"].as_array().into_iter().flatten().filter(|file| file["kept"].is_null())
                {
                    let Some(path) = file["name"].as_str() else { continue };
                    let now = fs::read(game.parent().unwrap().join(path)).ok();
                    if now.as_deref().map(frost_remote::accepted_hash).as_deref() != file["hash"].as_str() {
                        return Err(wrong(format!("the accepted baseline kept {path} by hash only; its old pixels or sound cannot be proved. Use --against HEAD (or a commit with the old file).")));
                    }
                }
            }
        }
        let files = files.ok_or_else(|| RunError::Says(frost_platform::slashed(game),
            format!("no baseline {name}; keep a known run with `frost test --write`, or commit the game first")))?;
        static SERIAL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let serial = SERIAL.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("frost-baseline-{}-{serial}", std::process::id()));
        fs::create_dir(&folder).map_err(|error| wrong(error.to_string()))?;
        let baseline = Self { folder, name };
        for (name, bytes) in files {
            let path = if Path::new(&name) == game {
                PathBuf::from(game.file_name().unwrap())
            } else {
                PathBuf::from(name)
            };
            if path.components().any(|part| !matches!(part, std::path::Component::Normal(_))) {
                return Err(wrong(format!(
                    "baseline path {} is not inside the game",
                    frost_platform::slashed(&path)
                )));
            }
            let to = baseline.folder.join(path);
            fs::create_dir_all(to.parent().unwrap()).map_err(|error| wrong(error.to_string()))?;
            fs::write(&to, bytes).map_err(|error| wrong(error.to_string()))?;
        }
        Ok(baseline)
    }
}
impl Drop for Baseline {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

pub(crate) fn call(
    session: &mut Session,
    command: &str,
    params: &Map<String, Value>,
) -> Result<Value, RunError> {
    frost_remote::call(session, Trust::Trusted, command, params).map_err(RunError::Game)
}

pub(crate) fn run(verb: &str, args: &[String]) -> Result<u8, RunError> {
    let args = if verb == "optimize" {
        if args.first().map(String::as_str) != Some("try") {
            return Err(wrong("use `frost optimize try`."));
        }
        &args[1..]
    } else {
        args
    };
    let options = parse(verb, args)?;
    frost_script::hold_prints();
    match verb {
        "prove" => crate::proof::prove(options),
        "land" => crate::landing::land(options),
        "review" => crate::landing::review(options),
        _ => optimize(options),
    }
}

fn optimize(mut options: Options) -> Result<u8, RunError> {
    let game = game(options.game.as_deref())?;
    let mut session = Session::load(&game)?;
    let baseline = if options.params.contains_key("copy") {
        None
    } else {
        // Optimization asks specifically about HEAD unless an accepted run was requested.
        Some(Baseline::read(&game, Some(options.against.as_deref().unwrap_or("HEAD")))?)
    };
    if let Some(baseline) = &baseline {
        options.params.insert("before".into(), json!({"folder": baseline.folder}));
    }
    let mut answer = call(&mut session, "optimize.try", &options.params)?;
    let code = match answer["verdict"].as_str() {
        Some("accepted") => 0,
        Some("trade") => 2,
        _ => 1,
    };
    let verb = match code {
        0 => "land",
        2 => "review",
        _ => "profile",
    };
    let mut next = command(verb, options.game.as_deref());
    if code == 0 || code == 2 {
        if let Some(copy) = options.params.get("copy").and_then(Value::as_str) {
            next += &format!(" --copy {}", argument(copy));
        }
    }
    answer["next"] = json!(next);
    emit(options.json, &answer, &optimization_text(&answer))?;
    Ok(code)
}

/// Keep the next command in the caller's game, including paths with spaces.
pub(crate) fn command(verb: &str, game: Option<&Path>) -> String {
    let mut command = format!("frost {verb}");
    if let Some(game) = game {
        command += &format!(" {}", argument(&frost_platform::slashed(game)));
    }
    command
}
fn argument(text: &str) -> String {
    if !text.is_empty() && text.bytes().all(|c| c.is_ascii_alphanumeric() || b"/._-".contains(&c)) {
        text.to_owned()
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

fn optimization_text(answer: &Value) -> String {
    let title = match answer["verdict"].as_str() {
        Some("accepted") => "ACCEPTED",
        Some("trade") => "A TRADE",
        _ => "REJECTED",
    };
    let result = format!(
        "{title}: {}\n",
        answer["why"].as_str().unwrap_or_default().lines().collect::<Vec<_>>().join(" ")
    );
    let mut text = String::new();
    let timed = &answer["ab"]["timed"];
    if let Some(ratio) = timed["ratio"].as_f64() {
        let percent = |value: &Value| (value.as_f64().unwrap_or(1.0) - 1.0) * 100.0;
        text += &format!(
            "time   {:+.1} %  [{:+.1} % {:+.1} %]  median of per-step ratios (quartiles)\n",
            (ratio - 1.0) * 100.0,
            percent(&timed["quartiles"][0]),
            percent(&timed["quartiles"][1])
        );
    }
    text += &format!(
        "world  {}\n",
        if answer["ab"]["identical"] == true {
            "same game at every measured step"
        } else {
            "differs; see the proof"
        }
    );
    text += &format!("work   {} → {}\n", answer["ab"]["work"][0], answer["ab"]["work"][1]);
    text += &format!("proof  {}\n", answer["test"]["line"].as_str().unwrap_or_default());
    for shot in answer["test"]["shots"].as_array().into_iter().flatten() {
        text += &format!("  shot {}\n", shot);
    }
    text += &result;
    text
}

/// Emit whole evidence only. An indivisible oversized answer is refused, never sliced.
pub(crate) fn emit(json_output: bool, answer: &Value, text: &str) -> Result<(), RunError> {
    let output = if json_output { format!("{answer}\n") } else { text.to_owned() };
    if output.len() > 4096 {
        return Err(wrong("one whole answer with its context exceeds 4096 bytes; narrow the game or comparison before asking again"));
    }
    print!("{output}");
    if !json_output {
        if let Some(next) = answer["next"].as_str() {
            eprintln!("next: {next}");
        }
    }
    Ok(())
}
