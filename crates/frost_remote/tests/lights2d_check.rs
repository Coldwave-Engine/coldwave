//! What `frost check` says of a 2D game's lights (`parts/lit2d.rs`'s `warnings`): nothing of
//! a scene lit as meant; a light over layers nothing is drawn on (W1210); lit layers no
//! ambient light reaches (W1211); and a thing under a `Mask` on a lit layer, which the mask's
//! cut draws unlit (W1214).

use std::path::Path;

use frost_remote::Session;

/// What a check of a game of this scene says, a line a problem.
fn said(scene: &str) -> Vec<String> {
    let files = vec![
        ("game.toml".to_owned(), b"scene = \"s.toml\"\n".to_vec()),
        ("s.toml".to_owned(), scene.as_bytes().to_vec()),
    ];
    let game = Session::from_files(Path::new("game.toml"), files).expect("the game loads");
    game.problems().into_iter().map(|problem| problem.message).collect()
}

const LIT: &str = "[night]\nLight = { kind = \"ambient\", color = 0x283048, to = 1 }\n\n\
[lamp]\nTransform = { x = 10, y = 10 }\nLight = { range = 50, to = 1 }\n\n\
[floor]\nTransform = { x = 0, y = 0 }\nRect = { w = 100, h = 100, layer = 0 }\n";

#[test]
fn a_scene_lit_as_meant_has_nothing_said() {
    assert_eq!(said(LIT), Vec::<String>::new());
}

#[test]
fn a_light_over_nothing_and_a_lit_layer_with_no_ambient_are_said() {
    let far = said(&format!("{LIT}\n[far]\nLight = {{ from = 5, to = 6 }}\n"));
    assert!(far.iter().any(|line| line.starts_with("W1210 s.toml: `far` lights layers 5 to 6")), "{far:?}");
    let dark = said("[lamp]\nLight = { range = 50 }\n\n[floor]\nRect = { w = 10, h = 10, layer = 3 }\n");
    assert!(dark.iter().any(|line| line.starts_with("W1211 s.toml: layer 3 is lit")), "{dark:?}");
}

#[test]
fn a_thing_under_a_mask_on_a_lit_layer_is_said_to_be_drawn_unlit() {
    let masked = format!(
        "{LIT}\n[window]\nTransform = {{ x = 0, y = 0 }}\nRect = {{ w = 20, h = 20, layer = 1 }}\nMask = {{}}\n\n\
         [inside]\nParent = {{ of = \"window\" }}\nTransform = {{ x = 0, y = 0 }}\nRect = {{ w = 5, h = 5, layer = 1 }}\n"
    );
    let got = said(&masked);
    assert!(
        got.iter().any(|line| line.starts_with("W1214 s.toml: `inside` is under a `Mask` on lit layer 1")),
        "{got:?}"
    );
    // On a layer no light names, a mask's things are drawn as they always were: nothing said.
    let unlit = masked.replace("layer = 1 }\n", "layer = 9 }\n");
    assert!(!said_has(&unlit, "W1214"));
}

fn said_has(scene: &str, code: &str) -> bool {
    said(scene).iter().any(|line| line.starts_with(code))
}

#[test]
fn shadows_past_their_bounds_and_an_occluder_with_no_shape_are_said() {
    let lamps: String = (0..17)
        .map(|i| format!("\n[lamp{i}]\nTransform = {{ x = {i}, y = 10 }}\nLight = {{ range = 50, to = 1, shadows = true }}\n"))
        .collect();
    let many = said(&format!("{LIT}{lamps}"));
    assert!(many.iter().any(|line| line.starts_with("W1215 s.toml: 17 lights cast shadows")), "{many:?}");
    let wall = "\n[wall]\nTransform = { x = 0, y = 0 }\nTilemap = { tile = 8, legend = \"#=0\", rows = \"#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#.#\" }\nOccluder = {}\n";
    // 40 maps of 27 lone tiles: 108 edges each, 4,320 in all.
    let walls: String = (0..40).map(|i| wall.replace("[wall]", &format!("[wall{i}]"))).collect();
    let edges = said(&format!("{LIT}{walls}"));
    assert!(edges.iter().any(|line| line.starts_with("W1215 s.toml: the occluders have up to")), "{edges:?}");
    let shapeless = said(&format!("{LIT}\n[ghost]\nTransform = {{ x = 0, y = 0 }}\nOccluder = {{}}\n\n[boxed]\nTransform = {{ x = 0, y = 0 }}\nRect = {{ w = 4, h = 4 }}\nOccluder = {{ shape = \"collider\" }}\n"));
    assert!(
        shapeless.iter().any(|line| line.starts_with("W1216 s.toml: `ghost` has an `Occluder`")),
        "{shapeless:?}"
    );
    assert!(
        shapeless
            .iter()
            .any(|line| line.starts_with("W1216 s.toml: `boxed` has an `Occluder` (shape \"collider\")")),
        "{shapeless:?}"
    );
    // A crate with a picture's box, a lamp that casts: nothing said.
    assert_eq!(
        said(&format!(
            "{LIT}\n[crate]\nTransform = {{ x = 30, y = 30 }}\nRect = {{ w = 8, h = 8 }}\nOccluder = {{}}\n"
        )),
        Vec::<String>::new()
    );
}
