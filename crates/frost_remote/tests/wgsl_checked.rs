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
