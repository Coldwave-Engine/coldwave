//! Static fields that hold objects which hold one another as deep as a game goes
//! (`tests/fusion/linked`): 5,000 nodes and more in a list, nodes two fields share, a ring, a
//! tree both deep and wide, and depth through every kind of thing that can hold an object.
//! What writes them down, what puts them back and what collects them never calls itself, so
//! how deep they go is bound by nothing.
use super::{bytes_of, exported_natively, tool};
use crate::Session;
use std::{fs, path::Path};

/// The game under .NET and as an export's machine code: the same bytes after every step, and
/// again from each snapshot put back.
#[test]
fn objects_that_hold_one_another_thousands_deep_are_kept_and_put_back_as_under_dotnet() {
    use frost_script::fusion_machine::{Machine, Target};
    const STEPS: usize = 40;
    if !tool("dotnet") {
        return;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipping objects held thousands deep: {why}"),
    };
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fusion/linked/game.toml");
    let mut dotnet = Session::load(&game).unwrap();
    let module = dotnet.fusion().unwrap();
    let exported = exported_natively(&game, &module, &machine);
    let mut native = Session::load(&exported).unwrap();
    let (mut went, mut moments) = (vec![dotnet.checksum()], Vec::new());
    for step in 1..=STEPS {
        dotnet.step_recorded().unwrap();
        native.step_recorded().unwrap_or_else(|error| panic!("step {step}: {error}"));
        assert_eq!(bytes_of(dotnet.world()), bytes_of(native.world()), "every byte after step {step}");
        went.push(dotnet.checksum());
        assert_eq!(native.checksum(), went[step], "the world after step {step}");
        if [1, 9, 25].contains(&step) {
            moments.push((step, dotnet.snapshot().unwrap().0, native.snapshot().unwrap().0));
        }
    }
    for (from, kept_dotnet, kept_native) in moments.into_iter().rev() {
        dotnet.restore(kept_dotnet).unwrap();
        native.restore(kept_native).unwrap();
        for (step, went) in went.iter().enumerate().skip(from + 1) {
            dotnet.step_recorded().unwrap();
            native.step_recorded().unwrap();
            assert_eq!(dotnet.checksum(), *went, ".NET at step {step}, put back to {from}");
            assert_eq!(native.checksum(), *went, "machine code at step {step}, put back to {from}");
        }
    }
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
}
