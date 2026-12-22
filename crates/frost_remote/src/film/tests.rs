//! The camera file's reader: each wrong file refused at its line and column, with its
//! code and words.

use super::read_all;

fn said(text: &str) -> String {
    read_all(&[("shots.toml".into(), text.into())]).unwrap_err().to_string()
}

#[test]
fn a_wrong_camera_file_is_refused_at_its_place() {
    let cases = [
        ("[camera.a]\nat = [0, 1, 2]\nlok = \"hero\"", "shots.toml:3:1: E0596: `lok` is not a key of a camera. Did you mean \"look\"?"),
        (
            "[camera.a]\nkeys = [\n  { step = 10, at = [0, 0, 0] },\n  { step = 5, at = [1, 0, 0] },\n]",
            "shots.toml:4:3: E0596: this key is at step 5, and the key before it at step 10: a camera's keys rise strictly.",
        ),
        ("[camera.a]\nkeys = [{ step = 0, at = [0, 0, 0], look = \"x\", turn = [0, 0, 0, 1] }]", "shots.toml:2:9: E0596: `look` and `turn` are both given"),
        ("[camera.a]\nat = [0, 0, 0]\nfov = 50\northo = 10", "shots.toml:1:1: E0596: `fov` and `ortho` are both given"),
        ("[camera.a]\nat = [0, 0, 0]\nfov = 500", "shots.toml:3:7: E0596: `fov` is degrees"),
        ("[camera.a]\nkeys = [{ step = 0, at = [0, 0, 0], ease = \"bounce\" }]", "`ease = \"bounce\"` is not a way to arrive."),
        ("[camera.a]\nat = [0, 0, 0]\n\n[[cut]]\ncamera = \"a\"\nsteps = [10, 5]", "shots.toml:6:9: E0596: `steps` is [FIRST, LAST]"),
        ("[camera.a]\nat = [0, 0]\nlook = [1, 2, 3]", "shots.toml:3:8: E0596: `look` has 3 numbers, and this camera's other places 2"),
        ("[camera.a]\nfov = 40", "camera `a` says nowhere to be"),
        ("[camera.a]\nat = [0, 0, 0]\ngame = true\norbit = { around = [0, 0, 0] }", "more than one of `keys`, `follow`, `orbit` and `game`"),
        ("[overlay]\nletterbox = 2.39", "shots.toml:1:1: E0596: there is no camera here."),
        ("[camera.a\n", "shots.toml:1:10: E0596: this is not TOML"),
        ("[camera.\"../other\"]\nat = [0, 0, 0]", "shots.toml:1:9: E0596: `../other` cannot name a camera"),
        ("[camera.film]\nat = [0, 0, 0]", "shots.toml:1:9: E0596: `film` cannot name a camera"),
    ];
    for (text, expected) in cases {
        let error = said(text);
        assert!(
            error.starts_with(expected) || error.contains(expected),
            "{text:?}\n  said: {error}\n  want: {expected}"
        );
    }
}

#[test]
fn a_camera_named_in_two_files_names_both() {
    let files = [
        ("a.toml".to_owned(), "[camera.wide]\nat = [0, 0, 0]".to_owned()),
        ("b.toml".to_owned(), "\n[camera.wide]\nat = [1, 0, 0]".to_owned()),
    ];
    let error = read_all(&files).unwrap_err().to_string();
    assert!(
        error.starts_with("b.toml:2:9: E0596: camera `wide` is named twice: here and at a.toml:1"),
        "{error}"
    );
}
