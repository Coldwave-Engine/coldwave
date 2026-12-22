//! `frost playtest`: whether a game can still be won, as the protocol's `game.playtest`
//! answers it. The pilot the project names plays the game from its start with no window.
//!
//! ```text
//! $ frost playtest
//! won at step 4072: Game.mode is win. pilot.luau played it.
//!    4072  state.dawn nothing -> "e30.23"
//!    4072  Game.best 0 -> 14300
//!    4072  Game.mode "play" -> "win"
//!    4072  Game.phase 3 -> 0
//!    4072  Game.score 8300 -> 14300
//! recording  .frost/playtest/game.toml
//! still      .frost/playtest/game.png
//! checksum   5cee18c1d75d5322
//! ```
//!
//! The exit status is 0 only for a game that was won, so a script can ask; 1 for any other
//! end and for a project with no `[playtest]` to say one, and 2 when nothing was learnt of the
//! game: it does not load, the project file or the pilot has a mistake.

use std::path::{Path, PathBuf};

use frost_remote::Session;
use serde_json::{json, Map, Value};

use crate::golden;
use crate::run::RunError;

const USAGE: &str = "Usage: frost playtest [GAME.toml|FOLDER] [--steps N] [--json]";

/// Plays the game and prints how it ended: whether it was won.
pub(crate) fn playtest(args: &[String]) -> Result<bool, RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let (mut place, mut params, mut as_json) = (None, Map::new(), false);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => as_json = true,
            "--steps" => {
                let steps =
                    args.next().and_then(|steps| steps.parse::<u64>().ok()).filter(|steps| *steps > 0);
                let steps = steps
                    .ok_or_else(|| wrong("`--steps` needs a whole number of steps after it.".to_owned()))?;
                params.insert("steps".to_owned(), json!(steps));
            }
            flag if flag.starts_with('-') => return Err(wrong(format!("unknown option `{flag}`."))),
            _ if place.is_none() => place = Some(PathBuf::from(arg)),
            _ => return Err(wrong("name one game.".to_owned())),
        }
    }
    let place = place.unwrap_or_default();
    // Named as it was given, so the paths in the answer work from here.
    let game = if place.as_os_str().is_empty() || place.is_dir() { place.join("game.toml") } else { place };
    frost_script::hold_prints();
    let mut session = Session::load(Path::new(&game)).map_err(RunError::Game)?;
    let mut answer = golden::call(&mut session, "game.playtest", &params)?;
    // The picture is in its file: base64 on a terminal is no picture.
    answer.as_object_mut().expect("an answer is an object").remove("png");
    golden::emit(as_json, &answer, &text(&answer))?;
    Ok(answer["outcome"] == "won")
}

/// The answer as a person reads it.
fn text(answer: &Value) -> String {
    let rows = |list: &str| answer[list].as_array().cloned().unwrap_or_default();
    let said = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    // A value as it is, so that an empty text is seen: `""`, and `nothing` for one not there.
    let shown = |value: &Value| if value.is_null() { "nothing".to_owned() } else { value.to_string() };
    let mut text = said(&answer["line"]) + "\n";
    for row in rows("changed") {
        let (step, what) = (row["step"].to_string(), said(&row["what"]));
        text += &format!("  {step:>5}  {what} {} -> {}\n", shown(&row["was"]), shown(&row["now"]));
    }
    for row in rows("printed") {
        text += &format!(
            "  {}:{} at step {} printed: {}\n",
            said(&row["file"]),
            row["line"],
            row["step"],
            said(&row["text"])
        );
    }
    for item in rows("items") {
        text += &format!("- {}\n", said(&item["said"]));
    }
    for (name, key) in [("recording", "recording"), ("still    ", "still"), ("checksum ", "checksum")] {
        if let Some(value) = answer[key].as_str() {
            text += &format!("{name}  {value}\n");
        }
    }
    // An ask with a tool is an agent's to send; the others are a person's too.
    for next in rows("next").iter().filter(|next| next["tool"].is_null()) {
        text += &format!("next: {}\n", said(&next["why"]));
    }
    text
}
