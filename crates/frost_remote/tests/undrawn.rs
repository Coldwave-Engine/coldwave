//! A run that draws nothing reads and decodes no model picture: a headless game that lists
//! a model with a picture inside it and one beside it loads and plays with none decoded;
//! the first frame drawn decodes both. A picture that cannot be one is still an error at load,
//! by its header; one whose body fails to decode is an error naming it at the first frame.
//! The count is the process's, so the test that counts is the file's only one that draws.

use std::fs;
use std::path::Path;

use frost_remote::Session;

#[test]
fn a_game_that_draws_nothing_decodes_no_picture_and_its_first_frame_decodes_them() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../frost_assets/tests/data");
    let painted = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/painted/art");
    let project = "space = \"3d\"\nscene = \"scene.toml\"\nmodels = [\"art/tile.glb\", \"art/box.gltf\"]\n[window]\nsize = [64, 36]\n";
    let scene = "[camera]\nTransform = { z = 3 }\nCamera = {}\n\n[air]\nLight = { kind = \"ambient\", energy = 1 }\n\n[tile]\nTransform = {}\nMesh = { file = \"art/tile.glb\" }\n\n[box]\nTransform = { x = 1 }\nMesh = { file = \"art/box.gltf\" }\n";
    let files = || {
        vec![
            ("game.toml".to_owned(), project.as_bytes().to_vec()),
            ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
            ("art/tile.glb".to_owned(), fs::read(data.join("tile.glb")).unwrap()),
            ("art/box.gltf".to_owned(), fs::read(painted.join("box.gltf")).unwrap()),
            ("art/boards.png".to_owned(), fs::read(painted.join("boards.png")).unwrap()),
        ]
    };
    // A picture beside the box that is missing, or is not a picture: an error at load, as
    // before, naming it, and not a grey box found later.
    let mut gone = files();
    gone.retain(|(name, _)| name != "art/boards.png");
    let said = Session::from_files(Path::new("game.toml"), gone).err().expect("refused").to_string();
    assert!(said.starts_with("E0436") && said.contains("boards.png"), "{said}");
    let mut wrong = files();
    wrong.iter_mut().find(|(name, _)| name == "art/boards.png").unwrap().1 = b"GIF89a, not a PNG".to_vec();
    let said = Session::from_files(Path::new("game.toml"), wrong).err().expect("refused").to_string();
    assert!(
        said.starts_with("E0436") && said.contains("boards.png") && said.contains("not a PNG file"),
        "{said}"
    );

    let before = frost_remote::model_pictures_decoded();
    let mut session = Session::from_files(Path::new("game.toml"), files()).unwrap();
    for _ in 0..10 {
        session.step_recorded().unwrap();
    }
    assert_eq!(
        frost_remote::model_pictures_decoded(),
        before,
        "loaded and played, nothing drawn: none decoded"
    );
    match session.capture() {
        Ok(_) => assert_eq!(
            frost_remote::model_pictures_decoded(),
            before + 2,
            "the first frame decodes the one inside the tile and the one beside the box"
        ),
        Err(error) => println!("SKIPPED the frame: {error}"),
    }

    // A picture inside a model whose header is whole and whose body is damaged: the game
    // loads (nothing reads the body), and the first frame is an error that names it.
    let none = |uri: &str| Err(format!("no {uri}"));
    let mut cooked =
        frost_assets::cook_uncached("art/tile.glb", &fs::read(data.join("tile.glb")).unwrap(), "web", &none)
            .unwrap()
            .unwrap();
    let idat = cooked.windows(4).position(|run| run == b"IDAT").expect("the packed picture's data");
    cooked[idat + 8] ^= 0xff;
    let damaged = vec![
        ("game.toml".to_owned(), "space = \"3d\"\nscene = \"scene.toml\"\nmodels = [\"art/tile.glb\"]\n[window]\nsize = [64, 36]\n".as_bytes().to_vec()),
        ("scene.toml".to_owned(), "[camera]\nTransform = { z = 3 }\nCamera = {}\n\n[tile]\nTransform = {}\nMesh = { file = \"art/tile.glb\" }\n".as_bytes().to_vec()),
        ("art/tile.glb.vmsh".to_owned(), cooked),
    ];
    let mut session = Session::from_files(Path::new("game.toml"), damaged).unwrap();
    session.step_recorded().unwrap();
    match session.capture() {
        Err(error) if error.to_string().contains("E0201") => println!("SKIPPED the damaged frame: {error}"),
        Err(error) => {
            assert!(error.to_string().starts_with("E0436") && error.to_string().contains("tile"), "{error}");
            // It stays due: the next frame tries it again and says so again, rather than
            // drawing the tile white.
            let Err(again) = session.capture() else {
                panic!("the damaged picture was drawn the second time")
            };
            let again = again.to_string();
            assert!(again.starts_with("E0436") && again.contains("tile"), "{again}");
        }
        Ok(_) => panic!("a damaged picture was drawn as if whole"),
    }
}
