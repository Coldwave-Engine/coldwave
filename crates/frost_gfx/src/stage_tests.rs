//! The stages' tests (`stage.rs`).
use super::*;
use crate::checked::{check_effect, check_material};
use crate::graph::Lit;
use crate::raster::Mode;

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
    let wgsl = meshes(&[road()], 1, (false, Lit::default()), Mode::default());
    assert!(wgsl.starts_with(
        "fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    return world + p[0].xyz;"
    ));
    assert!(wgsl.contains("return color;"), "the fragment it left out is the plain one");
    assert!(wgsl.contains("const MATERIAL: u32 = 0u;"));
    assert!(wgsl.contains("const LIGHT: bool = false;"), "and the engine's own light");
    assert!(
        meshes(&[road()], 0, (false, Lit::default()), Mode::default()).starts_with(NO_VERTEX),
        "no material: the plain functions"
    );
    let shaded = lit(true, false);
    assert!(meshes(&[], 0, (false, shaded), Mode::default()).contains("const AO: bool = true;"));
    #[cfg(feature = "mirror")]
    assert!(meshes(&[], 0, (false, lit(false, true)), Mode::default()).contains("var mirror_map"));
    assert!(
        !meshes(&[], 0, (false, shaded), Mode::default()).contains("mirror_map"),
        "a game with no mirror has none of it"
    );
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
            let wgsl = meshes(&[road()], number, (hdr, lit), mode);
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
        let wgsl = meshes(&[road()], PAINTED, (hdr, lit(shaded, false)), mode);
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
        let wgsl = meshes(&[road()], GRASS, (hdr, lit(shaded, false)), mode);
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

/// Fur's module, in every pass it is drawn in, posed and not: its vertex, its fragment and a
/// light of its own; and no other module has any of it.
#[cfg(all(feature = "wgpu", feature = "fur"))]
#[test]
fn a_furs_module_validates_without_a_device_and_no_other_has_it() {
    for (hdr, shaded, physical, skin) in
        [(false, false, false, false), (true, true, false, true), (false, true, true, true)]
    {
        let mode = crate::raster::Mode { physical, skin, over: true, ..crate::raster::Mode::default() };
        let wgsl = meshes(&[road()], FUR, (hdr, lit(shaded, false)), mode);
        assert!(wgsl.contains("fn fur_vertex") && wgsl.contains("const LIGHT: bool = true;"));
        let shader = naga::front::wgsl::parse_str(&wgsl)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&wgsl)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::default(),
        )
        .validate(&shader)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&wgsl)));
    }
    // No pixel of a hair asks its neighbours: a card answered that otherwise from one drawing of
    // a coat to the next, and one world was never one picture.
    let fur = include_str!("shaders/fur.wgsl");
    let code = fur.lines().filter_map(|line| line.split("//").next()).collect::<String>();
    for asked in ["fwidth", "dpdx", "dpdy", "textureSample("] {
        assert!(!code.contains(asked), "{asked}");
    }
    // And in a distance pass for `taa`, which writes its motion too.
    let mode = crate::raster::Mode { motion: true, skin: true, over: true, ..crate::raster::Mode::default() };
    let wgsl = meshes(&[road()], FUR, (false, lit(false, false)), mode);
    for (_, moved) in &super::FUR_MOVED {
        assert_eq!(wgsl.matches(moved).count(), 1, "{moved}");
    }
    assert!(wgsl.contains("fn fur_moving_distance_fragment(") && wgsl.contains("fn fur_distance_fragment("));
    let shader =
        naga::front::wgsl::parse_str(&wgsl).unwrap_or_else(|error| panic!("{}", error.emit_to_string(&wgsl)));
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::default())
        .validate(&shader)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&wgsl)));
    for other in [0, 1, GROUND, PAINTED, GRASS] {
        assert!(
            !meshes(&[road()], other, (true, lit(true, false)), Mode::default()).contains("fur_"),
            "{other}"
        );
    }
    use crate::graph::{Format, PipelineKind};
    let kind = PipelineKind::Meshes(Format::Rgba8, true, FUR, lit(false, false));
    assert_eq!(pictured(&kind, &[], &[]), None, "it binds a mesh's own pictures alone");
}

#[cfg(feature = "wgpu")]
#[test]
fn presentation_and_both_skies_validate_without_a_device() {
    let effects = ["aces", "ao", "ao_blur"].map(|name| effect_module(&[], name, false, false).unwrap());
    for wgsl in effects
        .into_iter()
        .chain([false, true].map(|hdr| sky(crate::raster::Mode { hdr, ..Default::default() })))
    {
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

// A look that takes its level from the pixels beside it may not follow a branch: naga takes
// one that does, and Chrome refuses it and draws nothing (AGENTS.md, Pitfalls).
#[test]
fn a_sun_s_next_cascade_is_read_only_where_it_fades_in_and_by_its_level() {
    let shadow = MESH_MODULES.iter().find(|(module, _)| *module == "shadow").unwrap().1;
    let part = |from: &str, to: &str| {
        let (from, to) = (shadow.find(from).unwrap(), shadow.find(to).unwrap());
        &shadow[from..to]
    };
    let sunlit = part("fn sunlit(", "fn one_map(");
    assert_eq!(sunlit.matches("cascade_lit(next").count(), 1);
    assert!(sunlit.contains("if fade > 0.0 && next != first && held(b) { far = cascade_lit(next, b); }"));
    let read = part("fn cascade_lit(", "fn spotlit(");
    assert!(read.contains("textureSampleCompareLevel(shadow_map") && !read.contains("textureSampleCompare("));
}

#[test]
fn a_material_or_effect_with_pictures_declares_them_and_its_pipelines_bind_them_and_no_other_does() {
    use crate::graph::{Format, PipelineKind};
    let sea = MaterialSpec { name: "sea".to_owned(), pictures: vec!["foam.png".to_owned()], ..road() };
    let materials = [road(), sea];
    assert!(
        !meshes(&materials, 1, (false, Lit::default()), Mode::default()).contains("@group(3)"),
        "a material with none declares none"
    );
    let owned = meshes(&materials, 2, (false, Lit::default()), Mode::default());
    for name in ["picture_0", "picture_1", "picture_sampler"] {
        assert!(owned.contains(&format!("var {name}")), "{name}");
    }
    assert!(
        !meshes(&materials, 0, (false, Lit::default()), Mode::default()).contains("@group(3)"),
        "nor the plain module"
    );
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

/// Text put in at a line that is not in the shader, or is there twice, fails here, not in a
/// picture that nobody looks at.
#[test]
fn a_line_that_a_shader_has_once_takes_its_text_and_no_other_does() {
    assert_eq!(once("let a = 1;\nlet b = a;\n", "let b = a;\n", "let b = 2;\n"), "let a = 1;\nlet b = 2;\n");
    for wgsl in ["let c = a;\n", "let b = a;\nlet b = a;\n"] {
        assert!(std::panic::catch_unwind(|| once(wgsl, "let b = a;\n", "")).is_err(), "{wgsl}");
    }
}
