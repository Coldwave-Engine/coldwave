//! Every module the engine makes is the same module carried as written: the text a program
//! carries is [`strip`] of the files, and naga parses it to what it parses the written
//! text to, but for where each piece stands (its spans).

use super::strip;
use crate::stage::{self, BUILT_IN};

/// [`strip`] of a text made as the program runs.
fn stripped(text: &str) -> String {
    let (bytes, made) = strip::<262_144>(text);
    assert!(made <= bytes.len(), "a module of {made} bytes: make the test's room larger");
    String::from_utf8(bytes[..made].to_vec()).unwrap()
}

#[test]
fn a_comment_indentation_and_empty_lines_are_left_out_and_every_word_kept() {
    let written = "// top\n\nfn a(x: f32) -> f32 {   // why\n\t  let y = x /* half */ * 0.5;\r\n    return y/**/;\n}\n/* one /* inside */ still out */ const B: bool = false;  \n";
    assert_eq!(
        stripped(written),
        "fn a(x: f32) -> f32 {\nlet y = x * 0.5;\nreturn y ;\n}\nconst B: bool = false;\n"
    );
    assert_eq!(stripped(""), "");
    assert_eq!(stripped("let a = 1;"), "let a = 1;\n", "a last line ends with its break");
    // What `specialize` turns on is found as it is written.
    assert!(stripped(include_str!("shaders/main.wgsl")).contains("const COVERAGE: bool = false;\n"));
}

/// The module as naga parses it, every span taken out of what it says of it.
#[cfg(feature = "wgpu")]
pub(crate) fn parsed(name: &str, text: &str) -> String {
    let module = naga::front::wgsl::parse_str(text)
        .unwrap_or_else(|error| panic!("{name}: {}", error.emit_to_string(text)));
    let said = format!("{module:?}");
    let mut kept = String::with_capacity(said.len());
    let mut rest = said.as_str();
    while let Some(at) = rest.find("Span { start: ") {
        kept += &rest[..at];
        let end = rest[at..].find('}').unwrap();
        kept += "Span";
        rest = &rest[at + end + 1..];
    }
    kept + rest
}

/// `carried` is `written` as the program carries it, and both are one module.
#[cfg(feature = "wgpu")]
fn same(name: &str, written: &str, carried: &str) {
    assert!(carried.len() < written.len(), "{name}: nothing was left out");
    assert_eq!(parsed(name, carried), parsed(name, written), "{name}: another module");
}

/// The engine's mesh modules as written, in `stage::MESH_MODULES`' order.
const MESH_WRITTEN: &[(&str, &str)] = &[
    ("clouds", include_str!("shaders/clouds.wgsl")),
    ("celestial", include_str!("shaders/celestial.wgsl")),
    ("sky_data", include_str!("shaders/sky_data.wgsl")),
    ("view", include_str!("shaders/view.wgsl")),
    ("surface", include_str!("shaders/surface.wgsl")),
    ("ambient", include_str!("shaders/ambient.wgsl")),
    ("color", include_str!("shaders/color.wgsl")),
    ("vertex", include_str!("shaders/vertex.wgsl")),
    ("ground", include_str!("shaders/ground.wgsl")),
    ("shadow", include_str!("shaders/shadow.wgsl")),
    ("brdf", include_str!("shaders/brdf.wgsl")),
    ("cookie", include_str!("shaders/cookie.wgsl")),
    ("fog", include_str!("shaders/fog.wgsl")),
    ("main", include_str!("shaders/main.wgsl")),
    #[cfg(feature = "specks")]
    ("specks", include_str!("shaders/specks.wgsl")),
    ("occlusion", include_str!("shaders/occlusion.wgsl")),
    ("lights", include_str!("shaders/lights.wgsl")),
    ("terrain", include_str!("shaders/terrain.wgsl")),
    ("skin", include_str!("shaders/skin.wgsl")),
    ("screen", include_str!("shaders/screen.wgsl")),
];

/// The engine's effects as written, in `BUILT_IN`'s order, then `taa_keep`.
const EFFECTS_WRITTEN: [(&str, &str); 13] = [
    ("copy", include_str!("effects/copy.wgsl")),
    ("bright", include_str!("effects/bright.wgsl")),
    ("blur", include_str!("effects/blur.wgsl")),
    ("add", include_str!("effects/add.wgsl")),
    ("panini", include_str!("effects/panini.wgsl")),
    ("aces", include_str!("effects/aces.wgsl")),
    ("ao", include_str!("effects/ao.wgsl")),
    ("ao_blur", include_str!("effects/ao_blur.wgsl")),
    ("resample", include_str!("effects/resample.wgsl")),
    ("glass_down", include_str!("effects/glass_down.wgsl")),
    ("glass_up", include_str!("effects/glass_up.wgsl")),
    ("taa", include_str!("effects/taa.wgsl")),
    // Not one a graph names: the runner's own, after `taa` (`run/steady.rs`).
    ("taa_keep", include_str!("effects/taa_keep.wgsl")),
];

/// The camera's lens's, in the order of `focused::EFFECTS`.
const LENS_WRITTEN: [&str; 6] = [
    include_str!("effects/lens_half.wgsl"),
    include_str!("effects/lens_quarter.wgsl"),
    include_str!("effects/lens_near.wgsl"),
    include_str!("effects/lens_wide.wgsl"),
    include_str!("effects/lens_blur.wgsl"),
    include_str!("effects/lens_sharp.wgsl"),
];

#[cfg(feature = "3d")]
#[test]
fn every_text_the_program_carries_is_its_files_stripped() {
    for ((name, carried), (written_name, written)) in stage::MESH_MODULES.iter().zip(MESH_WRITTEN) {
        assert_eq!(name, written_name);
        assert_eq!(*carried, stripped(written), "{name}");
    }
    assert_eq!(stage::MESH_MODULES.len(), MESH_WRITTEN.len());
    for ((name, carried), (written_name, written)) in
        BUILT_IN.iter().chain([&stage::KEEP]).zip(EFFECTS_WRITTEN)
    {
        assert_eq!(name, &written_name);
        assert_eq!(*carried, stripped(written), "{name}");
    }
    assert_eq!(BUILT_IN.len() + 1, EFFECTS_WRITTEN.len());
    for ((name, _, carried), written) in crate::focused::EFFECTS.iter().zip(LENS_WRITTEN) {
        assert_eq!(*carried, stripped(written), "{name}");
    }
    #[cfg(all(feature = "pixel", feature = "masks"))]
    assert_eq!(
        crate::QUADS,
        stripped(concat!(
            include_str!("quad.wgsl"),
            include_str!("pixel.wgsl"),
            include_str!("mask.wgsl"),
            include_str!("pixel_mask.wgsl")
        ))
    );
    assert_eq!(crate::cull::SHADER, stripped(include_str!("cull.wgsl")));
    assert_eq!(crate::cull::ARGUMENTS, stripped(include_str!("cull_arguments.wgsl")));
    assert_eq!(stage::RESET, stripped(include_str!("shaders/reset.wgsl")));
    assert_eq!(stage::MANY, stripped(include_str!("shaders/many.wgsl")));
    assert_eq!(stage::LAMPS, stripped(include_str!("shaders/lamps.wgsl")));
    assert_eq!(stage::FOG_LIGHT, stripped(include_str!("shaders/fog_light.wgsl")));
    assert_eq!(stage::IMPOSTOR, stripped(include_str!("shaders/impostor.wgsl")));
    assert_eq!(stage::BAKED_READER, stripped(include_str!("shaders/baked.wgsl")));
    #[cfg(feature = "mirror")]
    assert_eq!(stage::MIRROR_READER, stripped(include_str!("shaders/mirror.wgsl")));
    #[cfg(feature = "mirror")]
    assert_eq!(stage::SSR_READER, stripped(include_str!("shaders/ssr.wgsl")));
}

/// The proof: every module the engine compiles, made from the files as written and as
/// carried, parses to one module. With every feature a test build has (`pixel`, `masks`,
/// `3d`), so the largest text of each.
#[cfg(all(feature = "wgpu", feature = "pixel", feature = "masks", feature = "3d"))]
#[test]
fn every_module_the_engine_makes_is_the_same_module_carried_as_written() {
    let quads = concat!(
        include_str!("quad.wgsl"),
        include_str!("pixel.wgsl"),
        include_str!("mask.wgsl"),
        include_str!("pixel_mask.wgsl")
    );
    same("quads", quads, crate::QUADS);
    #[cfg(feature = "lights2d")]
    {
        #[cfg(feature = "shadows2d")]
        let shadows = include_str!("shadows2d.wgsl");
        #[cfg(not(feature = "shadows2d"))]
        let shadows = include_str!("unshadowed.wgsl");
        #[cfg(feature = "normals2d")]
        let normals = [include_str!("normals2d.wgsl"), include_str!("normals2d_pixel.wgsl")];
        #[cfg(not(feature = "normals2d"))]
        let normals = ["", ""];
        let lit = [
            quads,
            include_str!("lit.wgsl"),
            shadows,
            normals[0],
            include_str!("lit_pixel.wgsl"),
            normals[1],
        ]
        .concat();
        same("lit quads", &lit, crate::lit2d::module(crate::QUADS));
    }
    same("cull", include_str!("cull.wgsl"), crate::cull::SHADER);
    same("cull_arguments", include_str!("cull_arguments.wgsl"), crate::cull::ARGUMENTS);
    same("gather", include_str!("gfx/gather.wgsl"), &stripped(include_str!("gfx/gather.wgsl")));
    same("patch", include_str!("gfx/patch.wgsl"), &stripped(include_str!("gfx/patch.wgsl")));
    same("reset", include_str!("shaders/reset.wgsl"), stage::RESET);
    same("halve", include_str!("shaders/halve.wgsl"), &stripped(include_str!("shaders/halve.wgsl")));
    // The lit meshes' module: what stands before the engine's text is the program's own,
    // made as it runs, and not shortened.
    for (hdr, shaded) in [(false, false), (true, true)] {
        #[cfg(not(feature = "mirror"))]
        let carried = stage::module(&[], 0, hdr, shaded);
        #[cfg(feature = "mirror")]
        let carried =
            stage::module(&[], 0, hdr, crate::graph::Lit { occlusion: shaded, ..Default::default() });
        let ours: String = stage::MESH_MODULES.iter().map(|(_, text)| *text).collect();
        let head = carried.strip_suffix(&ours).expect("the engine's modules come last");
        let written = head.to_owned() + &MESH_WRITTEN.iter().map(|(_, text)| *text).collect::<String>();
        let whole = |ours: &str| stage::NONE.concat() + ours;
        same("mesh", &whole(&written), &whole(&carried));
        // A game with no baked light has none of its text (`stage::baked`).
        let plain = stage::specialize(carried.clone(), crate::raster::Mode::default());
        assert!(!plain.contains("baked_volume") && !plain.contains("open_sky"));
        // Each variant a pipeline asks for, and an outline's hull after it.
        let every = crate::raster::Mode {
            coverage: true,
            mask: true,
            skin: true,
            dither: true,
            impostors: true,
            physical: true,
            many: true,
            grown: true,
            outline: true,
            after: true,
            motion: true,
            fills: true,
            baked: true,
            fog_lights: true,
            ..Default::default()
        };
        let (written, carried) = (stage::specialize(written, every), stage::specialize(carried, every));
        assert!(carried.contains("const SKIN: bool = true;") && carried.contains("const MASK: bool = true;"));
        assert!(
            carried.contains("const FILLS: bool = true;") && plain.contains("const FILLS: bool = false;")
        );
        assert_eq!(carried.matches("more_lights(&sum,").count(), 1, "the twin's loop is called once");
        assert_eq!(written.matches("lamps: Lamps,").count(), 1, "and its tail is in the view");
        // The lamps' light stands where a surface's fog is worked out, once.
        for text in [&written, &carried] {
            for named in
                ["fn hazed(", "fn fog_hazed(", "fn sky_fog(", "fn fog_aired(", "fog: array<vec4<f32>, 36>,"]
            {
                assert_eq!(text.matches(named).count(), 1, "{named}");
            }
        }
        // Baked light's hooks, each where it stands once, and its reader after.
        for (_, hooked) in stage::OPEN_SKY {
            assert_eq!(carried.matches(hooked).count(), 1, "{hooked}");
            assert_eq!(written.matches(hooked).count(), 1, "{hooked}");
        }
        // What a distance pass for `taa` places again, in place of what every other has.
        let (line, moved) = stage::MOVED;
        for text in [&written, &carried] {
            assert_eq!((text.matches(line).count(), text.matches(moved).count()), (0, 1), "{moved}");
        }
        // What grows, where a posed corner is placed.
        for (_, hooked, times) in crate::cover::HOOKS {
            assert_eq!(carried.matches(hooked).count(), times, "{hooked}");
        }
        assert!(carried.contains("const BAKED: bool = true;") && carried.contains("if baked_ready() {"));
        same("mesh, every variant", &whole(&written), &whole(&carried));
    }
    for hdr in [false, true] {
        let written = format!(
            "const HDR: bool = {hdr};\n{}\n{}\n{}\n{}",
            include_str!("shaders/view.wgsl"),
            include_str!("shaders/sky_data.wgsl"),
            include_str!("shaders/color.wgsl"),
            concat!(
                include_str!("shaders/clouds.wgsl"),
                "\n",
                include_str!("shaders/celestial.wgsl"),
                "\n",
                include_str!("sky.wgsl")
            )
        );
        let mode = crate::raster::Mode { hdr, ..Default::default() };
        same("sky", &written, &stage::sky(mode));
        let lit = stage::sky(crate::raster::Mode { fog_lights: true, ..mode });
        same("sky over lit fog", &crate::fog_light::sky(written), &lit);
    }
    for (name, written) in EFFECTS_WRITTEN {
        for (float, whole) in [(false, true), (true, false)] {
            let written = format!(
                "{written}\nconst BRIGHT_FLOAT: bool = {float};\nconst WHOLE_LEVELS: bool = {whole};\n"
            );
            let written = format!("{}\n", written.trim_end()) + include_str!("effect.wgsl");
            same(name, &written, &stage::effect_module(&[], name, float, whole).unwrap());
        }
    }
    for float in [false, true] {
        let ring = include_str!("effects/outline.wgsl").trim_end();
        let written =
            format!("{ring}\nconst BRIGHT_FLOAT: bool = {float};\nconst WHOLE_LEVELS: bool = true;\n")
                + include_str!("effect.wgsl");
        same("outline ring", &written, &stage::ring_module(float));
    }
}
