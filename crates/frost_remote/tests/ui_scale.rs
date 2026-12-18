//! Design units stay the same when the project's pixel height doubles.
use frost_remote::Session;
use std::path::Path;

#[test]
fn device_labels_survive_recording_and_saved_moments() {
    let files = || {
        [
        ("game.toml".to_owned(), "scene = \"scene.toml\"\nscripts = [\"main.luau\"]\n[input]\nactions = ['attack']\n[input.keys]\nattack = ['Space', 'PadA']\n".to_owned()),
        ("scene.toml".to_owned(), String::new()),
        ("main.luau".to_owned(), "function step(dt) state.label = table.concat(input.keys('attack'), ',') end".to_owned()),
    ]
    };
    let mut game = Session::from_files(Path::new("game.toml"), files()).unwrap();
    game.step().unwrap();
    let keyboard = game.checksum();
    game.set_input_device(frost_core::PlayerId(0), true);
    game.step().unwrap();
    let pad = game.checksum();
    assert_ne!(pad, keyboard);
    let kept = game.moment();
    game.set_input_device(frost_core::PlayerId(0), false);
    game.step().unwrap();
    let recording = game.recording();
    assert!(recording.contains("device = \"pad\""), "{recording}");
    let mut replay = Session::from_files(Path::new("game.toml"), files()).unwrap();
    replay.play_recording(Path::new("input.toml"), &recording).unwrap();
    replay.step_recorded().unwrap();
    assert_eq!(replay.checksum(), keyboard);
    replay.step_recorded().unwrap();
    assert_eq!(replay.checksum(), pad);
    replay.step_recorded().unwrap();
    assert_eq!(replay.checksum(), game.checksum());
    game.put_moment(&kept).unwrap();
    game.step().unwrap();
    assert_eq!(game.checksum(), pad, "restoring retains the held device hint");
}

#[test]
fn scripts_query_keys_bound_to_an_action() {
    let mut game = Session::from_files(Path::new("game.toml"), [
        ("game.toml".to_owned(), "scene = \"scene.toml\"\nscripts = [\"main.luau\"]\n[input]\nactions = ['attack']\n[input.keys]\nattack = 'Space'\n".to_owned()),
        ("scene.toml".to_owned(), String::new()),
        ("main.luau".to_owned(), "function step(dt) local keys = input.keys('attack') assert(#keys == 1 and keys[1] == 'Space') end".to_owned()),
    ]).unwrap();
    game.step_recorded().unwrap();
}

#[test]
fn ellipsis_is_a_text_width_option() {
    Session::from_files(Path::new("game.toml"), [
        ("game.toml".to_owned(), "scene = \"scene.toml\"\n".to_owned()),
        ("scene.toml".to_owned(), "[label]\nTransform = {}\nText = { text = 'a long label' }\nWrap = { w = 40, ellipsis = true }\n".to_owned()),
    ]).unwrap();
}

#[test]
fn scripts_measure_text_in_design_units() {
    let mut game = Session::from_files(
        Path::new("game.toml"),
        [
            ("game.toml".to_owned(), "scene = \"scene.toml\"\nscripts = [\"main.luau\"]\n".to_owned()),
            ("scene.toml".to_owned(), String::new()),
            (
                "main.luau".to_owned(),
                "function step(dt) local w, h = ui.measure('AB') assert(w == 11 and h == 8) end".to_owned(),
            ),
        ],
    )
    .unwrap();
    game.step_recorded().unwrap();
}

#[test]
fn fitted_interface_uses_the_same_design_layout_at_both_resolutions() {
    let scene = "[panel]\nTransform = {}\nScreen = {}\nNode = { w = 100, h = 40 }\nAnchor = { x = 1, y = 1, dx = -20, dy = -20 }\nRect = {}\n";
    let mut sums = Vec::new();
    for (w, h) in [(1280, 720), (2560, 1440)] {
        let project = format!("scene = \"scene.toml\"\n[window]\nsize = [{w}, {h}]\n[ui]\nfit = 720\n");
        let game = Session::from_files(
            Path::new("game.toml"),
            [("game.toml".to_owned(), project), ("scene.toml".to_owned(), scene.to_owned())],
        )
        .unwrap();
        sums.push(game.checksum());
    }
    assert_eq!(sums[0], sums[1], "layout is in design units at either pixel size");
}

#[test]
fn project_check_refuses_an_undrawable_graph_with_the_pass_name() {
    let error = Session::from_files(Path::new("game.toml"), [
        ("game.toml".into(), "space = '3d'\nscene = 'scene.toml'\n[render]\ntargets = { depth = {format = 'depth', size = 'frame/2'} }\npasses = [{name = 'world', draw = 'meshes', depth = 'depth'}]\n".into()),
        ("scene.toml".into(), String::new()),
    ]).err().expect("attachments must match").to_string();
    assert!(error.contains("world") && error.contains("same size"), "{error}");
}

#[test]
fn pointer_hits_the_same_design_box_at_both_resolutions() {
    for (w, h) in [(1280, 720), (2560, 1440)] {
        let project = format!("scene = 'scene.toml'\nscripts = ['main.luau']\n[window]\nsize = [{w}, {h}]\n[ui]\nfit = 720\npress = 'click'\n[input]\nactions = ['x', 'y', 'click']\npointer = {{x = 'x', y = 'y'}}\n");
        let mut game = Session::from_files(Path::new("game.toml"), [
            ("game.toml".into(), project),
            ("scene.toml".into(), "[button]\nTransform = {}\nScreen = {}\nNode = {w = 100, h = 40}\nAnchor = {x = 0.75}\nRect = {}\nButton = {event = 'choose'}\n".into()),
            ("main.luau".into(), "function step(dt) state.n = (state.n or 0) + 1; state.clicks = (state.clicks or 0) + #events('choose'); if state.n == 3 then assert(state.clicks == 1) end end".into()),
        ]).unwrap();
        game.set_input(frost_core::PlayerId(0), game.action("x").unwrap(), 0.5);
        let click = game.action("click").unwrap();
        for pressed in [0.0, 1.0, 0.0] {
            game.set_input(frost_core::PlayerId(0), click, pressed);
            game.step().unwrap();
        }
    }
}
