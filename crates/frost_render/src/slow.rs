//! A live clock's warning, outside the world and its recorded pictures.

use frost_gfx::{Camera, Color, Quad};

use crate::{font, FONT};

pub(crate) fn draw(
    out: &mut Vec<Quad>,
    camera: Camera,
    (width, height): (u32, u32),
    [left, top, right, bottom]: [u32; 4],
    scale: f32,
) {
    let wide = width.saturating_sub(left + right) as f32;
    let tall = height.saturating_sub(top + bottom) as f32;
    if wide <= 0.0 || tall <= 0.0 {
        return;
    }
    let words = "Running slow";
    let (w, h) = font::extent(words);
    let size = (2.0 * scale.max(1.0)).min(wide / (w + 8.0)).min(tall / (h + 8.0)).floor().max(1.0);
    let (w, h) = ((w + 8.0) * size, (h + 8.0) * size);
    let middle = (left as f32 + w / 2.0, height as f32 - top as f32 - h / 2.0);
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
    push(Quad::flat(middle.0, middle.1, w, h, Color::rgb(0x171b22)));
    font::layout(
        words,
        font::Style { at: middle, align: 0.5, size: size as i32, color: Color::rgb(0xffdf8a), image: FONT },
        push,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_warning_has_a_backdrop_and_legible_glyphs_inside_the_safe_area() {
        let camera = Camera { left: 0.0, right: 640.0, bottom: 0.0, top: 360.0 };
        let mut quads = Vec::new();
        draw(&mut quads, camera, (640, 360), [20, 30, 20, 10], 1.0);
        assert_eq!(quads.len(), 12, "a backdrop and eleven visible letters");
        assert!(quads[0].image.is_none());
        for quad in &quads {
            assert!(quad.x - quad.w / 2.0 >= 20.0);
            assert!(quad.y + quad.h / 2.0 <= 330.0);
        }
        assert!(quads[1..].iter().all(|quad| quad.image == Some(FONT)));
    }
}
