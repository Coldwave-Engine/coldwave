//! `fixtures/faces`: one model whose uvs cover one cell of a face sheet, shown in each of
//! the four cells by the thing's own `Mesh.u` and `Mesh.v`, and moved to another by
//! one number a script writes.

mod common;

use std::path::Path;

use common::no_adapter;
use frost_remote::Session;
use serde_json::json;

#[test]
fn a_thing_s_uv_moves_its_model_to_another_cell_of_its_sheet() {
    let test = "a_thing_s_uv_moves_its_model_to_another_cell_of_its_sheet";
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/faces/game.toml");
    let mut session = Session::load(&game).unwrap();
    session.step().unwrap();
    // Each card's own colour, inside its cell's frame and away from its face: the cards
    // stand at 87, 189, 291 and 393 across, 92 pixels wide, their tops at 89.
    let colours = |session: &mut Session| -> Option<[[u8; 3]; 4]> {
        let (width, _, rgba) = match session.pixels() {
            Err(error) if no_adapter(test, &json!(error.code())) => return None,
            picture => picture.unwrap(),
        };
        Some([87, 189, 291, 393].map(|centre: u32| {
            let pixel = ((109 * width + centre - 26) * 4) as usize;
            [rgba[pixel], rgba[pixel + 1], rgba[pixel + 2]]
        }))
    };
    let Some(first) = colours(&mut session) else { return };
    let apart = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).map(|(a, b)| a.abs_diff(b)).max().unwrap();
    // Yellow, blue, green and pink: four cells of one model, no two alike.
    for (at, a) in first.iter().enumerate() {
        for b in &first[at + 1..] {
            assert!(apart(*a, *b) > 40, "two cards show one cell: {first:?}");
        }
    }
    let [yellow, blue, green, pink] = first;
    assert!(
        yellow[0] > yellow[2] && blue[2] > blue[0] && green[1] > green[0] && pink[0] > pink[1],
        "{first:?}"
    );
    // At step 30 the script writes the first card's `v`: it shows the cell below, green.
    // Drawn at step 1 and again at 40: the second picture must not keep the first's uv.
    for _ in 1..40 {
        session.step().unwrap();
    }
    let Some(then) = colours(&mut session) else { return };
    assert!(apart(then[0], green) <= 8, "the first card shows the third's cell: {then:?}");
    assert_eq!(&then[1..], &first[1..], "nothing else changed");
}
