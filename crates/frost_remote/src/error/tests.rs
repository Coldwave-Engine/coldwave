use super::*;

#[test]
fn every_error_of_this_crate_starts_with_its_own_code_and_has_one_json_rpc_number() {
    let text = |name: &str| name.to_owned();
    let errors = [
        (RemoteError::Read { path: "a.toml".into(), reason: text("gone") }, "E0401", 1),
        (RemoteError::Parent { path: "a.toml".into(), problem: text("loop") }, "E0455", 1),
        (
            RemoteError::Vehicle { code: "E0459", at: Some(("a.toml".into(), Some(3))), problem: text("2D") },
            "E0459",
            1,
        ),
        (RemoteError::Vehicle { code: "E0460", at: None, problem: text("a mover") }, "E0460", 1),
        (RemoteError::Vehicle { code: "E0461", at: None, problem: text("no collider") }, "E0461", 1),
        (RemoteError::Vehicle { code: "E0462", at: None, problem: text("no wheel") }, "E0462", 1),
        #[cfg(feature = "protocol")]
        (
            RemoteError::Playtest {
                code: "E0613",
                path: "g.toml".into(),
                line: Some(3),
                problem: text("won."),
            },
            "E0613",
            1,
        ),
        #[cfg(feature = "protocol")]
        (
            RemoteError::Playtest { code: "E0614", path: "p.luau".into(), line: None, problem: text("nil.") },
            "E0614",
            1,
        ),
        #[cfg(feature = "protocol")]
        (
            RemoteError::PageFile {
                code: "E0616",
                path: "g.toml".into(),
                line: Some(3),
                problem: text("no."),
            },
            "E0616",
            1,
        ),
        (RemoteError::Listen { port: 80, reason: text("denied") }, "E0406", 1),
        (RemoteError::NoScripts { script: text("a.luau") }, "E0407", 1),
        (RemoteError::NoCsharp { script: text("a.cs"), export: false }, "E0482", 1),
        (RemoteError::NoSound { sound: text("a.wav"), loaded: vec![] }, "E0421", 1),
        (RemoteError::NoAudio { sound: text("a.wav") }, "E0422", 1),
        (RemoteError::NoScene { scene: text("a.toml"), loaded: vec![] }, "E0423", 1),
        (RemoteError::Nested { path: "a.toml".into(), by: "b.toml".into() }, "E0426", 1),
        (RemoteError::NotJson { reason: text("eof") }, "E0410", -32700),
        (RemoteError::Token, "E0424", 1),
        (RemoteError::HandToken, "E0458", 1),
        (RemoteError::TooLong { limit: 8 }, "E0425", -32600),
        (RemoteError::NotARequest { problem: text("no method") }, "E0411", -32600),
        (RemoteError::UnknownCommand { name: text("a.b") }, "E0412", -32601),
        (RemoteError::BadParams { command: text("a.b"), problem: text("no") }, "E0413", -32602),
        (RemoteError::Add { problem: text("taken.") }, "E0446", 1),
        (RemoteError::Remove { problem: text("changed.") }, "E0446", 1),
        (RemoteError::Rename { code: "E0463", problem: text("taken.") }, "E0463", 1),
        (RemoteError::Rename { code: "E0470", problem: text("changed.") }, "E0470", 1),
        (RemoteError::Save { problem: text("too big.") }, "E0450", 1),
        (RemoteError::Unread { slot: text("a"), place: text("saves"), problem: text("bad.") }, "E0451", 1),
        (RemoteError::UnknownEntity { entity: text("e9.9"), scene: text("a.toml"), step: 3 }, "E0414", 1),
        (RemoteError::BlameOff, "E0432", 1),
        (RemoteError::UnknownName { what: "script", name: text("a"), known: vec![] }, "E0415", 1),
        (
            RemoteError::WrongValue { field: text("A.b"), expected: "a number", found: text("a string") },
            "E0416",
            1,
        ),
        (RemoteError::NotAllowed { command: text("a.b"), needs: Trust::Write }, "E0417", 1),
        (RemoteError::Version { requested: text("1"), supported: vec![text("2")] }, "E0418", -32022),
        (RemoteError::Internal { reason: text("boom") }, "E0419", -32603),
        #[cfg(feature = "debug")]
        (RemoteError::NoDebugger { command: "debug.pause" }, "E0440", 1),
        #[cfg(feature = "debug")]
        (RemoteError::Stopped { what: "game.step", file: text("a.luau"), line: 3 }, "E0441", 1),
        #[cfg(feature = "debug")]
        (RemoteError::NotStopped { command: "debug.stack" }, "E0442", 1),
        #[cfg(feature = "debug")]
        (RemoteError::NoSuch { what: "frame", asked: 9, hint: text("It has 2.") }, "E0443", 1),
        #[cfg(feature = "debug")]
        (RemoteError::Unnamed { error: text("E0302: nil") }, "E0444", 1),
        (RemoteError::NoSnapshot { id: 7, kept: 0 }, "E0433", 1),
        (RemoteError::SnapshotsFull { kept: (1, 1), bytes: (9, 8) }, "E0434", 1),
        (RemoteError::Tuning { name: text("jump"), value: 9.0, range: text("from 1 to 2") }, "E0435", 1),
        #[cfg(feature = "protocol")]
        (RemoteError::Planning { command: text("game.step"), tried: vec![] }, "E0447", 1),
        #[cfg(feature = "protocol")]
        (RemoteError::ModeHeld { asked: text("session.mode") }, "E0448", 1),
    ];
    for (error, code, number) in errors {
        assert_eq!((error.code(), error.rpc_code()), (code, number));
        assert!(error.to_string().starts_with(&format!("{code}: ")), "{error}");
    }
    let none = RemoteError::UnknownName { what: "script", name: text("a"), known: vec![] };
    assert!(none.to_string().ends_with("It has: none."));
}

#[test]
fn a_file_is_reported_by_its_path_from_the_project_s_folder_with_slashes() {
    let text = |text: &str| text.to_owned();
    // Joined the way the loader joins them, so on Windows these hold backslashes.
    let folder = Path::new("work").join("game");
    let picture = folder.join("art").join("tiles.png");
    let unread = RemoteError::Read { path: picture, reason: text("gone") };
    assert_eq!(unread.file_in(&folder), Some(text("art/tiles.png")));
    assert!(unread.to_string().starts_with("E0401: cannot read work/game/art/tiles.png (gone)"), "{unread}");
    // A file that is not under the folder keeps its path, and no file is no name.
    assert_eq!(unread.file_in(Path::new("other")), Some(text("work/game/art/tiles.png")));
    assert_eq!(RemoteError::Internal { reason: text("boom") }.file_in(&folder), None);
    // A sound the project names is already named from its folder, even when that name
    // starts the way the folder does.
    let named = RemoteError::NoAudio { sound: text("work/game/hit.wav") };
    assert_eq!(named.file_in(&folder), Some(text("work/game/hit.wav")));
}

#[test]
fn errors_from_lower_crates_keep_their_code_and_carry_their_file_and_line() {
    let project = RemoteError::Project {
        path: "g.toml".into(),
        error: ProjectError::NoSteps { path: text_path(), line: Some(4) },
    };
    assert!(project.to_string().starts_with("g.toml: E0405 line 4: "), "{project}");
    assert_eq!(
        (project.code(), project.file(), project.line()),
        ("E0405", Some(Path::new("g.toml")), Some(4))
    );

    let world = RemoteError::World(WorldError::DeadEntity);
    assert_eq!((world.code(), world.file(), world.line(), world.rpc_code()), ("E0002", None, None, 1));
    #[cfg(feature = "script")]
    {
        let script = RemoteError::Script(ScriptError::NotLoaded { script: "a.luau".into() });
        assert_eq!((script.code(), script.file()), ("E0304", Some(Path::new("a.luau"))));
    }
    let key = RemoteError::Key {
        path: "g.toml".into(),
        line: Some(7),
        error: PlatformError::UnknownKey { name: "Spacebar".into() },
    };
    assert!(key.to_string().starts_with("g.toml line 7: E0602: \"Spacebar\" is not a key name."), "{key}");
    assert_eq!((key.code(), key.file(), key.line()), ("E0602", Some(Path::new("g.toml")), Some(7)));
    let gfx = RemoteError::Gfx(GfxError::BadSize { width: 0, height: 0, max: 1 });
    assert!(gfx.to_string().starts_with("E0203: "));
}

fn text_path() -> String {
    "input.recording[0]".to_owned()
}
