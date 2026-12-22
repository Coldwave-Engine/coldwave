//! Landing reuses test --write or copy.land. Review accepts only the pending pixels
//! already on disk: it never takes a fresh picture in place of one the person saw.
use std::fs;
use std::io::{BufRead, Write};
use std::path::Path;
use std::process::Command;

use frost_remote::Session;
use serde_json::{json, Value};

use crate::golden::{self, Options};
use crate::run::RunError;

fn git(folder: &Path, args: &[&str]) -> Result<String, RunError> {
    let output = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .output()
        .map_err(|error| golden::wrong(format!("git: {error}")))?;
    if !output.status.success() {
        return Err(golden::wrong(format!(
            "git {}: {}",
            args[0],
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

pub(crate) fn land(mut options: Options) -> Result<u8, RunError> {
    let mut game = golden::game(options.game.as_deref())?;
    if !options.params.contains_key("copy") {
        let folder = game.parent().unwrap();
        if let Some(copies) =
            folder.parent().filter(|parent| parent.file_name().is_some_and(|name| name == "copies"))
        {
            if let Some(frost) =
                copies.parent().filter(|parent| parent.file_name().is_some_and(|name| name == ".frost"))
            {
                if options.undo {
                    return Err(golden::wrong("undo a copy landing with project.undo {landing}."));
                }
                options.params.insert("copy".into(), json!(folder.file_name().unwrap().to_string_lossy()));
                game = frost.parent().unwrap().join(game.file_name().unwrap());
            }
        }
    }
    let folder = game.parent().unwrap();
    if options.params.contains_key("copy") {
        let mut session = Session::load(&game)?;
        let answer = golden::call(&mut session, "copy.land", &options.params)?;
        show(options.json, "LANDED", &answer.to_string(), "frost prove")?;
        return Ok(0);
    }
    git(folder, &["rev-parse", "--verify", "HEAD"])?;
    if options.undo {
        let subject = git(folder, &["log", "-1", "--format=%s"])?;
        let head = git(folder, &["rev-parse", "HEAD"])?;
        let local = git(folder, &["log", "-1", "--format=%H", "--", "."])?;
        if !subject.starts_with("frost land:") || head != local {
            return Err(golden::wrong("HEAD is not a frost landing; nothing undone."));
        }
        if !git(folder, &["status", "--porcelain"])?.is_empty() {
            return Err(golden::wrong("keep or commit the current edits before undoing a landing."));
        }
        let result = git(folder, &["revert", "--no-edit", "HEAD"])?;
        show(options.json, "UNDONE", &result, "frost prove")?;
        return Ok(0);
    }
    // Refuse before accepting anything when git cannot make the final commit.
    git(folder, &["var", "GIT_AUTHOR_IDENT"])?;
    git(folder, &["var", "GIT_COMMITTER_IDENT"])?;
    let mut session = Session::load(&game)?;
    if session.replay().is_none() {
        return Err(golden::wrong("there is no recorded run to land."));
    }
    if !session.shots().is_empty() {
        // Acceptance must not silently skip pictures on a machine without an adapter.
        session.draw()?;
        session.wait_for_device();
    }
    if options.gate {
        let baseline = golden::Baseline::read(&game, None)?;
        let mut params = options.params.clone();
        params.insert("before".into(), json!({"folder": baseline.folder}));
        let proof = golden::call(&mut session, "change.prove", &params)?;
        if proof["passes"] != true {
            show(options.json, "REJECTED", proof["line"].as_str().unwrap_or_default(), "frost prove")?;
            return Ok(1);
        }
    }
    // Capture the existing verb's output so the landing's verdict is the last line.
    let output = Command::new(std::env::current_exe().map_err(|error| golden::wrong(error.to_string()))?)
        .args(["test", "--write", "--accept-shots", "--json"])
        .arg(&game)
        .output()
        .map_err(|error| golden::wrong(error.to_string()))?;
    if !output.status.success() {
        show(options.json, "REJECTED", &String::from_utf8_lossy(&output.stdout), "frost test")?;
        return Ok(1);
    }
    // Only this game's folder enters the commit; other staged work stays staged.
    git(folder, &["add", "-A", "--", ".", ":(exclude).frost"])?;
    let says = options.params["says"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    let message = format!("frost land: {}", if says.is_empty() { "accept recorded run" } else { &says });
    let result = git(folder, &["commit", "--only", "-m", &message, "--", ".", ":(exclude).frost"])?;
    show(options.json, "LANDED", &result, "frost prove  (undo: frost land --undo)")?;
    Ok(0)
}

fn show(json_output: bool, verdict: &str, line: &str, next: &str) -> Result<(), RunError> {
    golden::emit(
        json_output,
        &json!({"verdict":verdict,"line":line,"next":next}),
        &format!("{line}\n{verdict}\n"),
    )
}

pub(crate) fn review(options: Options) -> Result<u8, RunError> {
    let mut game = golden::game(options.game.as_deref())?;
    if let Some(copy) = options.params.get("copy").and_then(Value::as_str) {
        let mut parts = Path::new(copy).components();
        if !matches!(parts.next(), Some(std::path::Component::Normal(_))) || parts.next().is_some() {
            return Err(golden::wrong("--copy names one copy, not a path."));
        }
        game = game.parent().unwrap().join(".frost/copies").join(copy).join(game.file_name().unwrap());
    }
    let session = Session::load(&game)?;
    let shots = session.folder().join("shots");
    // What a proof found, in its own folder (`frost_remote::proof_evidence`), never the game's.
    let found = frost_remote::proof_evidence(session.folder());
    let pending: Vec<_> = session
        .shots()
        .iter()
        .filter(|shot| found.join(format!("{}.new.png", shot.name)).is_file())
        .collect();
    let total = pending.len();
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let mut left = 0;
    for shot in pending {
        let new = found.join(format!("{}.new.png", shot.name));
        let kept = shots.join(format!("{}.png", shot.name));
        let diff = found.join(format!("{}.diff.png", shot.name));
        eprintln!(
            "{} · step {}\n  diff: {}\n  new:  {}",
            shot.name,
            shot.step,
            frost_platform::slashed(&diff),
            frost_platform::slashed(&new)
        );
        eprint!("accept / reject / skip [skip]: ");
        std::io::stderr().flush().map_err(|error| golden::wrong(error.to_string()))?;
        let mut choice = String::new();
        input.read_line(&mut choice).map_err(|error| golden::wrong(error.to_string()))?;
        eprintln!();
        if !accept(&kept, &new, choice.trim())? {
            left += 1;
        }
    }
    let selected = (options.game.is_some() || options.params.contains_key("copy")).then_some(game.as_path());
    let next = golden::command(if left == 0 { "land" } else { "review" }, selected);
    println!("REVIEW: {total} changed shots, {left} unaccepted");
    eprintln!("next: {next}{}", if left == 0 { "" } else { "  (unaccepted pictures remain)" });
    Ok(u8::from(left > 0))
}

fn accept(kept: &Path, new: &Path, choice: &str) -> Result<bool, RunError> {
    if !matches!(choice, "accept" | "a") {
        return Ok(false);
    }
    let bytes = fs::read(new).map_err(|error| golden::wrong(error.to_string()))?;
    let old = fs::read(kept).map_err(|error| golden::wrong(error.to_string()))?;
    // Decode and validate both before replacing a kept picture.
    frost_remote::compare(kept, &old, &bytes)?;
    fs::write(kept, bytes).map_err(|error| golden::wrong(error.to_string()))?;
    fs::remove_file(new).map_err(|error| golden::wrong(error.to_string()))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skipping_or_rejecting_never_writes_or_reads_a_picture() {
        for choice in ["skip", "reject", "", "nonsense"] {
            assert!(!accept(Path::new("missing.png"), Path::new("missing.new.png"), choice).unwrap());
        }
    }
}
