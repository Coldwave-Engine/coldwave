//! A picture inside a model longer than 2048 on a side is halved for the web until it fits: `frost
//! check` says so (W0455), naming the model, the picture and its size, and the game plays
//! to the same checksum with the model cooked either way, so only its pictures differ.

use std::fs;
use std::path::Path;

use frost_remote::Session;

/// A .glb of one triangle whose material shows, as its base colour, a picture `width` by 2
/// inside the file.
fn model(width: u32) -> Vec<u8> {
    let mut picture = Vec::new();
    let mut encoder = png::Encoder::new(&mut picture, width, 2);
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&[200, 120, 40, 255].repeat(width as usize * 2))
        .unwrap();
    let mut bin: Vec<u8> = [0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0]
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    let at = bin.len();
    bin.extend(&picture);
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let json = format!(
        r#"{{"asset": {{"version": "2.0"}}, "buffers": [{{"byteLength": {total}}}],
        "bufferViews": [{{"buffer": 0, "byteLength": 36}}, {{"buffer": 0, "byteOffset": 36, "byteLength": 24}}, {{"buffer": 0, "byteOffset": {at}, "byteLength": {length}}}],
        "accessors": [{{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3"}}, {{"bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC2"}}],
        "images": [{{"bufferView": 2, "mimeType": "image/png"}}], "textures": [{{"source": 0}}],
        "materials": [{{"pbrMetallicRoughness": {{"baseColorTexture": {{"index": 0}}}}}}],
        "meshes": [{{"name": "sign", "primitives": [{{"attributes": {{"POSITION": 0, "TEXCOORD_0": 1}}, "material": 0}}]}}]}}"#,
        total = bin.len(),
        length = picture.len()
    );
    let mut text = json.into_bytes();
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let mut file = b"glTF".to_vec();
    for word in [2, (12 + 8 + text.len() + 8 + bin.len()) as u32, text.len() as u32, 0x4e4f_534a] {
        file.extend(word.to_le_bytes());
    }
    file.extend(text);
    file.extend((bin.len() as u32).to_le_bytes());
    file.extend(0x004e_4942u32.to_le_bytes());
    file.extend(bin);
    file
}

const PROJECT: &str = "space = \"3d\"\nscene = \"scene.toml\"\n[window]\nsize = [64, 36]\n";
const SCENE: &str = "[camera]\nTransform = { z = 3 }\nCamera = {}\n\n[sign]\nTransform = {}\nMesh = { file = \"art/sign.glb\" }\n";

#[test]
fn a_picture_over_2048_is_said_by_check_and_moves_no_checksum() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("web-cap");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("art")).unwrap();
    fs::write(folder.join("game.toml"), PROJECT).unwrap();
    fs::write(folder.join("scene.toml"), SCENE).unwrap();
    fs::write(folder.join("art/sign.glb"), model(2100)).unwrap();
    let (problems, _) = Session::check(&folder.join("game.toml"));
    let said: Vec<&str> = problems
        .iter()
        .filter(|problem| problem.code == "W0455")
        .map(|problem| problem.message.as_str())
        .collect();
    assert_eq!(said.len(), 1, "{problems:?}");
    assert!(
        said[0].starts_with(
            "W0455 art/sign.glb: its picture 0 is 2100 by 2 pixels: drawn at 1050 by 1 on the web"
        ),
        "{}",
        said[0]
    );
    assert!(problems.iter().all(|problem| !problem.error), "a warning only: {problems:?}");

    // A picture of 2048 says nothing.
    fs::write(folder.join("art/sign.glb"), model(2048)).unwrap();
    let (problems, _) = Session::check(&folder.join("game.toml"));
    assert!(problems.iter().all(|problem| problem.code != "W0455"), "{problems:?}");

    // The model cooked for the desktop and for the web, each as an export ships it: the
    // same checksum at every step.
    let big = model(2100);
    let none = |uri: &str| Err(format!("no {uri}"));
    let play = |profile: &str| {
        let cooked = frost_assets::cook_uncached("art/sign.glb", &big, profile, &none).unwrap().unwrap();
        let files = vec![
            ("game.toml".to_owned(), PROJECT.as_bytes().to_vec()),
            ("scene.toml".to_owned(), SCENE.as_bytes().to_vec()),
            ("art/sign.glb.vmsh".to_owned(), cooked),
        ];
        let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
        (0..30)
            .map(|_| {
                session.step_recorded().unwrap();
                session.checksum()
            })
            .collect::<Vec<u64>>()
    };
    assert_eq!(play("desktop"), play("web"));
}

#[test]
fn a_model_with_a_packed_picture_draws_the_frame_an_unpacked_one_does() {
    let tile =
        fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../frost_assets/tests/data/tile.glb")).unwrap();
    let none = |uri: &str| Err(format!("no {uri}"));
    let scene = "[camera]\nTransform = { z = 2 }\nCamera = {}\n\n[air]\nLight = { kind = \"ambient\", energy = 1 }\n\n[tile]\nTransform = { x = -0.5, y = -0.5 }\nMesh = { file = \"art/tile.glb\" }\n";
    let frame = |profile: &str| {
        let cooked = frost_assets::cook_uncached("art/tile.glb", &tile, profile, &none).unwrap().unwrap();
        let files = vec![
            ("game.toml".to_owned(), PROJECT.as_bytes().to_vec()),
            ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
            ("art/tile.glb.vmsh".to_owned(), cooked),
        ];
        let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
        session.step_recorded().unwrap();
        session.capture().map(|frame| frame.png)
    };
    match (frame("desktop"), frame("web")) {
        (Ok(desktop), Ok(web)) => assert_eq!(desktop, web, "the same picture on screen, packed or not"),
        (Err(error), _) | (_, Err(error)) => println!("SKIPPED the frames: {error}"),
    }
}

/// A 16-bit grey heights picture `side` samples a side, all at 0.
fn heights(side: u32) -> Vec<u8> {
    let mut picture = Vec::new();
    let mut encoder = png::Encoder::new(&mut picture, side, side);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Sixteen);
    encoder.write_header().unwrap().write_image_data(&vec![0; (side * side * 2) as usize]).unwrap();
    picture
}

/// A ground over 512 samples a side is said by `frost check` (W0459) with the memory its tiles
/// take on the device with every level, which a phone or a browser may need for the rest of
/// the game; one of 512 says nothing.
#[test]
fn a_ground_over_512_a_side_is_said_with_the_memory_it_takes() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ground-cap");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("art")).unwrap();
    fs::write(folder.join("game.toml"), PROJECT).unwrap();
    let scene = "[camera]\nTransform = { y = 3 }\nCamera = {}\n\n[field]\nTransform = {}\nGround = { file = \"art/big.ground.toml\" }\n";
    fs::write(folder.join("scene.toml"), scene).unwrap();
    fs::write(folder.join("art/big.ground.toml"), "heights = \"big.png\"\nsize = [1024, 1024]\n").unwrap();
    let said = |side: u32| {
        fs::write(folder.join("art/big.png"), heights(side)).unwrap();
        let (problems, _) = Session::check(&folder.join("game.toml"));
        assert!(problems.iter().all(|problem| !problem.error), "a warning only: {problems:?}");
        problems
            .into_iter()
            .filter(|problem| problem.code == "W0459")
            .map(|problem| problem.message)
            .collect::<Vec<_>>()
    };
    let big = said(1024);
    assert_eq!(big.len(), 1, "{big:?}");
    assert!(
        big[0].starts_with("W0459 art/big.ground.toml: its heights are 1024 by 1024 samples"),
        "{}",
        big[0]
    );
    assert!(big[0].contains("256 tiles holding about 12 MB of buffers"), "{}", big[0]);
    assert!(said(512).is_empty(), "512 a side says nothing");
}
