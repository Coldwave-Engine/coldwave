//! The screens compiler measured as the tools run it: `screens::compile` of a game's
//! folder through the tools' `Source`, as a load and a save under `frost dev` call it, in
//! a release build with none of the tests' code. `examples/screens_speed.rs` runs it for
//! a count from outside the process (instructions retired, a sampling profiler).

use std::path::Path;

/// Compiles the screens of the game in `folder` `times` times as `case` says: `cold`
/// (nothing kept from before), `nothing` (nothing changed), `save` (the largest screen's
/// file written with a comment more, then compiled: the folder must be a copy that may be
/// written), `edit` (the same with the words of its first text element changed each
/// time, so its piece of the form is another) or `written` (only the write, for its
/// share of `save`). Compiled once
/// before, so a count at 1 and at 1 + N times differs by N of the case alone. Returns
/// the screens and their lines.
pub fn screens_speed(folder: &Path, case: &str, times: usize) -> Result<(usize, usize), String> {
    let source = crate::source::Source::disk();
    let text = std::fs::read_to_string(folder.join("game.toml")).map_err(|e| e.to_string())?;
    let mut project = crate::project::parse(&text).map_err(|e| e.to_string())?.ok_or("no project")?;
    let screens = crate::screens::of(&project, folder, &source);
    crate::screens::furnish(&mut project);
    let texts: Vec<String> = screens
        .iter()
        .map(|screen| std::fs::read_to_string(folder.join(screen)).unwrap_or_default())
        .collect();
    let lines = texts.iter().map(|text| text.lines().count()).sum();
    let largest = (0..texts.len()).max_by_key(|at| texts[*at].len()).unwrap_or(0);
    let compile = || {
        let (_, faults) = crate::screens::compile(&project, folder, &source, &screens);
        if faults.is_empty() {
            Ok(())
        } else {
            Err(format!("{faults:?}"))
        }
    };
    compile()?;
    for round in 0..times {
        match case {
            "nothing" => compile()?,
            "save" | "written" | "edit" => {
                let text = if case == "edit" {
                    let words = texts[largest]
                        .match_indices('>')
                        .map(|(at, _)| at + 1)
                        .find(|at| texts[largest][*at..].starts_with(|c: char| c.is_ascii_alphabetic()))
                        .ok_or("a screen with words")?;
                    format!("{}{round} {}", &texts[largest][..words], &texts[largest][words..])
                } else {
                    format!("{}\n// saved {round}\n", texts[largest])
                };
                std::fs::write(folder.join(&screens[largest]), text).map_err(|e| e.to_string())?;
                if case != "written" {
                    compile()?;
                }
            }
            _ => {
                super::forget();
                compile()?;
            }
        }
    }
    if matches!(case, "save" | "written" | "edit") {
        std::fs::write(folder.join(&screens[largest]), &texts[largest]).map_err(|e| e.to_string())?;
    }
    Ok((screens.len(), lines))
}
