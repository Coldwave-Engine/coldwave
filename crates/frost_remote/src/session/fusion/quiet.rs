//! The static fields written down without a walk (`frost_script`'s `fusion_host.rs`,
//! `Module::statics`): while a script's steps leave the statics area and the persistent heap
//! as they were but for the library's counters, what the world keeps is the last run with the
//! counters written in. Every path that changes what the world keeps without the module
//! writing it is held to .NET here: the first steps after a load, a step that throws, the
//! collector, a snapshot put back and a seek. .NET hands such steps over without a walk too
//! (`frost_script`'s `dotnet/Fusion.Kept.cs`, `Keep`), so the two routes' skips are held to
//! each other. Debug builds run the checking mode (every step walked all the same, and what is
//! read later held to it), so a run that is not what the walk gives stops the step.
use super::{bytes_of, exported_natively, tool};
use crate::Session;
use std::{fs, path::Path};

/// How many steps were handed over without a walk since the last time asked, on this
/// thread: by the machine code (`frost_script`'s `fusion_host::QUIET`), and by .NET's
/// generated code (`csharp/statics.rs`, `HANDED`).
pub(super) fn quiet() -> (u64, u64) {
    let frame = frost_profile::take();
    let counted = |name: &str| {
        frame.counters.iter().filter(|counter| counter.name == name).map(|counter| counter.value).sum()
    };
    (counted("fusion.quiet"), counted("csharp.kept.quiet"))
}

/// Both routes `steps` further, the same bytes after each, a step that throws on both.
fn along(dotnet: &mut Session, native: &mut Session, steps: u32, what: &str) {
    for _ in 0..steps {
        let (ours, theirs) = (dotnet.step_recorded(), native.step_recorded());
        assert_eq!(ours.is_err(), theirs.is_err(), "{what}: {ours:?} {theirs:?}");
        assert_eq!(bytes_of(dotnet.world()), bytes_of(native.world()), "{what}: every byte");
    }
}

#[test]
fn a_step_handed_over_without_a_walk_is_dotnet_s_on_every_path_that_puts_the_world_back() {
    use frost_script::fusion_machine::{Machine, Target};
    if !tool("dotnet") {
        return;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipping the quiet hand-over: {why}"),
    };
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fusion/asleep/game.toml");
    let mut dotnet = Session::load(&game).unwrap();
    let module = dotnet.fusion_mixed().unwrap();
    let exported = exported_natively(&game, &module, &machine);
    let mut native = Session::load(&exported).unwrap();
    quiet();
    // The first steps after a load, sevens, lists made anew and collected, a step that throws.
    along(&mut dotnet, &mut native, 40, "from the load");
    let (ours, theirs) = (dotnet.snapshot().unwrap().0, native.snapshot().unwrap().0);
    along(&mut dotnet, &mut native, 60, "after step 40");
    let (played, net) = quiet();
    assert!(played > 60, "most steps change only the counters: {played} of 100 were quiet");
    assert!(net > 60, "under .NET too: {net} of 100 were quiet");
    // Put back by a snapshot, and by a seek: the next steps are handed over from the run put back.
    dotnet.restore(ours).unwrap();
    native.restore(theirs).unwrap();
    along(&mut dotnet, &mut native, 50, "put back to step 40");
    let (played, net) = quiet();
    assert!(played > 30 && net > 30, "quiet again after the snapshot was put back: {played} and {net}");
    dotnet.seek(10).unwrap();
    native.seek(10).unwrap();
    along(&mut dotnet, &mut native, 50, "sought back to step 10");
    let (played, net) = quiet();
    assert!(played > 30 && net > 30, "quiet again after the seek: {played} and {net}");
    // A game loaded again: its first step hands over whole.
    let mut again = Session::load(&exported).unwrap();
    let mut fresh = Session::load(&game).unwrap();
    along(&mut fresh, &mut again, 12, "loaded again");
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
}

/// A world moved away while what its scripts keep is still owed to it (a peer of a net session
/// sets its own aside for the host's) has what it had when it was moved, though the module has
/// played on from another world since.
#[test]
fn a_world_set_aside_keeps_what_it_was_owed_while_the_module_plays_another() {
    use frost_script::fusion_machine::{Machine, Target};
    if !tool("dotnet") {
        return;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipping the world set aside: {why}"),
    };
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fusion/asleep/game.toml");
    let mut dotnet = Session::load(&game).unwrap();
    let module = dotnet.fusion_mixed().unwrap();
    let exported = exported_natively(&game, &module, &machine);
    let mut native = Session::load(&exported).unwrap();
    along(&mut dotnet, &mut native, 20, "from the load");
    let earlier = native.world().clone();
    // Nothing reads the machine code's world in these steps, nor before it is set aside.
    for _ in 0..5 {
        dotnet.step_recorded().unwrap();
        native.step_recorded().unwrap();
    }
    let aside = std::mem::replace(native.world_mut(), earlier);
    for _ in 0..5 {
        native.step_recorded().unwrap();
    }
    assert_eq!(bytes_of(&aside), bytes_of(dotnet.world()), "every byte of the world set aside");
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
}
