use super::*;

fn files() -> Vec<(String, Vec<u8>)> {
    vec![
        ("game.toml".to_owned(), b"scene = \"main.toml\"\nscripts = [\"main.luau\"]\n".repeat(4)),
        ("main.luau".to_owned(), b"function step(dt)\n  state.t = (state.t or 0) + dt\nend\n".repeat(8)),
        ("art/hero.png".to_owned(), vec![0x89, b'P', b'N', b'G', 0xff, 0x00, 0x80, 3, 1, 4]),
        ("empty.toml".to_owned(), Vec::new()),
    ]
}

#[test]
fn a_pack_gives_back_every_file_byte_for_byte_and_names_them_with_their_sizes() {
    let files = files();
    let pack = Pack::from_bytes("game.pack", write(&files)).unwrap();
    for (name, bytes) in &files {
        assert_eq!(&pack.read(name).unwrap(), bytes, "{name}");
    }
    let listed: Vec<(&str, u64)> = pack.list().collect();
    let wanted: Vec<(&str, u64)> =
        files.iter().map(|(name, bytes)| (name.as_str(), bytes.len() as u64)).collect();
    assert_eq!(listed, wanted);
    let missing = pack.read("other.luau").unwrap_err();
    assert_eq!(missing, PackError::Missing { pack: "game.pack".into(), name: "other.luau".into() });
}

#[test]
fn text_is_not_read_by_opening_the_pack_and_the_same_files_make_the_same_bytes() {
    let packed = write(&files());
    assert_eq!(packed, write(&files()), "the same bytes on every machine");
    let text = String::from_utf8_lossy(&packed);
    assert!(!text.contains("scripts") && !text.contains("function step"), "{text}");
}

#[test]
fn one_byte_changed_anywhere_cut_or_added_is_refused_with_e0803() {
    let packed = write(&files());
    for at in 0..packed.len() {
        let mut changed = packed.clone();
        changed[at] ^= 0x20;
        let said = Pack::from_bytes("game/game.pack", changed).unwrap_err().to_string();
        assert!(said.starts_with("E0803: game/game.pack "), "byte {at}: {said}");
        assert!(said.contains("frost export"), "byte {at}: {said}");
    }
    let cut = Pack::from_bytes("game.pack", packed[..packed.len() - 1].to_vec()).unwrap_err();
    assert!(cut.to_string().contains("cut short"), "{cut}");
    let mut longer = packed.clone();
    longer.push(0);
    let added = Pack::from_bytes("game.pack", longer).unwrap_err();
    assert!(added.to_string().contains("bytes after its last file"), "{added}");
    let text = Pack::from_bytes("game.pack", b"scene = \"a.toml\"\n".to_vec()).unwrap_err();
    assert!(text.to_string().contains("not a game pack"), "{text}");
}

#[test]
fn a_pack_in_a_file_is_checked_whole_when_opened_and_each_file_again_when_read() {
    let folder = std::env::temp_dir().join(format!("frost_pack_unit_{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(NAME);
    let packed = write(&files());
    std::fs::write(&path, &packed).unwrap();
    let pack = Pack::open(&path).unwrap();
    assert_eq!(pack.read("main.luau").unwrap(), files()[1].1);
    // Changed while the game runs: the next read of that file is refused.
    let mut changed = packed.clone();
    let last = changed.len() - 1;
    changed[last] ^= 1;
    std::fs::write(&path, &changed).unwrap();
    let said = pack.read("empty.toml").map(|_| ()).and_then(|()| pack.read("art/hero.png").map(|_| ()));
    assert!(said.unwrap_err().to_string().contains("art/hero.png was changed"));
    let opened = Pack::open(&path).unwrap_err().to_string();
    assert!(opened.starts_with(&format!("E0803: {}", path.to_string_lossy().replace('\\', "/"))), "{opened}");
    std::fs::remove_dir_all(&folder).unwrap();
}
