//! The render scale: a scene drawn smaller than the frame and brought to it, with the last
//! pass of layers over it at the frame's own size.

use frost_gfx::graph::{Graph, PassSpec, Work, FRAME};

use super::*;

const UI: Color = Color::rgb(0x20c040);

fn pass(name: &str, from: i32, to: i32) -> PassSpec {
    let work = Work::Layers { from, to };
    PassSpec { name: name.to_owned(), work, into: FRAME.to_owned(), read: Vec::new(), depth: None }
}

/// A red box of the scene from x 5 to 18, and a green box of the interface from x 27 to
/// 34: both with an edge on an odd pixel, which half the pixels cannot hold.
fn draw(gfx: &mut Gfx, target: &frost_gfx::Target) -> Vec<u8> {
    let quads = [quad(11.5, 10.0, 13.0, 14.0, RED), quad(30.5, 9.5, 7.0, 9.0, UI)];
    let marks = [(0, 0), (100, 1)];
    let batch =
        Batch { layers: &marks, over: 2, ..Batch::new(BACKGROUND, Camera::pixels(40.0, 20.0), &quads) };
    gfx.render(target, &batch, &[], &[]);
    gfx.read(target).unwrap()
}

#[test]
fn a_scaled_scene_is_drawn_at_half_the_pixels_and_the_layers_over_it_at_the_frame_s() {
    let Some(mut gfx) =
        gfx("a_scaled_scene_is_drawn_at_half_the_pixels_and_the_layers_over_it_at_the_frame_s")
    else {
        return;
    };
    let target = gfx.target(40, 20).unwrap();
    let plain =
        Graph { passes: vec![pass("world", i32::MIN, 99), pass("ui", 100, i32::MAX)], ..Graph::implicit() };
    gfx.use_graph(&plain).unwrap();
    let whole = draw(&mut gfx, &target);
    let row = |rgba: &[u8], y: u32| (0..40).map(|x| pixel(rgba, 40, x, y)).collect::<Vec<_>>();
    assert_eq!(row(&whole, 9)[4..6], [bytes(BACKGROUND), bytes(RED)], "a sharp edge at the frame's pixels");

    let scaled = plain.scaled().expect("a pass before the last layers is a scene to scale");
    gfx.use_graph(&scaled).unwrap();
    // At scale 1 the scaled graph draws the frame's own pixels: the same picture.
    let same = draw(&mut gfx, &target);
    let off = whole.iter().zip(&same).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(off <= 1, "scale 1 through the scaled graph is the picture, to a level: {off}");
    assert_eq!(gfx.read_target("frame.scaled").unwrap().0, 40);

    gfx.set_scale(0.5);
    let built = gfx.pipelines_built();
    let half = draw(&mut gfx, &target);
    let (width, height, _) = gfx.read_target("frame.scaled").unwrap();
    assert_eq!((width, height), (20, 10), "the scene's target is half the frame each way");
    // The interface: every pixel of its box and around it is as at the frame's size.
    for y in 3..16 {
        assert_eq!(row(&half, y)[25..36], row(&whole, y)[25..36], "row {y} of the interface");
    }
    // The scene: its odd edge fell between two of the smaller pixels, so the frame has a
    // pixel there that is neither the box nor what is behind it.
    let edge = row(&half, 9)[3..7].to_vec();
    let mixed = |px: &[u8; 4]| *px != bytes(RED) && *px != bytes(BACKGROUND);
    assert!(edge.iter().any(mixed), "a scene edge is smoothed up from half the pixels: {edge:?}");
    assert_eq!(row(&half, 9)[11], bytes(RED), "inside the box is the box");
    assert_eq!(row(&half, 9)[1], bytes(BACKGROUND));

    // Another scale makes the targets again and no pipeline; 1 is the frame again.
    gfx.set_scale(0.75);
    draw(&mut gfx, &target);
    assert_eq!(gfx.read_target("frame.scaled").unwrap().0, 30);
    assert_eq!(gfx.pipelines_built(), built, "a scale changed while playing compiles nothing");
    gfx.set_scale(7.0);
    draw(&mut gfx, &target);
    assert_eq!(gfx.read_target("frame.scaled").unwrap().0, 40, "a scale outside is held to 0.5 to 1");
    gfx.use_graph(&plain).unwrap();
    assert_eq!(draw(&mut gfx, &target), whole, "and the graph unscaled is the picture, byte for byte");
}
