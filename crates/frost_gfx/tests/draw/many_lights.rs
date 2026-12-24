//! More lights than the strongest sixteen, first lit while a game that can have them runs.
use super::*;
use frost_gfx::{PointLight, Shadow};

/// A floor under a cube and a sun from straight above that casts its shadow, the sun's
/// square moved `aside`, with `more` faint lights past the strongest sixteen.
fn view(aside: f32, more: u32) -> View3 {
    let clip = [0.25, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, -0.25, 0.0, 0.0, aside, -1.0, 0.5, 1.0];
    let far = PointLight { at: [0.0, 90.0, 0.0], range: 1.0, color: [0.1; 3], ..PointLight::default() };
    View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ambient: [0.25; 3],
        sun: [0.0, -1.0, 0.0],
        sun_color: [0.8; 3],
        shadow: Some(Shadow { clip, lift: 0.01, bias: 0.0001 }),
        more: (0..more).map(|slot| (slot, far)).collect(),
        ..View3::default()
    }
}

/// The view's buffer is as long from the start, and the sun's shadow is drawn through it as
/// before: once it was made again longer in that frame, the shadow was drawn through the one let
/// go, and a browser refused that frame and every one after it.
#[test]
fn the_sun_s_shadow_goes_on_when_more_lights_than_sixteen_are_first_lit() {
    let test = "the_sun_s_shadow_goes_on_when_more_lights_than_sixteen_are_first_lit";
    // Each on a device of its own.
    let last = |views: &[View3]| {
        let mut gfx = gfx(test)?;
        gfx.use_graph(&Graph::implicit_3d().many_lit()).unwrap();
        let meshes = [gfx.mesh(&cube([180, 180, 180, 255]), &Paint::default()).unwrap()];
        let target = gfx.target(96, 96).unwrap();
        let floor = MeshDraw {
            rows: [[4.0, 0.0, 0.0, 0.0], [0.0, 0.05, 0.0, -1.2], [0.0, 0.0, 4.0, -4.0]],
            ..placed(0, 0.0, 0.0, 0.0)
        };
        let draws = [placed(0, 0.0, 0.0, -4.0), floor];
        for view in views {
            let batch = Batch {
                meshes: &draws,
                view: view.clone(),
                ..Batch::new(BACKGROUND, Camera::pixels(96.0, 96.0), &[])
            };
            gfx.render(&target, &batch, &[], &meshes);
        }
        Some(gfx.read(&target).unwrap())
    };
    // The square moves by half its side as the lights come on: what is cast as the frame before
    // saw it lies elsewhere in the map than where this one looks for it.
    let Some(alone) = last(&[view(0.5, 3)]) else { return };
    let after = last(&[view(0.0, 0), view(0.0, 0), view(0.5, 3), view(0.5, 3)]).unwrap();
    assert!(
        pixels(&alone).iter().filter(|p| p[0] == p[1] && (60..140).contains(&p[0])).count() > 20,
        "a shadow"
    );
    let off = pixels(&alone).iter().zip(pixels(&after)).filter(|(a, b)| a[0].abs_diff(b[0]) > 1).count();
    assert_eq!(off, 0, "the picture is the one of a program that began with them");
}
