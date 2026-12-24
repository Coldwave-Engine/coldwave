//! A game that declares every name our shaders declare (`frost_gfx`'s `own.rs`): each is its own
//! in what a page compiles too, the module WebGPU is given and the text naga writes for WebGL2.

use std::collections::BTreeSet;

use super::*;

#[path = "../../../frost_gfx/src/own_tests/declares.rs"]
mod declares;

/// The names our shaders declare, each at the start of a line of its file, so one that is added
/// to any of them is here by itself.
fn ours() -> BTreeSet<String> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../frost_gfx/src");
    let files = ["", "effects", "shaders"].map(|folder| fs::read_dir(source.join(folder)).unwrap());
    let files = files.into_iter().flatten().map(|entry| entry.unwrap().path());
    let shaders = files.filter(|file| file.extension().is_some_and(|kind| kind == "wgsl"));
    let text = shaders.map(|file| fs::read_to_string(file).unwrap()).collect::<String>();
    let declared = text.lines().filter(|line| !line.starts_with(' ')).filter_map(|line| {
        // `var<storage, read>` is one word.
        let line = line.replace(", ", ",");
        let mut words = line.split(' ').skip_while(|word| word.starts_with('@'));
        let (kind, name) = (words.next()?, words.next()?);
        let declares = ["fn", "struct", "const", "var"].contains(&kind) || kind.starts_with("var<");
        declares.then(|| name.split(['(', ':']).next().unwrap().to_owned())
    });
    declared.collect()
}

/// `many.rs`'s street of two hundred lamps in `to`, its ground of a material, and its picture
/// through an effect, that declare each of `names` but those they read of ours.
fn street(to: &Path, names: &BTreeSet<String>) -> PathBuf {
    let game = many::street(to);
    let but = |ours: &[&str]| declares::declares(names.iter().filter(|name| !ours.contains(&&***name)));
    let ground = but(&["fragment", "clock"]) + "fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {\n    return color * all_mine() * min(clock(), 1.0);\n}\n";
    let film = but(&["effect", "one", "under_one"]) + "fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {\n    return one(under_one(at)) * all_mine();\n}\n";
    fs::write(to.join("ground.wgsl"), ground).unwrap();
    fs::write(to.join("film.wgsl"), film).unwrap();
    let scene = fs::read_to_string(to.join("scene.toml")).unwrap();
    let (plain, own) = ("file = \"plane\", ", "file = \"plane\", material = \"own\", ");
    assert_eq!(scene.matches(plain).count(), 1);
    fs::write(to.join("scene.toml"), scene.replace(plain, own)).unwrap();
    let project = fs::read_to_string(&game).unwrap() + "\n[render]\npasses = [{ name = \"world\", draw = \"meshes\", into = \"scene\" }, { name = \"film\", effect = \"own\", read = [\"scene\"] }]\n[render.targets]\nscene = {}\n[render.materials]\nown = { fragment = \"ground.wgsl\" }\n[render.effects]\nown = { file = \"film.wgsl\" }\n";
    fs::write(&game, project).unwrap();
    game
}

/// The street in names that are all ours is, natively, the one whose texts declare nothing, and
/// both web builds draw it as native does within the lit bound.
#[test]
fn a_game_that_declares_every_name_of_ours_draws_with_its_own_natively_and_in_both_web_builds() {
    if !web_allowed(
        "a_game_that_declares_every_name_of_ours_draws_with_its_own_natively_and_in_both_web_builds",
    ) {
        return;
    }
    let (folder, names) = (scratch("web_names"), ours());
    assert!(names.len() > 400 && names.contains("Lamps"), "{} names", names.len());
    let [own, plain] =
        [("own", &names), ("plain", &BTreeSet::new())].map(|(to, names)| street(&folder.join(to), names));
    let native = |game: &Path| bound::native(game, &game.with_extension("png"), "60", false).1;
    assert!(native(&own) == native(&plain), "natively each name is the game's own");
    pictures_of_game("names", &own, 60, (960, 540), &["ground.wgsl", "film.wgsl"], true);
}
