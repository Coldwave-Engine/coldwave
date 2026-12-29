//! `[render.materials] on`: a material drawn on the parts of a model that its file names, so a
//! model of stone and leaves has both; told by the colour of each part in the picture.

mod common;

use std::path::Path;

use common::fixtures;
use frost_remote::Session;

/// A wall two metres wide and tall: its left half of the material "Stone", its right "Leaf".
const WALL: &str = r#"{"asset":{"version":"2.0"},"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":2,"material":0},{"attributes":{"POSITION":1},"indices":2,"material":1}]}],"materials":[{"name":"Stone"},{"name":"Leaf"}],"accessors":[{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[-1,0,0],"max":[0,2,0]},{"bufferView":1,"componentType":5126,"count":4,"type":"VEC3","min":[0,0,0],"max":[1,2,0]},{"bufferView":2,"componentType":5123,"count":6,"type":"SCALAR"}],"bufferViews":[{"buffer":0,"byteLength":48},{"buffer":0,"byteOffset":48,"byteLength":48},{"buffer":0,"byteOffset":96,"byteLength":12}],"buffers":[{"byteLength":108,"uri":"data:application/octet-stream;base64,AACAvwAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAEAAAAAAAACAvwAAAEAAAAAAAAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAACAPwAAAEAAAAAAAAAAAAAAAEAAAAAAAAABAAIAAAACAAMA"}]}"#;

/// A game of the wall, drawn as `scene` says, whose materials `green` and `red` are `green` and
/// `red` with what is said of each.
fn game(said: [&str; 2], scene: &str) -> Result<Session, frost_remote::RemoteError> {
    with(said, scene, &[])
}

/// The same with these files in place of its own.
fn with(
    [green, red]: [&str; 2],
    scene: &str,
    own: &[(&str, &str)],
) -> Result<Session, frost_remote::RemoteError> {
    let paint = |color: &str| {
        format!("fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {{ return vec4<f32>({color}, 1.0); }}\n")
    };
    let files = [
        (
            "game.toml",
            format!("space = \"3d\"\nscene = \"s.toml\"\n[window]\nsize = [320, 180]\n[render.materials]\ngreen = {{ fragment = \"green.wgsl\"{green} }}\nred = {{ fragment = \"red.wgsl\"{red} }}\n"),
        ),
        ("green.wgsl", paint("0.0, 1.0, 0.0")),
        ("red.wgsl", paint("1.0, 0.0, 0.0")),
        ("wall.gltf", WALL.to_owned()),
        ("one.places", "0 0 0\n".to_owned()),
        ("walls.scatter.toml", "kinds = [{ model = \"wall.gltf\", places = \"one.places\", impostor = 0 }]\n".to_owned()),
        ("reds.scatter.toml", "kinds = [{ model = \"wall.gltf\", places = \"one.places\", material = \"red\", impostor = 0 }]\n".to_owned()),
        ("s.toml", format!("[camera]\nTransform = {{ y = 1, z = 3 }}\nCamera = {{}}\n[sun]\nTransform = {{ turn = {{ x = -20 }} }}\nLight = {{ kind = \"sun\" }}\n[wall]\nTransform = {{}}\n{scene}\n")),
    ];
    let files = files.map(|(name, text)| {
        let text = own.iter().find(|(known, _)| *known == name).map_or(text, |(_, text)| (*text).to_owned());
        (name.to_owned(), text)
    });
    Session::from_files(Path::new("game.toml"), files.to_vec())
}

/// Which colour the wall's two halves are, left and right: the largest channel where the two
/// others are nothing, else "own".
fn halves(session: &mut Session) -> Option<[&'static str; 2]> {
    session.step().unwrap();
    let frame = match session.capture() {
        Ok(frame) => frame,
        Err(error) => {
            println!("SKIPPED: {error}");
            return None;
        }
    };
    let (width, height, pixels) = common::decode(&frame.png);
    Some([width / 2 - 20, width / 2 + 20].map(|x| {
        let at = ((height / 2 * width + x) * 4) as usize;
        match &pixels[at..at + 3] {
            [red, green, blue] if *red > 60 && green.max(blue) < &30 => "red",
            [red, green, blue] if *green > 60 && red.max(blue) < &30 => "green",
            _ => "own",
        }
    }))
}

/// Far pictures are of the whole model, so one whose parts have materials of their own is itself
/// however far; where its kind asks for them all the same, `frost check` says what is lost.
#[test]
fn a_model_whose_parts_have_materials_is_never_drawn_from_far_pictures_unasked() {
    // Each half's two triangles over and over, so that it is worth pictures; a sliver, so that
    // they are soon made.
    let (six, many) = ("AAABAAIAAAACAAMA", 1_100);
    let model =
        WALL.replace(six, &six.repeat(many)).replace("\"count\":6", &format!("\"count\":{}", 6 * many));
    let model = model.replace("\"byteLength\":12}", &format!("\"byteLength\":{}}}", 12 * many));
    let model = model.replace("\"byteLength\":108", &format!("\"byteLength\":{}", 96 + 12 * many));
    let model = model.replace("{\"mesh\":0}", "{\"mesh\":0,\"scale\":[0.015625,1,1]}");
    let far = |[green, red]: [&str; 2], kind: &str| {
        let kinds = format!("kinds = [{{ model = \"wall.gltf\", places = \"one.places\"{kind} }}]\n");
        let session =
            with([green, red], STREWN, &[("wall.gltf", &model), ("walls.scatter.toml", &kinds)]).unwrap();
        let lost = session.problems().into_iter().filter(|p| p.code == "W0466").map(|p| p.message);
        (session.far_files().len(), lost.collect::<Vec<_>>())
    };
    let (stone, leaf) = (", on = [\"Stone\"]", ", on = [\"Leaf\"]");
    assert_eq!(far(["", ""], "").0, 1, "no material at all");
    assert_eq!(far([", on = [\"Stone\", \"Leaf\"]", ""], "").0, 1, "one on every part");
    assert_eq!(far([stone, leaf], "").0, 0);
    assert_eq!(far([stone, ""], "").0, 0, "one on a part, and none on the other");
    assert_eq!(far([stone, leaf], ", material = \"red\"").0, 1, "the kind's own is on every part");
    let (files, lost) = far([stone, leaf], ", impostor = 0.05");
    assert_eq!((files, lost.len()), (1, 1), "{lost:?}");
    assert!(lost[0].contains("wall.gltf") && lost[0].contains("materials of their own"), "{lost:?}");
}

const THING: &str = "Mesh = { file = \"wall.gltf\" }";
const STREWN: &str = "Scatter = { file = \"walls.scatter.toml\" }";

#[test]
fn a_part_is_drawn_with_the_material_on_its_own_and_the_rest_as_they_are() {
    for scene in [THING, STREWN] {
        let look = |said| halves(&mut game(said, scene).unwrap());
        let Some(none) = look(["", ""]) else { return };
        assert_eq!(none, ["own", "own"], "{scene}");
        assert_eq!(look(["", ", on = [\"Leaf\"]"]), Some(["own", "red"]), "{scene}");
        assert_eq!(look([", on = [\"Stone\"]", ", on = [\"Leaf\"]"]), Some(["green", "red"]), "{scene}");
        assert_eq!(look([", on = [\"Stone\", \"Leaf\"]", ""]), Some(["green", "green"]), "{scene}");
    }
}

/// One rule: what draws the model comes first, and says it for every part.
#[test]
fn a_material_named_by_what_draws_the_model_is_on_every_part() {
    for scene in
        ["Mesh = { file = \"wall.gltf\", material = \"red\" }", "Scatter = { file = \"reds.scatter.toml\" }"]
    {
        let mut session = game([", on = [\"Stone\"]", ""], scene).unwrap();
        let Some(seen) = halves(&mut session) else { return };
        assert_eq!(seen, ["red", "red"], "{scene}");
    }
}

/// What grows round the eye wears it too: the meadow with its cover's one own material named by
/// a material is the picture where each kind names that material.
#[test]
fn what_grows_is_drawn_with_the_material_on_its_parts() {
    let picture = |on: &str, kinds: &str| {
        let from = fixtures().join("../sward");
        let mut files = Vec::new();
        for folder in ["", "art"] {
            for entry in std::fs::read_dir(from.join(folder)).unwrap() {
                let path = entry.unwrap().path();
                if !path.is_file() {
                    continue;
                }
                let name = path.strip_prefix(&from).unwrap().to_str().unwrap().replace('\\', "/");
                let mut bytes = std::fs::read(&path).unwrap();
                if name == "one.toml" {
                    bytes.extend(format!("dusk = {{ fragment = \"dusk.wgsl\"{on} }}\n").bytes());
                }
                if name.ends_with(".scatter.toml") {
                    let text = String::from_utf8(bytes).unwrap();
                    bytes = text.replace("grown = true", &format!("grown = true{kinds}")).into_bytes();
                }
                files.push((name, bytes));
            }
        }
        files.push(("dusk.wgsl".to_owned(), b"fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> { return vec4<f32>(color.bgr, color.a); }\n".to_vec()));
        let mut session = Session::from_files(Path::new("one.toml"), files).unwrap();
        session.step().unwrap();
        session.capture().map(|frame| frame.png)
    };
    let (Ok(worn), Ok(named), Ok(none)) =
        (picture(", on = [\"leaf\"]", ""), picture("", ", material = \"dusk\""), picture("", ""))
    else {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    };
    assert!(worn == named, "the same picture either way");
    assert!(worn != none, "and another than with neither");
}

#[test]
fn two_materials_on_one_name_and_none_at_all_are_refused() {
    let said = |said| match game(said, THING) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("it loaded"),
    };
    let two = said([", on = [\"Leaf\"]", ", on = [\"Stone\", \"Leaf\"]"]);
    assert!(two.contains("names \"Leaf\", and so does `render.materials.green`"), "{two}");
    let none = said(["", ", on = []"]);
    assert!(
        none.contains("render.materials.red.on") && none.contains("names no material of a model"),
        "{none}"
    );
}

/// A name no model has is a warning of `frost check`: the file may have been exported again
/// under another.
#[test]
fn a_name_no_model_has_is_said_by_frost_check() {
    let session = game(["", ", on = [\"Leaf\", \"Leaves\"]"], THING).unwrap();
    let said: Vec<String> =
        session.problems().into_iter().filter(|p| p.code == "W0472").map(|p| p.message).collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("render.materials.red.on") && said[0].contains("\"Leaves\""), "{said:?}");
}
