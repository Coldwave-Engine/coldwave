//! A program built without sound says so when a project lists one.

use super::*;

#[test]
fn a_program_built_without_sound_refuses_a_sound_and_says_how_to_get_it() {
    let refused = Sounds::new().load("sfx/hit.wav", Path::new("game/sfx/hit.wav"), b"RIFF").unwrap_err();
    assert_eq!(refused.file(), Some(Path::new("sfx/hit.wav")));
    assert_eq!(
        refused.to_string(),
        "E0422: the project lists the sound sfx/hit.wav, and this program was built without sound. Build it with the `audio` feature, or take the sounds out of the project."
    );
}
