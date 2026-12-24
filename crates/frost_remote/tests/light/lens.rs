//! The camera's lens (`Camera.focus`, `focus_on`, `blur`): asked for by a scene, a script or
//! neither in words, and in focus on the thing it names.
use super::fog::{apart, picture};

/// A thin white board 4 metres ahead on the left and one 20 metres ahead on the right, as large in the
/// picture, before nothing; `camera` is what the Camera has.
fn boards(camera: &str) -> String {
    format!(
        "[eye]\nTransform = {{ z = 4 }}\nCamera = {{ fov = 40{camera} }}\n[near]\nTransform = {{ x = -0.8, sz = 0.01 }}\nMesh = {{ file = \"box\" }}\n[far]\nTransform = {{ x = 4, z = -16, sx = 5, sy = 5, sz = 0.01 }}\nMesh = {{ file = \"box\" }}\n[air]\nLight = {{ kind = \"ambient\", energy = 1 }}\n"
    )
}

/// How far two pictures of `boards` are apart where the near board is and where the far one is.
fn halves(one: &[u8], other: &[u8]) -> [i32; 2] {
    let half = |picture: &[u8], from: usize| -> Vec<u8> {
        picture.chunks(320 * 4).flat_map(|row| row[from * 4..(from + 160) * 4].to_vec()).collect()
    };
    [0, 160].map(|from| apart(&half(one, from), &half(other, from)))
}

#[test]
fn a_camera_focuses_where_it_is_told_or_on_the_thing_it_names() {
    let Some(sharp) = picture(&boards(""), None) else { return };
    let seen = |camera: &str| halves(&picture(&boards(camera), None).unwrap(), &sharp);
    let near = seen(", focus_on = \"near\", blur = 0.03");
    assert!(near[0] == 0 && near[1] > 60, "the near board as it was, the far one blurred: {near:?}");
    let far = seen(", focus_on = \"far\", blur = 0.03");
    assert!(far[0] > 60 && far[1] == 0, "{far:?}");
    // The name goes before the number; the two are one lens where they say one distance.
    let named = picture(&boards(", focus = 20, focus_on = \"near\", blur = 0.03"), None).unwrap();
    assert_eq!(apart(&named, &picture(&boards(", focus = 4, blur = 0.03"), None).unwrap()), 0);
    for none in [", blur = 0.03", ", focus_on = \"nobody\", blur = 0.03", ", focus = 4"] {
        assert_eq!(seen(none), [0, 0], "{none}: all is sharp");
    }
}

/// A script that makes the name of the field from two halves is not found by its text: the first
/// picture makes the passes then.
#[test]
fn a_script_that_never_names_the_blur_draws_what_a_scene_that_says_so_does() {
    let Some(said) = picture(&boards(", focus_on = \"far\", blur = 0.03"), None) else { return };
    let script = "function step()\n    local eye = find(\"eye\")\n    set(eye, \"Camera\", \"focus_on\", \"far\")\n    set(eye, \"Camera\", \"bl\" .. \"ur\", 0.03)\nend\n";
    let late = picture(&boards(""), Some(script)).unwrap();
    assert_eq!(apart(&said, &late), 0);
}
