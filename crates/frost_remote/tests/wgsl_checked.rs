//! A material's WGSL is compiled with no device when the game loads, as an effect's is:
//! one that does not compile is refused at its own file and line in naga's words (`E0456`),
//! by a load and by a check, and never found first by the frame that draws it.

use std::fs;
use std::path::Path;

use frost_remote::Session;

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        match path.is_dir() {
            true => copy(&path, &to.join(entry.file_name())),
            false => drop(fs::copy(&path, to.join(entry.file_name())).unwrap()),
        }
    }
}

fn edit(file: &Path, from: &str, to: &str) {
    let text = fs::read_to_string(file).unwrap();
    assert!(text.contains(from), "{from} is in {}", file.display());
    fs::write(file, text.replacen(from, to, 1)).unwrap();
}

#[test]
fn a_material_that_does_not_compile_is_refused_when_the_game_loads() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_wgsl_checked_{}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/bend"), &folder);
    edit(&folder.join("sea.wgsl"), "let band", "let band = ;\n    let bnd");
    let error = Session::load(&folder.join("game.toml")).err().expect("it does not load");
    assert_eq!(error.code(), "E0456");
    assert!(error.to_string().contains("sea.wgsl line 4: expected expression"), "{error}");
    let (problems, _) = Session::check(&folder.join("game.toml"));
    assert!(problems.iter().any(|problem| problem.code == "E0456"), "a check says so: {problems:?}");
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn a_material_s_light_that_only_a_browser_refuses_is_refused_at_its_own_line() {
    let files = [
        ("game.toml", "space = \"3d\"\nscene = \"s.toml\"\n[render.materials]\nsea = { light = \"light.wgsl\" }\n".to_owned()),
        ("s.toml", "[box]\nTransform = {}\nMesh = { file = \"box\", material = \"sea\" }\n".to_owned()),
        ("light.wgsl", "fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    let on = n.x > 0.5 && n.y > 0.5 || n.z > 0.5;\n    return base * radiance * f32(on);\n}\n".to_owned()),
    ];
    let files = files.map(|(name, text)| (name.to_owned(), text));
    let said =
        Session::from_files(Path::new("game.toml"), files).err().expect("it does not load").to_string();
    assert!(said.contains("light.wgsl line 2: WGSL gives `&&` and `||` no order"), "{said}");
}

/// A name of a game's that the engine's shaders have too: here in the set of pipelines for more
/// lamps than the strongest, which alone refused it, as the first frame was drawn.
#[test]
fn a_struct_by_a_name_of_the_engine_s_is_the_game_s_own_under_many_lamps() {
    let drawn = |own: &str| {
        let lamp = |at: u32| {
            format!(
                "[lamp{at}]\nTransform = {{ x = {at}, z = 2 }}\nLight = {{ kind = \"point\", range = 9 }}\n"
            )
        };
        let lamps: String = (0..20).map(lamp).collect();
        let files = [
            ("game.toml", "space = \"3d\"\nscene = \"s.toml\"\n[render.materials]\nglow = { fragment = \"glow.wgsl\" }\n".to_owned()),
            ("s.toml", format!("[camera]\nTransform = {{ z = 4 }}\nCamera = {{}}\n[box]\nTransform = {{}}\nMesh = {{ file = \"box\", material = \"glow\" }}\n{lamps}")),
            ("glow.wgsl", format!("struct {own} {{ warm: f32 }}\nfn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {{\n    return color * {own}(0.5).warm;\n}}\n")),
        ];
        let files = files.map(|(name, text)| (name.to_owned(), text));
        Session::from_files(Path::new("game.toml"), files).unwrap().capture().map(|frame| frame.png)
    };
    match (drawn("Lamps"), drawn("Beams")) {
        (Ok(ours), Ok(own)) => assert!(ours == own, "the same picture under either name"),
        (Err(error), _) if error.code() == "E0201" => println!("SKIPPED: {error}"),
        (ours, own) => panic!("{:?} {:?}", ours.err(), own.err()),
    }
}
