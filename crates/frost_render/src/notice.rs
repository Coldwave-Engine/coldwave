//! A development notice above the window's picture, never part of a captured game.
use crate::{font, Renderer, FONT};
use frost_gfx::{Camera, Color, Quad};
use std::time::{Duration, Instant};

#[derive(Debug)]
pub(crate) struct Notice {
    text: String,
    until: Option<Instant>,
}

impl Renderer {
    /// Replace the window's development strip. Errors stay until replaced; a successful
    /// reload stays for five seconds. This changes neither the world nor captures.
    pub fn notice(&mut self, text: &str, error: bool) {
        let text = text.chars().take(640).map(|c| if c.is_ascii() { c } else { ' ' }).collect();
        self.notice = Some(Notice { text, until: (!error).then(|| Instant::now() + Duration::from_secs(5)) });
    }

    pub(crate) fn draw_notice(&mut self, view: Camera, size: (u32, u32)) {
        let Some(notice) = &self.notice else { return };
        if notice.until.is_some_and(|until| Instant::now() >= until) {
            return;
        }
        let columns = ((size.0.saturating_sub(16) / 6) as usize).max(1);
        let lines: usize = notice.text.lines().map(|line| line.len().max(1).div_ceil(columns)).sum();
        let height = (lines * 10 + 16) as f32;
        let sx = (view.right - view.left) / size.0.max(1) as f32;
        let sy = (view.top - view.bottom) / size.1.max(1) as f32;
        self.quads.push(Quad::flat(
            (view.left + view.right) / 2.0,
            view.top - height * sy / 2.0,
            view.right - view.left,
            height * sy,
            Color::rgb(0x171b22),
        ));
        let mut row = 0;
        for line in notice.text.lines() {
            for chunk in line.as_bytes().chunks(columns) {
                // notice() keeps ASCII, so every byte boundary is a character boundary.
                let text = std::str::from_utf8(chunk).expect("notice is ASCII");
                font::layout(
                    text,
                    font::Style {
                        at: (8.0, -(12.0 + row as f32 * 10.0)),
                        align: 0.0,
                        size: 1,
                        color: Color::rgb(0xf0f0f0),
                        image: FONT,
                    },
                    |mut quad| {
                        quad.x = view.left + quad.x * sx;
                        quad.y = view.top + quad.y * sy;
                        quad.w *= sx;
                        quad.h *= sy;
                        self.quads.push(quad);
                    },
                );
                row += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notice_wraps_inside_the_window_and_never_changes_the_world() {
        let mut world = frost_core::World::new();
        let mut renderer = Renderer::new(&mut world).unwrap();
        let sum = world.checksum();
        renderer.notice("E0301: a script does not compile\nhelp: save a fix", true);
        let camera = Camera { left: 0.0, right: 320.0, bottom: 0.0, top: 180.0 };
        renderer.draw_notice(camera, (320, 180));
        assert!(renderer.quads.len() > 10);
        for quad in &renderer.quads {
            assert!(quad.x - quad.w / 2.0 >= 0.0 && quad.x + quad.w / 2.0 <= 320.0);
        }
        assert_eq!(world.checksum(), sum);
        renderer.quads.clear();
        renderer.notice("reloaded game.luau in 3 ms - step 20 - state kept", false);
        renderer.notice.as_mut().unwrap().until = Some(Instant::now() - Duration::from_secs(1));
        renderer.draw_notice(camera, (320, 180));
        assert!(renderer.quads.is_empty());
    }
}
