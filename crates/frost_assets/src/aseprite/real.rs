//! Files saved by Aseprite itself (`fixtures/aseprite/real/`, another author's art under
//! CC0, kept only for this), held to the artist's own exports of them: every cooked frame
//! the export's, pixel for pixel.

use super::tests::canvas_of;
use super::*;

/// The folder of the real files.
fn folder() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/aseprite/real")
}

/// An export: its width, height and RGBA.
fn export(name: &str) -> (u32, u32, Vec<u8>) {
    let file = std::fs::File::open(folder().join(name)).unwrap_or_else(|why| panic!("{name}: {why}"));
    let mut reader = png::Decoder::new(std::io::BufReader::new(file)).read_info().unwrap();
    let mut rgba = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut rgba).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba, "{name} is RGBA");
    rgba.truncate(info.buffer_size());
    (info.width, info.height, rgba)
}

/// Where a cooked file's frames first differ from its export, the frames side by side:
/// a sentence naming the file, the frame and the pixel, or None. A clear pixel is the same
/// as a clear one whatever its colour.
fn first_difference(file: &str, sheet: &str) -> Option<String> {
    let made =
        cooked(&std::fs::read(folder().join(file)).unwrap()).unwrap_or_else(|why| panic!("{file}: {why}"));
    let (width, height, theirs) = export(sheet);
    let numbered = made.atlas.frames.iter().filter(|frame| frame.name.parse::<u32>().is_ok()).count() as u32;
    let [_, _, w, h] = made.atlas.frames[0].source;
    if (w * numbered, h) != (width, height) {
        return Some(format!("{file}: {numbered} frames of {w} by {h}, and {sheet} is {width} by {height}"));
    }
    for frame in 0..numbered {
        let ours = canvas_of(&made, &frame.to_string());
        for y in 0..h {
            for x in 0..w {
                let at = ((y * w + x) * 4) as usize;
                let there = (((y * width) + frame * w + x) * 4) as usize;
                let (a, b) = (&ours[at..at + 4], &theirs[there..there + 4]);
                if a != b && !(a[3] == 0 && b[3] == 0) {
                    return Some(format!(
                        "{file}: frame {frame} differs from {sheet} first at ({x}, {y}): cooked {a:?}, exported {b:?}"
                    ));
                }
            }
        }
    }
    None
}

#[test]
fn every_frame_is_the_artists_export_pixel_for_pixel() {
    // lightning: its background layer shown, as it is in the file and was in the GIF the
    // export is (lightning.gif; the artist's lightning.png was exported with it hidden).
    // Its partly clear layers over that background hold normal blending's rounding.
    for (file, sheet) in [
        ("lightning.aseprite", "lightning.export.png"),
        ("fishies.aseprite", "fishies.export.png"),
        ("zeusplayeranim.aseprite", "zeusplayeranim.export.png"),
        ("Chicken_Sprite_Sheet.ase", "Chicken_Sprite_Sheet.export.png"),
    ] {
        if let Some(sentence) = first_difference(file, sheet) {
            panic!("{sentence}");
        }
    }
}

#[test]
fn a_file_with_groups_and_a_hidden_z_index_cooks() {
    // boyy: three groups shown, and a cel with a z-index of -3 on a hidden layer. No export
    // of its version exists: held to cooking, with its frames' count and size.
    let made = cooked(&std::fs::read(folder().join("boyy.aseprite")).unwrap()).unwrap();
    assert_eq!(made.atlas.frames.len(), 27);
    assert!(made.atlas.frames.iter().all(|frame| frame.source[2..] == [128, 128]));
}
