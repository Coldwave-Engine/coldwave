//! The stages' tests (`stage.rs`).
use super::*;
use crate::graph::Lit;

#[cfg(feature = "wgpu")]
#[test]
fn every_builtin_can_be_copied_to_a_project_effect() {
    for (name, source) in BUILT_IN {
        let effects = [EffectSpec {
            name: "mine".into(),
            reads: 1,
            stage: Stage { file: format!("{name}.wgsl"), wgsl: (*source).into() },
            pictures: Vec::new(),
        }];
        check_effect(&effects, "mine").unwrap();
    }
}

#[cfg(feature = "wgpu")]
#[test]
fn a_material_that_does_not_compile_is_refused_at_its_own_file_and_line_in_naga_s_words() {
    let mut road = road();
    assert_eq!(check_material(&[road.clone()], "road", false), Ok(()));
    assert_eq!(check_material(&[road.clone()], "none", false), Ok(()), "no such material");
    road.vertex.as_mut().unwrap().wgsl =
        "fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    let a = ;\n    return world;\n}\n".to_owned();
    let said = check_material(&[road.clone()], "road", false).unwrap_err();
    assert!(said.starts_with("material `road`: shaders/road.wgsl line 2: "), "{said}");
    assert!(!said.contains("Validation Error"), "naga's own words: {said}");
    // A fragment's line is its own file's, past the vertex function before it.
    road.vertex = None;
    road.fragment = Some(Stage {
        file: "sea.wgsl".to_owned(),
        wgsl: "fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {\n    return colour;\n}\n".to_owned(),
    });
    let said = check_material(&[road.clone()], "road", false).unwrap_err();
    assert!(said.starts_with("material `road`: sea.wgsl line 2: "), "{said}");
    // And a light's, past both.
    road.fragment = None;
    road.light = Some(Stage {
        file: "toon.wgsl".to_owned(),
        wgsl: format!(
            "// Bands.\n{} {{\n    return base * radiance * rich;\n}}\n",
            NO_LIGHT.split(" {").next().unwrap()
        ),
    });
    let said = check_material(&[road.clone()], "road", false).unwrap_err();
    assert!(said.starts_with("material `road`: toon.wgsl line 3: "), "{said}");
    road.light.as_mut().unwrap().wgsl =
        NO_LIGHT.replace("return radiance;", "return base * radiance * step(0.5, reach);");
    assert_eq!(check_material(&[road], "road", false), Ok(()));
}

#[cfg(feature = "wgpu")]
#[test]
fn a_material_on_sprites_runs_its_fragment_alone_and_is_refused_at_its_own_line() {
    let fragment = |wgsl: &str| Some(Stage { file: "flash.wgsl".to_owned(), wgsl: wgsl.to_owned() });
    let good = "fn fragment(uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {\n    return vec4<f32>(texel(1, 0).rgb * clock(), color.a);\n}\n";
    let mut flash =
        MaterialSpec { name: "flash".to_owned(), fragment: fragment(good), ..MaterialSpec::default() };
    assert_eq!(check_material(&[flash.clone()], "flash", true), Ok(()));
    flash.pictures = vec!["noise.png".to_owned()];
    assert_eq!(check_material(&[flash.clone()], "flash", true), Ok(()), "with its pictures");
    flash.fragment = fragment(&good.replace("return", "let a = ;\n    return"));
    let said = check_material(&[flash.clone()], "flash", true).unwrap_err();
    assert!(said.starts_with("material `flash`: flash.wgsl line 2: "), "{said}");
    flash.fragment = fragment(good);
    flash.vertex = road().vertex;
    let said = check_material(&[flash], "flash", true).unwrap_err();
    assert!(said.contains("a sprite runs a material's `fragment` alone"), "{said}");
}

fn road() -> MaterialSpec {
    MaterialSpec {
        name: "road".to_owned(),
        vertex: Some(Stage {
            file: "shaders/road.wgsl".to_owned(),
            wgsl: "fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    return world + p[0].xyz;\n}\n".to_owned(),
        }),
        fragment: None,
        ..MaterialSpec::default()
    }
}

#[test]
fn a_material_s_function_comes_first_then_what_it_left_out_then_the_engine_s() {
    let wgsl = module(&[road()], 1, false, Lit::default());
    assert!(wgsl.starts_with(
        "fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    return world + p[0].xyz;"
    ));
    assert!(wgsl.contains("return color;"), "the fragment it left out is the plain one");
    assert!(wgsl.contains("const MATERIAL: u32 = 0u;"));
    assert!(wgsl.contains("const LIGHT: bool = false;"), "and the engine's own light");
    assert!(
        module(&[road()], 0, false, Lit::default()).starts_with(NO_VERTEX),
        "no material: the plain functions"
    );
    let shaded = lit(true, false);
    assert!(module(&[], 0, false, shaded).contains("const AO: bool = true;"));
    #[cfg(feature = "mirror")]
    assert!(module(&[], 0, false, lit(false, true)).contains("var mirror_map"));
    assert!(!module(&[], 0, false, shaded).contains("mirror_map"), "a game with no mirror has none of it");
}

/// What a lit pass reads: ambient occlusion, and in a program with a flat mirror, one.
fn lit(occlusion: bool, mirror: bool) -> Lit {
    #[cfg(feature = "mirror")]
    return Lit { occlusion, mirror, mirrored: false, ssr: false };
    #[cfg(not(feature = "mirror"))]
    {
        let _ = mirror;
        occlusion
    }
}

/// Check every entry point, including tiled ground and shadows, even on a machine
/// with no graphics adapter (where the drawing tests cannot compile the shader).
#[cfg(feature = "wgpu")]
#[test]
fn material_and_ground_modules_validate_without_a_device() {
    for (number, hdr, coverage) in [0, 1, GROUND, GROUND_PLAIN]
        .into_iter()
        .flat_map(|n| [(n, false, false), (n, false, true), (n, true, false), (n, true, true)])
    {
        for (shaded, physical) in [(false, false), (true, false), (false, true), (true, true)] {
            // A mirror read with and without a physical sky.
            let lit = lit(shaded, physical);
            let mode = crate::raster::Mode { coverage, physical, ..crate::raster::Mode::default() };
            let wgsl = specialize(module(&[road()], number, hdr, lit), mode);
            assert!(wgsl.contains(&format!("const PHYSICAL: bool = {physical};")));
            let shader = naga::front::wgsl::parse_str(&wgsl).expect("the joined mesh shader parses");
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::default(),
            )
            .validate(&shader)
            .expect("every mesh, ground and shadow entry point validates");
        }
    }
}

/// A painted ground's module, in every pass it is drawn in (never one that reads
/// reflections, which are bound where its atlases are).
#[cfg(feature = "wgpu")]
#[test]
fn a_painted_grounds_module_validates_without_a_device() {
    for (hdr, shaded, physical) in [(false, false, false), (true, true, false), (false, true, true)] {
        let mode = crate::raster::Mode { physical, ..crate::raster::Mode::default() };
        let wgsl = specialize(module(&[road()], PAINTED, hdr, lit(shaded, false)), mode);
        assert!(wgsl.contains("fn painted_fragment") && wgsl.contains("var picture_0"));
        let shader = naga::front::wgsl::parse_str(&wgsl).expect("the painted ground's shader parses");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::default(),
        )
        .validate(&shader)
        .expect("its fragment validates");
    }
    use crate::graph::{Format, PipelineKind};
    let kind = PipelineKind::Meshes(Format::Rgba8, true, PAINTED, lit(false, false));
    assert_eq!(pictured(&kind, &[], &[]), Some((PAINTED_ROW, MATERIAL_GROUP)));
}

/// A painted ground's grass's module, in every pass it is drawn in: its vertex and its
/// fragment, with the painted ground's reader and its atlases.
#[cfg(feature = "wgpu")]
#[test]
fn a_grass_module_validates_without_a_device() {
    for (hdr, shaded, physical) in [(false, false, false), (true, true, false), (false, true, true)] {
        let mode = crate::raster::Mode { physical, ..crate::raster::Mode::default() };
        let wgsl = specialize(module(&[road()], GRASS, hdr, lit(shaded, false)), mode);
        assert!(wgsl.contains("fn grass_vertex") && wgsl.contains("fn painted_columns"));
        let shader = naga::front::wgsl::parse_str(&wgsl).expect("the grass's shader parses");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::default(),
        )
        .validate(&shader)
        .expect("its vertex and fragment validate");
    }
    use crate::graph::{Format, PipelineKind};
    let kind = PipelineKind::Meshes(Format::Rgba8, true, GRASS, lit(false, false));
    assert_eq!(pictured(&kind, &[], &[]), Some((PAINTED_ROW, MATERIAL_GROUP)));
}

#[cfg(feature = "wgpu")]
#[test]
fn presentation_and_both_skies_validate_without_a_device() {
    let effects = ["aces", "ao", "ao_blur"].map(|name| effect_module(&[], name, false, false).unwrap());
    for wgsl in effects.into_iter().chain([sky(false), sky(true)]) {
        let shader = naga::front::wgsl::parse_str(&wgsl).expect("shader parses");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::default(),
        )
        .validate(&shader)
        .expect("shader validates");
    }
}

#[test]
fn a_refusal_is_told_at_the_line_of_the_project_s_own_file() {
    let message = "Shader 'frost mesh' parsing error: expected expression\n  ┌─ wgsl:2:18\n";
    assert_eq!(
        refused(&[road()], 1, message),
        "material `road`: shaders/road.wgsl line 2: Shader 'frost mesh' parsing error: expected expression"
    );
    let past = "bad\n  ┌─ wgsl:40:1\n";
    assert_eq!(refused(&[road()], 1, past), "material `road`: its shader was refused: bad");
}

#[test]
fn a_material_or_effect_with_pictures_declares_them_and_its_pipelines_bind_them_and_no_other_does() {
    use crate::graph::{Format, PipelineKind};
    let sea = MaterialSpec { name: "sea".to_owned(), pictures: vec!["foam.png".to_owned()], ..road() };
    let materials = [road(), sea];
    assert!(
        !module(&materials, 1, false, Lit::default()).contains("@group(3)"),
        "a material with none declares none"
    );
    let owned = module(&materials, 2, false, Lit::default());
    for name in ["picture_0", "picture_1", "picture_sampler"] {
        assert!(owned.contains(&format!("var {name}")), "{name}");
    }
    assert!(!module(&materials, 0, false, Lit::default()).contains("@group(3)"), "nor the plain module");
    let lit = |material| PipelineKind::Meshes(Format::Rgba8, true, material, crate::graph::Lit::default());
    assert_eq!(pictured(&lit(2), &materials, &[]), Some((1, MATERIAL_GROUP)));
    let distance = PipelineKind::Distance(Format::Rgba8, true, 2);
    assert_eq!(pictured(&distance, &materials, &[]), Some((1, MATERIAL_GROUP)));
    for none in [lit(0), lit(1), lit(GROUND), lit(GROUND_PLAIN), PipelineKind::Quads(Format::Rgba8)] {
        assert_eq!(pictured(&none, &materials, &[]), None, "{none:?}");
    }
    // A game's effect with pictures of its own binds them as group 1, its row past the
    // materials'; one with none, and the engine's, bind none.
    let effect = |name: &str, pictures: &[&str]| EffectSpec {
        name: name.to_owned(),
        reads: 1,
        stage: Stage { file: format!("{name}.wgsl"), wgsl: BUILT_IN[0].1.to_owned() },
        pictures: pictures.iter().map(|name| (*name).to_owned()).collect(),
    };
    let effects = [effect("plain", &[]), effect("grade", &["lut.png"])];
    let run = |name: &str| PipelineKind::Effect(name.to_owned(), Format::Rgba8, true);
    assert_eq!(pictured(&run("grade"), &materials, &effects), Some((MATERIALS + 1, EFFECT_GROUP)));
    for none in ["plain", "copy", "none"] {
        assert_eq!(pictured(&run(none), &materials, &effects), None, "{none}");
    }
    let graded = effect_module(&effects, "grade", false, true).unwrap();
    assert!(graded.contains("@group(1) @binding(0) var picture_0"), "{graded}");
    assert!(!effect_module(&effects, "plain", false, true).unwrap().contains("picture_0"));
    // A device notes which pipelines those are, and binds this frame's pictures after them.
    let mut kept = Owned::default();
    kept.made(7, &lit(2), &materials, &effects);
    kept.made(8, &lit(1), &materials, &effects);
    kept.made(9, &run("grade"), &materials, &effects);
    let mut frame = [[0; PICTURES]; OWNERS];
    frame[1] = [3, 0];
    frame[MATERIALS + 1] = [5, 0];
    kept.set(&frame);
    assert_eq!(kept.of(7), Some((MATERIAL_GROUP, [3, 0])));
    assert_eq!(kept.of(9), Some((EFFECT_GROUP, [5, 0])));
    assert_eq!(kept.of(8), None);
}
