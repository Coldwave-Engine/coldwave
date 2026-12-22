//! Uniforms shared by the graph's post-processing passes.
use super::View3;

/// An effect's uniform block for a target `written` pixels, its threshold and strength, the lens
/// `view` saw the meshes with: half the frame across and up at a unit ahead, and how
/// much `panini` of that strength scales in to fill the frame (1 for any other); then half
/// the frame up at a unit ahead again, for a camera turned any way (`ao` reads it); then its
/// eight more numbers (a `Pass`'s `p0..p7`, `numbers()`); then `taa`'s twenty
/// (`run/steady.rs`), zeros for any other effect.
pub(super) fn effect_numbers(
    written: (u32, u32),
    [threshold, strength, more @ ..]: [f32; 10],
    view: &View3,
    steady: &[f32; 20],
) -> [u8; super::EFFECT_BYTES as usize] {
    let across = if view.clip[0] != 0.0 { 1.0 / view.clip[0].abs() } else { 1.0 };
    let up = if view.clip[5] != 0.0 { 1.0 / view.clip[5].abs() } else { 1.0 };
    let fill = panini_fill((across, up), strength.max(0.0));
    let mut bytes = [0; super::EFFECT_BYTES as usize];
    // Half the frame up at a unit ahead however the camera is turned: one over the length
    // of the row of the matrix that gives a point's height in clip space.
    let row =
        (view.clip[1] * view.clip[1] + view.clip[5] * view.clip[5] + view.clip[9] * view.clip[9]).sqrt();
    let tall = if row > 0.0 { 1.0 / row } else { 1.0 };
    let numbers = [written.0 as f32, written.1 as f32, threshold, strength, across, up, fill, tall];
    let words = numbers.into_iter().chain(more).chain(steady.iter().copied());
    for (chunk, value) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *chunk = value.to_le_bytes();
    }
    bytes
}

/// How much a Panini projection of distance `d` scales a view of half-extents `extents`
/// in by, so that the bent picture fills the frame with no edge of it showing ("crop to
/// fit"): 1 at a distance of 0.
fn panini_fill(extents: (f32, f32), d: f32) -> f32 {
    let view_distance = 1.0 + d;
    let hypotenuse = (extents.0 * extents.0 + 1.0).sqrt();
    let to_cylinder = 1.0 / hypotenuse;
    let on_cylinder = to_cylinder + d;
    let crop = (
        extents.0 * to_cylinder * view_distance / on_cylinder,
        extents.1 * to_cylinder * view_distance / on_cylinder,
    );
    (crop.0 / extents.0).min(crop.1 / extents.1).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::panini_fill;

    #[test]
    fn an_effect_s_block_holds_its_eight_more_numbers_after_the_lens_then_taa_s() {
        let numbers = [0.5, 1.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let steady: [f32; 20] = std::array::from_fn(|at| 10.0 + at as f32);
        let bytes = super::effect_numbers((320, 180), numbers, &crate::View3::default(), &steady);
        let floats: Vec<f32> =
            bytes.as_chunks::<4>().0.iter().map(|word| f32::from_le_bytes(*word)).collect();
        assert_eq!(floats[..4], [320.0, 180.0, 0.5, 1.0], "the size, the threshold and the strength");
        assert_eq!(floats[8..16], [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0], "p0..p7, `numbers()`");
        assert_eq!(floats[16..], steady, "then `taa`'s reprojection and numbers");
    }

    #[test]
    fn a_panini_projection_scales_a_wide_view_in_to_fill_and_none_does_not() {
        assert_eq!(panini_fill((1.732, 1.0), 0.0), 1.0, "no bend: as it was");
        let wide = panini_fill((1.732, 1.0), 0.6);
        assert!(wide > 0.7 && wide < 1.0, "a wide view bent is scaled in: {wide}");
        assert!(panini_fill((0.4, 0.7), 0.6) > wide, "a narrow view hardly");
    }
}
