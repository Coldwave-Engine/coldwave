//! Screen-space drawing in the interface's design units.
use crate::{Quad, Renderer};

impl Renderer {
    /// Sets the design height of screen-space drawing. Zero keeps frame pixel units.
    pub fn set_ui_fit(&mut self, height: u32) {
        self.ui_fit = height;
    }
}

pub(crate) fn scale(mut quad: Quad, by: f32) -> Quad {
    quad.x *= by;
    quad.y *= by;
    quad.w *= by;
    quad.h *= by;
    if let Some(shape) = &mut quad.shape {
        crate::boxes::scale(shape, by);
    }
    quad
}

#[cfg(test)]
mod tests {
    use super::*;
    use frost_core::{Space, Value, World};
    use frost_gfx::Camera;

    #[test]
    fn screen_text_shapes_and_slices_scale_together_in_both_spaces() {
        for space in [Space::Two, Space::Three] {
            let mut world = World::new();
            if space == Space::Three {
                world.declare(space.transform()).unwrap();
            }
            let mut renderer = Renderer::in_space(&mut world, false, space).unwrap();
            renderer.set_ui_fit(720);
            renderer.set_image("panel.png", 4, 4, vec![255; 64]).unwrap();
            let e = world.spawn();
            for component in [
                renderer.transform,
                renderer.screen,
                renderer.text,
                renderer.sprite,
                renderer.slice,
                renderer.shape,
            ] {
                world.insert(e, component).unwrap();
            }
            for (component, field, value) in [
                (renderer.transform, "x", Value::F32(200.0)),
                (renderer.transform, "y", Value::F32(300.0)),
                (renderer.text, "text", Value::Str("Scale me".into())),
                (renderer.sprite, "image", Value::Str("panel.png".into())),
                (renderer.sprite, "w", Value::F32(160.0)),
                (renderer.sprite, "h", Value::F32(80.0)),
                (renderer.shape, "w", Value::F32(50.0)),
                (renderer.shape, "h", Value::F32(50.0)),
            ] {
                world.set(e, component, field, value).unwrap();
            }
            for field in ["left", "right", "top", "bottom"] {
                world.set(e, renderer.slice, field, Value::I32(1)).unwrap();
            }
            let checksum = world.checksum();
            renderer.batch(&world, Camera::pixels(1280.0, 720.0));
            let small = renderer.quads.clone();
            assert!(small.len() > 10, "text, shape and nine slice cells");
            renderer.batch(&world, Camera::pixels(2560.0, 1440.0));
            assert_eq!(renderer.quads.len(), small.len());
            for (large, small) in renderer.quads.iter().zip(&small) {
                assert_eq!(
                    (large.x, large.y, large.w, large.h),
                    (small.x * 2.0, small.y * 2.0, small.w * 2.0, small.h * 2.0)
                );
                assert_eq!(large.uv, small.uv);
                assert_eq!(large.color, small.color);
                if let (Some(large), Some(small)) = (large.shape, small.shape) {
                    assert_eq!(large.width, small.width * 2.0);
                    assert_eq!(large.dash, small.dash * 2.0);
                }
            }
            assert_eq!(world.checksum(), checksum, "drawing does not rewrite authored sizes");
        }
    }
}
