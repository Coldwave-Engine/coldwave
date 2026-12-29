//! What the world is owed of a script's static fields (`frost_script`'s `fusion_host/owed.rs`)
//! when a step does not go well: a change refused once the step is over, and static fields
//! that cannot be written down.
//!
//! A build with debug assertions walks the static fields at every step's end to check them, so
//! nothing there is ever first written down later, as a game that ships has it. Each test here
//! plays so, and then once more in a process of its own with that walk off ([`unwalked`]).
use super::{bytes_of, exported_natively, tool};
use crate::Session;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

/// The variable that turns the walk at each step's end on and off.
const WALK: &str = "FROST_FUSION_CHECK_KEPT";

fn walked() -> bool {
    std::env::var_os(WALK).is_none_or(|on| on != "0")
}

/// Runs the test of this name again with no walk at the steps' end.
fn unwalked(name: &str) {
    if !walked() {
        return;
    }
    let test = format!("session::fusion::refused::{name}");
    let ran = Command::new(std::env::current_exe().unwrap())
        .args([test.as_str(), "--exact"])
        .env(WALK, "0")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout).into_owned() + &String::from_utf8_lossy(&ran.stderr);
    assert!(ran.status.success() && said.contains("1 passed"), "with no walk at the steps' end:\n{said}");
}

/// The game of `tests/fusion/NAME`, and a copy of it as an export for this machine leaves it.
fn games(name: &str) -> Option<[PathBuf; 2]> {
    use frost_script::fusion_machine::{Machine, Target};
    if !tool("dotnet") {
        return None;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => {
            eprintln!("skipping what the world is owed: {why}");
            return None;
        }
    };
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fusion/{name}/game.toml"));
    let module = Session::load(&game).unwrap().fusion_mixed().unwrap();
    let exported = exported_natively(&game, &module, &machine);
    Some([game, exported])
}

/// One step, and what stopped it: the line and the sentence.
fn step(session: &mut Session) -> Option<(Option<usize>, String)> {
    session.step_recorded().err().map(|error| (error.line(), error.to_string()))
}

/// Everything the world has, and the number two players hold their games to each other by.
fn whole(session: &Session) -> (String, u64) {
    (bytes_of(session.world()), session.checksum())
}

/// A step that ran to its end and then had a change refused leaves the static fields as they
/// were before it, as under .NET: whether what they hold is read after every step, first after
/// the refused step, or only later, every byte of the world and its checksum are .NET's.
#[test]
fn a_change_refused_once_the_step_is_over_leaves_dotnet_s_static_fields_read_or_not() {
    const STEPS: usize = 40;
    let Some([game, exported]) = games("refused") else { return };
    let refused = |at: usize| at.is_multiple_of(5) || at.is_multiple_of(7);
    let mut dotnet = Session::load(&game).unwrap();
    // The world before the first step, and after each.
    let mut went = vec![whole(&dotnet)];
    let mut stops = vec![None];
    for at in 1..=STEPS {
        stops.push(step(&mut dotnet));
        assert_eq!(stops[at].is_some(), refused(at), "step {at} under .NET: {:?}", stops[at]);
        went.push(whole(&dotnet));
    }
    let said = &stops[5].as_ref().unwrap().1;
    assert!(said.contains("the thing has no `Mote`"), "refused once the thing was made: {said}");
    // Read after every step.
    let mut read = Session::load(&exported).unwrap();
    assert_eq!(whole(&read), went[0], "before the first step");
    for at in 1..=STEPS {
        assert_eq!(step(&mut read), stops[at], "step {at}: the line and the sentence");
        assert_eq!(whole(&read), went[at], "read after every step, step {at}");
    }
    // Read first after `first` steps: a refused one, the one after it, the second refused in a
    // row, the one after that, a refused one that took from the heap, and the last.
    for first in [5, 6, 7, 8, 15, 16, 20, STEPS] {
        let mut unread = Session::load(&exported).unwrap();
        frost_profile::take();
        for (at, stop) in stops.iter().enumerate().take(first + 1).skip(1) {
            assert_eq!(step(&mut unread), *stop, "unread, step {at}: the line and the sentence");
        }
        let walks = frost_profile::take().spans.into_iter().find(|span| span.name == "fusion.saves");
        let walks = walks.map_or(0, |span| span.count as usize);
        assert!(walked() || walks < first, "{walks} walks in {first} steps nobody read after");
        assert_eq!(whole(&unread), went[first], "first read after step {first}");
        for (at, went) in went.iter().enumerate().skip(first + 1) {
            step(&mut unread);
            assert_eq!(whole(&unread), *went, "read from step {first} on, step {at}");
        }
    }
    // Put back to a refused step, and to the one before it, from further on.
    for game in [&game, &exported] {
        for from in [14, 19] {
            let mut again = Session::load(game).unwrap();
            (0..from).for_each(|_| drop(step(&mut again)));
            let moment = again.snapshot().unwrap().0;
            (0..8).for_each(|_| drop(step(&mut again)));
            again.restore(moment).unwrap();
            for (at, went) in went.iter().enumerate().skip(from + 1) {
                step(&mut again);
                assert_eq!(
                    whole(&again),
                    *went,
                    "{}: put back to {from}, step {at}",
                    frost_platform::slashed(game)
                );
            }
        }
    }
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
    unwalked("a_change_refused_once_the_step_is_over_leaves_dotnet_s_static_fields_read_or_not");
}

/// Static fields that cannot be written down stop the game with the step they are of, not the
/// one in which something asked: with the walk at each step's end that is the step itself, and
/// without it the next to play once something read them. Until then the game plays as .NET's.
#[test]
fn static_fields_that_cannot_be_written_down_are_said_with_the_step_that_left_them() {
    let Some([game, exported]) = games("chained") else { return };
    // What is held here is the words of the refusal, not a size or a depth: memory is the only
    // limit, 4 GiB. The room starts at twice the heap (measured: 8,388,672 bytes; 120 links fit
    // 8,448 of them); the 1,200,000 of `bool`, a byte each in the heap, are 9,600,000 written down.
    frost_script::most_room(Some(8 << 20));
    let (mut dotnet, mut native) = (Session::load(&game).unwrap(), Session::load(&exported).unwrap());
    let motes = |session: &Session| {
        let world = session.world();
        let mote = world.component("Mote").unwrap();
        ["seen", "sum"].map(|field| world.column_f32(mote, field).unwrap().at(0))
    };
    let stopped = |said: Option<(Option<usize>, String)>, by: usize| {
        let (_, said) = said.expect("1,200,000 numbers cannot be written down in 8 MiB");
        assert!(said.contains("chained.cs"), "{said}");
        assert!(said.contains(&format!("as step {by} left them")), "{said}");
        assert!(said.contains("they hold more than there is memory"), "{said}");
    };
    for at in 1..=8 {
        assert_eq!(step(&mut dotnet), None);
        match step(&mut native) {
            // Steps 7 and 8 change nothing: what cannot be written down is still the sixth's.
            said if walked() && at > 4 => stopped(said, at.min(6)),
            said => assert_eq!(said, None, "nothing has read it at step {at}"),
        }
        assert_eq!(motes(&native), motes(&dotnet), "step {at} played");
    }
    if !walked() {
        native.checksum();
        dotnet.step_recorded().unwrap();
        stopped(step(&mut native), 6);
        assert_eq!(motes(&native), motes(&dotnet), "the step that says it has played");
    }
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
    frost_script::most_room(None);
    unwalked("static_fields_that_cannot_be_written_down_are_said_with_the_step_that_left_them");
}
