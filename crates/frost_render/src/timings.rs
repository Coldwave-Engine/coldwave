//! The timings (`[window] timings`): a few lines of the built-in font on a dark
//! backdrop at the bottom of a window, in the middle, inside its safe area, over everything
//! the game draws and after every effect (its quads are past the batch's `over`). The
//! bottom's middle, because a game's own lines are at its top (a count, a clock, lives:
//! Cinder's clock showed through the backdrop in the top-right corner, Embers' lives were
//! covered there), "Running slow" is at the top left and touch controls are in the bottom
//! corners. Only a
//! window's picture has it ([`crate::Renderer::present`]): never a picture taken
//! off-screen, so no shot, capture or golden picture. One picture, the font's, for all its
//! quads, the backdrop too ([`font::solid`]): one draw call.

use frost_gfx::{Camera, Color, Quad};

use crate::{font, FONT};

/// The backdrop: the brand's Ink, a little see-through. The letters: Ice.
const BACKDROP: Color = Color { r: 0x0a, g: 0x0e, b: 0x13, a: 0xd8 };
const LETTERS: u32 = 0xd3e5ee;

/// Adds the timings' quads for `text` to `out`: in `camera`'s units, on a target `size`
/// pixels whose `safe` insets (left, top, right, bottom) it keeps inside, its font pixels
/// `scale` times as large as a desktop's, as large as fits.
pub(crate) fn draw(
    out: &mut Vec<Quad>,
    camera: Camera,
    (width, height): (u32, u32),
    [left, top, right, bottom]: [u32; 4],
    scale: f32,
    text: &str,
) {
    let wide = width.saturating_sub(left + right) as f32;
    if wide <= 0.0 || height <= top + bottom || text.is_empty() {
        return;
    }
    let (w, h) = font::extent(text);
    // Two screen pixels to a font pixel on a desktop, one and a half points on a phone (four
    // pixels on a 1080-wide one at 2.625 a point: letters 28 pixels high), smaller to fit.
    let size = (1.5 * scale).round().max(2.0).min((wide / (w + 4.0)).floor()).max(1.0);
    let (w, h) = ((w + 4.0) * size, (h + 4.0) * size);
    let middle = (left as f32 + wide / 2.0, bottom as f32 + h / 2.0);
    let per = ((camera.right - camera.left) / width as f32, (camera.top - camera.bottom) / height as f32);
    let mut push = |quad: Quad| {
        out.push(Quad {
            x: camera.left + quad.x * per.0,
            y: camera.bottom + quad.y * per.1,
            w: quad.w * per.0.abs(),
            h: quad.h * per.1.abs(),
            ..quad
        });
    };
    let backdrop = Quad::flat(middle.0, middle.1, w, h, BACKDROP);
    push(Quad { image: Some(FONT), uv: font::solid(), ..backdrop });
    let style = font::Style {
        at: (middle.0 - w / 2.0 + 2.0 * size, middle.1),
        align: 0.0,
        size: size as i32,
        color: Color::rgb(LETTERS),
        image: FONT,
    };
    font::layout(text, style, push);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_timings_are_one_picture_at_the_bottom_in_the_middle_inside_the_safe_area() {
        let camera = Camera { left: 0.0, right: 640.0, bottom: 0.0, top: 360.0 };
        let mut quads = Vec::new();
        draw(&mut quads, camera, (640, 360), [20, 30, 40, 10], 1.0, "ms 16.7\nx1");
        assert_eq!(quads.len(), 1 + 8, "a backdrop and eight visible letters");
        assert!(quads.iter().all(|quad| quad.image == Some(FONT)), "one picture: one draw");
        let backdrop = quads[0];
        assert_eq!(backdrop.uv[0], backdrop.uv[2], "the backdrop reads one pixel of a glyph");
        // The middle of the safe area's width, 20 to 600; its bottom edge on the inset, 10.
        assert_eq!((backdrop.x, backdrop.y - backdrop.h / 2.0), (310.0, 10.0));
        for quad in &quads {
            assert!(quad.x - quad.w / 2.0 >= 20.0 && quad.x + quad.w / 2.0 <= 600.0);
            assert!(quad.y - quad.h / 2.0 >= 10.0 && quad.y + quad.h / 2.0 <= 330.0);
        }
        // A phone's three pixels to a point: larger, and no wider than the safe area.
        let mut big = Vec::new();
        draw(&mut big, camera, (640, 360), [0; 4], 3.0, "ms 16.7\nx1");
        assert!(big[1].w > quads[1].w);
        let mut none = Vec::new();
        draw(&mut none, camera, (640, 360), [0; 4], 1.0, "");
        assert!(none.is_empty());
    }

    /// The picture a phone 1080 pixels wide (2.625 pixels a point, upright) shows with the
    /// timings over a frame of the 2D fixture's colour: drawn here, by a test, because no
    /// picture the engine takes off-screen ever holds them. Kept as `target/timings-phone.ppm`,
    /// for a person to look at, and held to letters 28 pixels high in the corner.
    #[test]
    fn on_a_phone_1080_wide_the_letters_are_28_pixels_high_at_the_bottom() {
        use frost_gfx::{Batch, Gfx, GfxError};
        let mut gfx = match Gfx::headless() {
            Ok(gfx) => gfx,
            Err(error @ GfxError::NoAdapter { .. }) => {
                eprintln!(
                    "SKIPPED on_a_phone_1080_wide_the_letters_are_28_pixels_high_at_the_bottom: {error}"
                );
                return;
            }
            Err(error) => panic!("{error}"),
        };
        let mut world = frost_core::World::new();
        let mut renderer = crate::Renderer::new(&mut world).unwrap();
        let (width, height) = (1080, 2400);
        let camera = Camera { left: 0.0, right: width as f32, bottom: 0.0, top: height as f32 };
        let text = "ms     now   med   max\nframe 16.7  16.6  33.4\nstep   1.2   1.2   2.4\nsteps 1  draws 41\nfusion Vulkan 0.5.0 r553 9c2d1416";
        let target = gfx.target(width, height).unwrap();
        renderer.batch(&world, camera);
        renderer.upload(&gfx).unwrap();
        let over = renderer.quads.len() as u32;
        // A phone's notch: 140 pixels at the top; its home bar, 60 at the bottom.
        draw(&mut renderer.quads, camera, (width, height), [0, 140, 0, 60], 2.625, text);
        let batch = Batch { over, ..Batch::new(Color::rgb(0x223344), camera, &renderer.quads) };
        gfx.render(&target, &batch, &renderer.uploaded, &renderer.on_device);
        let rgba = gfx.read(&target).unwrap();
        let path =
            std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/timings-phone.ppm"));
        let mut bytes = format!("P6\n{width} {height}\n255\n").into_bytes();
        bytes.extend(rgba.as_chunks::<4>().0.iter().flat_map(|pixel| [pixel[0], pixel[1], pixel[2]]));
        std::fs::write(path, bytes).unwrap();
        // The letters: Ice. Their rows: the highest and lowest of the first line's 'm'.
        let lit = |x: u32, y: u32| rgba[((y * width + x) * 4) as usize] == 0xd3;
        let rows: Vec<u32> = (0..height).filter(|y| (0..width).any(|x| lit(x, *y))).collect();
        let (top, first_gap) = (rows[0], rows.windows(2).find(|pair| pair[1] != pair[0] + 1).unwrap()[0]);
        assert_eq!(first_gap - top + 1, 28, "a capital 7 font pixels of 4: 28 pixels");
        let lowest = *rows.last().unwrap();
        assert!(
            top > height / 2 && lowest < height - 60,
            "at the bottom, above the home bar: {top} to {lowest}"
        );
        let left = (0..width).find(|x| rows.iter().any(|y| lit(*x, *y))).unwrap();
        let right = (0..width).rev().find(|x| rows.iter().any(|y| lit(*x, *y))).unwrap();
        assert!(left < width / 2 && right > width / 2, "across the middle: {left} to {right}");
    }
}
