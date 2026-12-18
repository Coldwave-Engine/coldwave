//! Where a slow start goes, one line a stage: the game's files as they load (its scenes,
//! scripts, pictures and models, each stage said when its last file is in, with the time
//! it took); the player then says when its window opens and, with the game's first
//! picture, how many pipelines the graphics device had built for it since. A phone that
//! takes 40 s to its first picture says in its log which part was the game's and which
//! the device's.

use std::time::Instant;

use frost_remote::Progress;

use super::NAME;

/// Runs `load` (the game loaded from its files) and says each stage as it ends.
pub(crate) fn said<T>(load: impl FnOnce() -> T) -> T {
    let mut since = Instant::now();
    let stage = move |progress: &Progress| {
        if let Some(line) = line(progress, since.elapsed().as_secs_f64()) {
            say!("{NAME}: {line}");
            since = Instant::now();
        }
    };
    frost_remote::watching(stage, load)
}

/// The line for a stage whose last file `progress` is, `seconds` after the one before
/// it ended: `loaded 229 pictures in 3.21 s`. None for a file before its stage's last.
fn line(progress: &Progress, seconds: f64) -> Option<String> {
    if progress.done != progress.total {
        return None;
    }
    let what = match progress.phase {
        "scene" => "scenes",
        phase => phase,
    };
    let what = if progress.total == 1 { what.trim_end_matches('s') } else { what };
    Some(format!("loaded {} {what} in {seconds:.2} s", progress.total))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(phase: &'static str, done: usize, total: usize) -> Progress {
        Progress { phase, done, total, file: "f".into() }
    }

    /// A stage is said once, as its last file is in, in words a person reads.
    #[test]
    fn a_stage_is_said_when_its_last_file_is_in() {
        assert_eq!(line(&at("pictures", 228, 229), 1.0), None);
        assert_eq!(line(&at("pictures", 229, 229), 3.214).unwrap(), "loaded 229 pictures in 3.21 s");
        assert_eq!(line(&at("scene", 3, 3), 0.5).unwrap(), "loaded 3 scenes in 0.50 s");
        assert_eq!(line(&at("scene", 1, 1), 0.5).unwrap(), "loaded 1 scene in 0.50 s");
        assert_eq!(line(&at("models", 1, 1), 0.25).unwrap(), "loaded 1 model in 0.25 s");
    }
}
