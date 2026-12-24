//! Above-one radiance, exposure, linear fog/blending, sky, and untouched overlays.
use super::*;

pub(super) fn hdr(exposure: f32) -> Graph {
    let mut graph = Graph::implicit_sky();
    graph.targets.push(TargetSpec {
        name: "radiance".into(),
        format: Format::Rgba16Float,
        size: Size::Frame,
    });
    for pass in &mut graph.passes[..2] {
        pass.into = "radiance".into();
    }
    graph.passes.insert(
        2,
        PassSpec {
            name: "present".into(),
            work: Work::Effect { name: "aces".into(), threshold: 0.0, strength: exposure },
            into: FRAME.into(),
            read: vec!["radiance".into()],
            depth: None,
        },
    );
    graph
}

fn aces(x: f32, exposure: f32) -> u8 {
    // Independent f64 oracle: the displayed byte after the fitted curve and sRGB.
    let x = f64::from(x) * f64::from(exposure);
    let y = ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0);
    let encoded = if y <= 0.0031308 { 12.92 * y } else { 1.055 * y.powf(1.0 / 2.4) - 0.055 };
    (encoded * 255.0).round() as u8
}

#[test]
fn bloom_into_a_named_target_preserves_radiance_before_aces() {
    let Some(mut gfx) = gfx("bloom_into_a_named_target") else { return };
    let mut graph = hdr(1.0);
    graph.targets.push(TargetSpec {
        name: "combined".into(),
        format: Format::Rgba16Float,
        size: Size::Frame,
    });
    graph.passes[2].read = vec!["combined".into()];
    graph.passes.insert(2, pass("bloom", effect("add"), "combined", &["radiance", "radiance"]));
    gfx.use_graph(&graph).unwrap();
    let target = gfx.target(16, 16).unwrap();
    let mesh = gfx.mesh(&square(), &Paint::default()).unwrap();
    let mut draw = placed(0, 0.0, 0.0, -2.0);
    draw.emission = [4.0, 2.0, 0.25, 0.0];
    let draws = [draw];
    let batch = Batch {
        meshes: &draws,
        view: View3 {
            clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
            ..Default::default()
        },
        ..Batch::new(Color::rgb(0), Camera::pixels(16.0, 16.0), &[])
    };
    gfx.render(&target, &batch, &[], &[mesh]);
    let rgba = gfx.read(&target).unwrap();
    let got = pixel(&rgba, 16, 8, 8);
    for (channel, energy) in [8.0, 4.0, 0.5].into_iter().enumerate() {
        let want = aces(energy, 1.0);
        assert!(got[channel].abs_diff(want) <= 1, "{got:?}: channel {channel} should be {want}");
    }
    assert_eq!(pixel(&rgba, 16, 0, 0), [0, 0, 0, 255], "the background stays black");
}

#[test]
fn bright_at_one_in_float_targets_keeps_finite_radiance() {
    let Some(mut gfx) = gfx("bright_at_one_in_float_targets") else { return };
    let mut graph = hdr(1.0);
    graph.targets.push(TargetSpec {
        name: "highlights".into(),
        format: Format::Rgba16Float,
        size: Size::Frame,
    });
    graph.passes[2].read = vec!["highlights".into()];
    graph.passes.insert(
        2,
        pass(
            "extract",
            Work::Effect { name: "bright".into(), threshold: 1.0, strength: 1.0 },
            "highlights",
            &["radiance"],
        ),
    );
    gfx.use_graph(&graph).unwrap();
    let target = gfx.target(16, 16).unwrap();
    let mesh = gfx.mesh(&square(), &Paint::default()).unwrap();
    let mut draw = placed(0, 0.0, 0.0, -2.0);
    draw.emission = [4.0, 2.0, 0.25, 0.0];
    let draws = [draw];
    let batch = Batch {
        meshes: &draws,
        view: View3 {
            clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
            ..Default::default()
        },
        ..Batch::new(Color::rgb(0), Camera::pixels(16.0, 16.0), &[])
    };
    gfx.render(&target, &batch, &[], &[mesh]);
    let rgba = gfx.read(&target).unwrap();
    let got = pixel(&rgba, 16, 8, 8);
    for (channel, energy) in [3.0, 1.0, 0.0].into_iter().enumerate() {
        assert!(got[channel].abs_diff(aces(energy, 1.0)) <= 1, "{got:?}");
    }
    assert_eq!(pixel(&rgba, 16, 0, 0), [0, 0, 0, 255]);
}

#[test]
fn above_one_was_lost_before_presentation() {
    let a = frost_gfx::lit::Terms { glow: [1.0; 3], ..Default::default() };
    let b = frost_gfx::lit::Terms { glow: [4.0; 3], ..Default::default() };
    assert_ne!(a.sum(), b.sum());
    assert_eq!(a.pixel(), b.pixel(), "the legacy clamp loses highlight detail");
    assert!(aces(1.0, 1.45) < aces(4.0, 1.45));
}

#[test]
fn hdr_preserves_highlights_and_maps_after_fog_and_coverage_leaving_overlays_alone() {
    let Some(mut gfx) = gfx("hdr_preserves_highlights") else { return };
    let target = gfx.target(64, 64).unwrap();
    let mesh = gfx.mesh(&square(), &Paint::default()).unwrap();
    let view = View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        eye: [0.0; 3],
        ..View3::default()
    };
    let ui = [quad(4.0, 4.0, 8.0, 8.0, RED)];
    let bg = Color::rgb(0x204060);
    for exposure in [0.0, 0.5, 1.45, 2.0] {
        gfx.use_graph(&hdr(exposure)).unwrap();
        for energy in [0.25, 1.0, 2.0, 4.0] {
            for (cover, density) in [(1.0, 0.0), (0.5, 0.2)] {
                let mut draw = placed(0, 0.0, 0.0, -2.0);
                draw.emission = [energy, energy * 0.5, energy * 0.25, 0.0];
                draw.look[3] = cover;
                let draws = [draw];
                let fog = Some([0.3, 0.4, 0.5, density]);
                let batch = Batch {
                    meshes: &draws,
                    view: View3 { fog, ..view.clone() },
                    ..Batch::new(bg, Camera::pixels(64.0, 64.0), &ui)
                };
                gfx.render(&target, &batch, &[], std::slice::from_ref(&mesh));
                let rgba = gfx.read(&target).unwrap();
                let got = pixel(&rgba, 64, 32, 32);
                // At this pixel the square is at (1/32,-1/32,-2).
                let distance2 = 4.0 + 2.0 / (32.0 * 32.0);
                let fog_weight = 1.0 - (-density * density * distance2).exp();
                let background = [bg.r, bg.g, bg.b].map(|b| frost_gfx::lit::linear(f32::from(b) / 255.0));
                for c in 0..3 {
                    let fog = frost_gfx::lit::linear([0.3, 0.4, 0.5][c]);
                    let light = draw.emission[c] * (1.0 - fog_weight) + fog * fog_weight;
                    let want = aces(light * cover + background[c] * (1.0 - cover), exposure);
                    assert!(
                        got[c].abs_diff(want) <= 2,
                        "{got:?}, expected {want}, energy {energy}, exposure {exposure}, cover {cover}"
                    );
                }
                assert_eq!(pixel(&rgba, 64, 3, 3), bytes(RED), "UI bypasses tone mapping");
                let clear = pixel(&rgba, 64, 60, 60);
                for c in 0..3 {
                    assert!(clear[c].abs_diff(aces(background[c], exposure)) <= 1);
                }
            }
        }
    }
}

#[test]
fn sky_in_hdr_is_decoded_and_presented_once() {
    let Some(mut gfx) = gfx("sky_in_hdr_is_decoded_and_presented_once") else { return };
    gfx.use_graph(&hdr(1.45)).unwrap();
    let target = gfx.target(8, 8).unwrap();
    let colour = [0.2, 0.4, 0.8];
    let sky = frost_gfx::SkyView {
        ahead: [0.0, 0.0, -1.0],
        horizon: colour,
        zenith: colour,
        ground: colour,
        ..Default::default()
    };
    let batch = Batch {
        view: View3 { sky: Some(sky), ..Default::default() },
        ..Batch::new(BACKGROUND, Camera::pixels(8.0, 8.0), &[])
    };
    gfx.render(&target, &batch, &[], &[]);
    let rgba = gfx.read(&target).unwrap();
    let got = pixel(&rgba, 8, 4, 4);
    for c in 0..3 {
        assert!(got[c].abs_diff(aces(frost_gfx::lit::linear(colour[c]), 1.45)) <= 1);
    }
}

#[test]
fn msaa_averages_radiance_before_tone_mapping_and_draws_ui_afterward() {
    let Some(mut gfx) = gfx("msaa_averages_radiance_before_tone_mapping") else { return };
    let mut graph = hdr(0.5);
    graph.raster.samples = 4;
    gfx.use_graph(&graph).unwrap();
    let data = MeshData {
        positions: vec![[-0.83, -0.77, 0.5], [0.76, -0.67, 0.5], [-0.33, 0.84, 0.5]],
        normals: vec![[0., 0., 1.]; 3],
        colors: vec![[255; 4]; 3],
        indices: vec![0, 1, 2],
        ..MeshData::default()
    };
    let target = gfx.target(64, 64).unwrap();
    let ui = [quad(4., 4., 8., 8., RED)];
    let view = View3 { ambient: [0.; 3], ..View3::default() };
    let mut draw = placed(0, 0., 0., 0.);
    draw.emission = [4., 2., 1., 0.];
    let draws = [draw];
    // Both ordinary and alpha-to-coverage variants must retain HDR through resolve.
    for mask in [false, true] {
        let paint = Paint { glow_factor: [0., 0., 0., if mask { 0.5 } else { 0. }], ..Paint::default() };
        let meshes = [gfx.mesh(&data, &paint).unwrap()];
        let batch = Batch {
            meshes: &draws,
            view: view.clone(),
            ..Batch::new(Color::rgb(0), Camera::pixels(64., 64.), &ui)
        };
        gfx.render(&target, &batch, &[], &meshes);
        let rgba = gfx.read(&target).unwrap();
        assert_eq!(pixel(&rgba, 64, 3, 3), bytes(RED), "UI bypasses ACES and resolve");
        let expected: Vec<_> = (0..=4)
            .map(|samples| [4., 2., 1.].map(|energy| aces(energy * samples as f32 / 4., 0.5)))
            .collect();
        let mut edges = 0;
        for y in 8..64 {
            for x in 0..64 {
                let got = pixel(&rgba, 64, x, y);
                let samples = expected
                    .iter()
                    .position(|want| (0..3).all(|c| got[c].abs_diff(want[c]) <= 1))
                    .unwrap_or_else(|| {
                        panic!("mask={mask}, ({x},{y}): {got:?} is not ACES of resolved radiance")
                    });
                edges += usize::from((1..4).contains(&samples));
            }
        }
        assert!(edges > 0, "the triangle exercises partial sample coverage");
    }
}

#[test]
fn physical_sun_disk_reaches_postprocessing_above_one() {
    let mut data = frost_gfx::SkyData::default();
    data.sun = [0.0, 1.0, 0.0];
    data.moon = [0.0, -1.0, 0.0];
    data.weather[0][3] = 1.0;
    data.weather[7] = [1.0, 0.8, 0.6, 1.0];
    data.prepare_upload();
    let radiance = data.radiance(data.sun);
    assert!(radiance.iter().all(|c| *c > 10.0), "bloom needs unclipped radiance");
    let Some(mut gfx) = gfx("physical_sun_disk_reaches_postprocessing_above_one") else { return };
    gfx.use_graph(&hdr(0.05)).unwrap();
    let target = gfx.target(8, 8).unwrap();
    let sky = frost_gfx::SkyView { ahead: data.sun, towards: data.sun, ..Default::default() };
    let batch = Batch {
        view: View3 { sky: Some(sky), atmosphere: Some(std::sync::Arc::new(data)), ..Default::default() },
        ..Batch::new(BACKGROUND, Camera::pixels(8.0, 8.0), &[])
    };
    gfx.render(&target, &batch, &[], &[]);
    let got = pixel(&gfx.read(&target).unwrap(), 8, 4, 4);
    for c in 0..3 {
        assert!(got[c].abs_diff(aces(radiance[c], 0.05)) <= 2, "HDR sun {got:?}");
        assert!(got[c] > aces(1.0, 0.05) + 100, "no clipping before the bloom/ACES chain");
    }
}
