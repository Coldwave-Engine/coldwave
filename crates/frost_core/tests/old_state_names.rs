//! A moment kept by an engine from before the rename, whose own state was under its old
//! names, is read under today's: the focus (`frost_ui`) and streaming (`frost_stream`).
use frost_core::bytes::{Reader, Writer};
use frost_core::{Data, DataKey, World};

#[test]
fn a_moment_with_the_engines_state_under_its_old_names_is_read_under_todays() {
    let old = |rest: &str| format!("{}{rest}", ["v", "en_"].concat());
    let kept = Data::Table(vec![(DataKey::Number(0.0), Data::Number(7.0))]);
    let mut world = World::new();
    world.set_state(&old("ui"), kept.clone());
    world.set_state(&old("stream"), kept.clone());
    world.set_state("main.luau", kept.clone());
    let mut bytes = Writer::new();
    world.write_into(&mut bytes);
    let bytes = bytes.into_bytes();
    let read = World::read_from(&mut Reader::new(&bytes), &world).unwrap();
    assert_eq!(read.state("frost_ui"), Some(&kept));
    assert_eq!(read.state("frost_stream"), Some(&kept));
    assert_eq!(read.state("main.luau"), Some(&kept), "a script's own state keeps its name");
    assert_eq!((read.state(&old("ui")), read.state(&old("stream"))), (None, None));
    // A name only like them is a script's, and is left as it is.
    let mut other = World::new();
    other.set_state(&old("uix"), kept.clone());
    let mut bytes = Writer::new();
    other.write_into(&mut bytes);
    let read = World::read_from(&mut Reader::new(&bytes.into_bytes()), &other).unwrap();
    assert_eq!(read.state(&old("uix")), Some(&kept));
}
