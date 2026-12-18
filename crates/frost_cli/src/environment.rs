//! The environment variables every verb reads before it starts: each one's reader, and
//! [`read`], which `main` calls once. A value out of range is an error that ends `frost`
//! with status 2 before any command runs; their lines in `frost help --all` are at its end.

/// Reads every variable this module knows, in order, and stops at the first that is wrong.
pub(crate) fn read() -> Result<(), String> {
    profile_frames();
    physics_workers()?;
    script_threads()
}

/// `FROST_PROFILE_FRAMES`: how many frames the profiler keeps on this thread, where frost's
/// frames end. Anything but a whole number is left alone.
fn profile_frames() {
    if let Some(frames) = std::env::var("FROST_PROFILE_FRAMES").ok().and_then(|text| text.trim().parse().ok())
    {
        frost_profile::set_kept(frames);
    }
}

/// `FROST_PHYSICS_WORKERS`: how many threads each game's physics steps on, 1 to 16, for
/// every verb that plays a game. Left out: 1. An exported player never reads it.
fn physics_workers() -> Result<(), String> {
    let Ok(text) = std::env::var("FROST_PHYSICS_WORKERS") else { return Ok(()) };
    match text.trim().parse::<usize>() {
        Ok(count @ 1..=16) => {
            frost_physics::set_workers(count);
            Ok(())
        }
        _ => Err(format!(
            "E0524: FROST_PHYSICS_WORKERS is \"{text}\", and must be a whole number from 1 to 16: how many threads each game's physics steps on (1, the default, is one thread; the results are the same on any number)."
        )),
    }
}

/// `FROST_SCRIPT_THREADS`: how many threads a C# script's `Parallel` loops and Fusion's
/// machine code's chunks of rows run on, 1 to 8, for every verb that plays a game. Left out:
/// the machine's cores, at most 8. The results are the same bits on any number
/// (docs/fusion-native.md, "Threads").
fn script_threads() -> Result<(), String> {
    let Ok(text) = std::env::var("FROST_SCRIPT_THREADS") else { return Ok(()) };
    match text.trim().parse::<usize>() {
        #[cfg(feature = "csharp")]
        Ok(count @ 1..=frost_script::MOST_SCRIPT_THREADS) => {
            frost_script::script_threads(count);
            Ok(())
        }
        #[cfg(not(feature = "csharp"))]
        Ok(1..=8) => Ok(()),
        _ => Err(format!(
            "E0582: FROST_SCRIPT_THREADS is \"{text}\", and must be a whole number from 1 to 8: how many threads a C# script's `Parallel` loops and Fusion's chunks of rows run on (left out, the machine's cores; the results are the same on any number)."
        )),
    }
}
