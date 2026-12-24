//! Every name of ours: the marking held to naga's reading of every module we make, and a game that
//! declares them all.
use super::super::*;
use crate::checked::{check_effect, check_material, forms};
use crate::graph::{EffectSpec, Format, Graph, Lit, MaterialSpec, PassSpec, Size, Stage, TargetSpec};
use crate::graph::{Work, BUILT_IN, FRAME, FUR, GRASS, PAINTED};
use crate::raster::Mode;
use crate::stage;
use std::collections::BTreeSet;

#[path = "declares.rs"]
mod declares;
use declares::declares;

/// The names `wgsl` declares at its top, as naga reads it, and those naga leaves out of what
/// it read: a constant's that says no type. (An alias's too: ours has none.)
pub(crate) fn names(wgsl: &str) -> BTreeSet<String> {
    let module =
        naga::front::wgsl::parse_str(wgsl).unwrap_or_else(|error| panic!("{}", error.emit_to_string(wgsl)));
    let structs = module.types.iter().filter_map(|(_, of)| of.name.as_deref());
    let named = structs
        .chain(module.constants.iter().filter_map(|(_, of)| of.name.as_deref()))
        .chain(module.overrides.iter().filter_map(|(_, of)| of.name.as_deref()))
        .chain(module.global_variables.iter().filter_map(|(_, of)| of.name.as_deref()))
        .chain(module.functions.iter().filter_map(|(_, of)| of.name.as_deref()))
        .chain(module.entry_points.iter().map(|of| of.name.as_str()))
        .chain(wgsl.lines().filter_map(|line| Some(line.strip_prefix("const ")?.split_once(" = ")?.0)));
    // What naga makes for a function of the language's (`modf`) is no name of a text's.
    named.filter(|name| !name.starts_with("__") && !name.contains(':')).map(str::to_owned).collect()
}

/// Every module of the engine's alone that a game's text may stand in one like.
pub(crate) fn modules() -> Vec<String> {
    let of = |number, (lit, mode): (Lit, Mode)| stage::meshes(&[], number, (mode.hdr, lit), mode);
    let mut made: Vec<String> = forms(&MaterialSpec::default()).map(|form| of(0, form)).into();
    made.extend([PAINTED, GRASS, FUR].map(|number| of(number, Default::default())));
    let effects = BUILT_IN.iter().map(|of| of.0).chain(crate::focused::EFFECTS.iter().map(|of| of.0));
    made.extend(effects.map(|name| stage::effect_module(&[], name, true, false).unwrap()));
    made
}

/// The words of the module `text` with every name it declares marked are those naga reads
/// it by: it is the same module with other names, and the names are the ones naga finds.
#[test]
fn naga_reads_the_same_module_with_every_name_it_declares_marked() {
    for text in modules() {
        let words = words(&text);
        let declared: Vec<&str> = declared(&words).into_iter().map(|(_, name)| words[name].text).collect();
        let found: BTreeSet<String> = declared.iter().map(|name| (*name).to_owned()).collect();
        assert!(!text.contains("alias "), "naga has no alias's name");
        assert_eq!(found, names(&text));
        let marked = marked(&text, &declared);
        assert!(marked.matches(MARK).count() >= declared.len());
        let read = |text: &str| crate::shipped::tests::parsed("marked", text);
        assert!(read(&marked).replace(MARK, "") == read(&text), "another module");
    }
}

/// Every name of ours and some of the language's that ours calls, but `called`.
fn all(called: &[&str]) -> BTreeSet<String> {
    let mut all: BTreeSet<String> = modules().iter().flat_map(|module| names(module)).collect();
    all.extend(["mix", "clamp", "dot", "normalize", "textureSampleLevel", "ahead_at"].map(str::to_owned));
    all.retain(|name| !called.contains(&name.as_str()));
    assert!(all.len() > 300 && all.contains("Lamps"), "{} names", all.len());
    all
}

/// What a `fragment` on meshes takes, and one on sprites.
const MESH: &str = "world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>";
const SPRITE: &str = "uv: vec2<f32>, color: vec4<f32>";

fn painted(own: &str, takes: &str, returns: &str) -> MaterialSpec {
    let wgsl =
        format!("{own}fn fragment({takes}, p: array<vec4<f32>, 2>) -> vec4<f32> {{ return {returns}; }}");
    let fragment = Some(Stage { file: "own.wgsl".to_owned(), wgsl });
    MaterialSpec { name: "own".to_owned(), fragment, ..MaterialSpec::default() }
}

/// A material whose `fragment` declares every name of ours, and paints nothing where one of
/// them is not its own.
pub(crate) fn material() -> MaterialSpec {
    taking(MESH)
}

fn taking(takes: &str) -> MaterialSpec {
    painted(&declares(all(&["fragment"]).iter()), takes, "color * all_mine()")
}

/// What the engine offers a material by name (`frost reference 3d`), all of it read or written.
const OFFERED: [&str; 3] = [
    "fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    let wind = wind_at(world.xz, clock()) * chance(origin).x * corner_uv.y;
    return world + vec3<f32>(wind, uv2.x) * thing.x * corner_color.r * p[0].x * more()[1].w;
}",
    "fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let own = textureSample(base_picture, paint_sampler, uv) * textureSample(occlusion_picture, occlusion_sampler, uv2);
    let more_of_it = textureSample(surface_picture, surface_sampler, uv) + textureSample(glow_picture, glow_sampler, uv);
    lit_normal = normalize(face_normal + textureSample(normal_picture, normal_sampler, uv).xyz);
    lit_rough = more_of_it.g + chance(origin).y * behind(world);
    lit_metal = more_of_it.b + thing.w * wind_at(world.xz, clock()).x * more()[0].x;
    return vec4<f32>(linear(own.rgb), corner_color.a) * color * p[1].y * all_mine();
}",
    "fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {
    return reflected(n, seen, towards, radiance * reach, base, lit_metal, lit_rough) * thing.y * clock();
}",
];

/// A material of all three functions that reads all of it, and declares every other name of ours.
pub(crate) fn offered() -> MaterialSpec {
    let read: Vec<&str> = OFFERED.iter().flat_map(|text| words(text)).map(|word| word.text).collect();
    let [vertex, fragment, light] = OFFERED;
    let of = |wgsl: String| Some(Stage { file: "own.wgsl".to_owned(), wgsl });
    MaterialSpec {
        name: "offered".to_owned(),
        vertex: of(vertex.to_owned()),
        fragment: of(declares(all(&read).iter()) + fragment),
        light: of(light.to_owned()),
        ..MaterialSpec::default()
    }
}

/// An effect that declares them too, and fills the picture with `(all_mine(), 0, 0, 1)`.
fn effect() -> EffectSpec {
    let own = declares(all(&["effect"]).iter());
    let wgsl = own + "fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> { return vec4<f32>(all_mine(), 0.0, 0.0, 1.0); }";
    let stage = Stage { file: "own.wgsl".to_owned(), wgsl };
    EffectSpec { name: "own".to_owned(), reads: 1, stage, pictures: Vec::new() }
}

#[test]
fn a_material_and_an_effect_that_declare_every_name_of_ours_pass_a_check() {
    for (takes, sprites) in [(MESH, false), (SPRITE, true)] {
        check_material(&[taking(takes)], "own", sprites).unwrap();
        let pictures = vec!["a.png".to_owned()];
        check_material(&[MaterialSpec { pictures, ..taking(takes) }], "own", sprites).unwrap();
    }
    check_material(&[offered()], "offered", false).unwrap();
    check_effect(&[effect()], "own").unwrap();
}

/// The pixel in the middle of a frame that `graph` draws: a wall of its first material before
/// the eye, in 3D under `more` lamps past the strongest, else a sprite as large as the frame.
fn middle(gfx: &mut crate::Gfx, graph: &Graph, more: u32) -> [u8; 4] {
    use crate::{Batch, Camera, Color, MeshDraw, PointLight, Quad, View3};
    gfx.use_graph(graph).unwrap();
    let wall = crate::MeshData {
        positions: vec![[-9.0, -9.0, -5.0], [9.0, -9.0, -5.0], [9.0, 9.0, -5.0], [-9.0, 9.0, -5.0]],
        normals: vec![[0.0, 0.0, 1.0]; 4],
        colors: vec![[200, 120, 60, 255]; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        ..Default::default()
    };
    let wall = gfx.mesh(&wall, &crate::Paint::default()).unwrap();
    let place = MeshDraw {
        mesh: 0,
        rows: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]],
        color: Color::rgb(0xffffff),
        material: 1,
        own: [0.0; 4],
        look: MeshDraw::MODEL_S,
        emission: [0.0; 4],
        tile: None,
        skin: 0,
        dither: 0.0,
        outline: MeshDraw::NO_OUTLINE,
        uv: [0.0; 2],
        solid: false,
        impostors: false,
    };
    let lamp = PointLight { at: [0.0, 0.0, -4.0], range: 9.0, color: [0.1; 3], ..PointLight::default() };
    let view = View3 {
        clip: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.1, 0.0],
        ambient: [0.5; 3],
        more: (0..more).map(|slot| (slot, lamp)).collect(),
        ..View3::default()
    };
    let quads = [Quad { material: 1, ..Quad::flat(16.0, 16.0, 32.0, 32.0, Color::rgb(0xc8783c)) }];
    let quads: &[Quad] = if graph.sprites() { &quads } else { &[] };
    let batch = Batch {
        meshes: &[place],
        view,
        numbers: &[[0.0; 8]],
        ..Batch::new(Color::rgb(0), Camera::pixels(32.0, 32.0), quads)
    };
    let target = gfx.target(32, 32).unwrap();
    gfx.render(&target, &batch, &[], &[wall]);
    let rgba = gfx.read(&target).unwrap();
    rgba[(16 * 32 + 16) * 4..][..4].try_into().unwrap()
}

/// Its own `mix` and `Lamps` in its own text, ours in ours: a wall, one under more lamps than
/// the strongest, and a sprite are lit as those of a material that declares nothing.
#[test]
fn a_game_that_declares_every_name_of_ours_draws_with_its_own() {
    let Ok(mut gfx) = crate::Gfx::headless() else {
        eprintln!("skipped: no graphics adapter");
        return;
    };
    let (mut seen, flat) = (Vec::new(), Graph::implicit());
    for (graph, more) in [(Graph::implicit_3d(), 0), (Graph::implicit_3d().many_lit(), 3), (flat, 0)] {
        let takes = if graph.passes.len() == 1 { SPRITE } else { MESH };
        let of = |material| Graph { materials: vec![material], ..graph.clone() };
        let plain = middle(&mut gfx, &of(painted("", takes, "color")), more);
        assert_eq!(middle(&mut gfx, &of(taking(takes)), more), plain);
        seen.push(plain);
    }
    assert!(seen[1][0] > seen[0][0] + 5 && seen[2] == [200, 120, 60, 255], "{seen:?}");
    let mut graph = Graph::implicit();
    graph.targets.push(TargetSpec { name: "scene".to_owned(), format: Format::Rgba8, size: Size::Frame });
    graph.passes[0].into = "scene".to_owned();
    let work = Work::Effect { name: "own".to_owned(), threshold: 0.0, strength: 1.0 };
    let (into, read) = (FRAME.to_owned(), vec!["scene".to_owned()]);
    graph.passes.push(PassSpec { name: "own".to_owned(), work, into, read, depth: None });
    graph.effects.push(effect());
    assert_eq!(middle(&mut gfx, &graph, 0), [255, 0, 0, 255]);
}

/// What is wrong in it is said with the name its maker wrote, by a check and by a device.
#[test]
fn a_refusal_says_the_maker_s_own_name() {
    let twice = "struct Lamps { a: f32 }\nfn noise() {}\nconst Lamps = 1.0;\n";
    let said = check_material(&[painted(twice, MESH, "color")], "own", false).unwrap_err();
    assert_eq!(said, "material `own`: own.wgsl line 3: redefinition of `Lamps`");
    let Ok(mut gfx) = crate::Gfx::headless() else { return };
    let graph = Graph { materials: vec![painted(twice, MESH, "color")], ..Graph::implicit_3d() };
    let refused = gfx.use_graph(&graph).unwrap_err().to_string();
    assert!(refused.contains("redefinition of `Lamps`"), "{refused}");
}

/// What naga takes and no pipeline has is refused where the maker wrote it, once it is read.
#[test]
fn a_binding_or_an_override_with_no_value_is_refused_at_its_line() {
    let whole = |own: &str| check_material(&[painted(own, MESH, "color * mine()")], "own", false);
    let picture = "\n@group(3) @binding(7) var map: texture_2d<f32>;\n";
    let read = "fn mine() -> f32 { return textureLoad(map, vec2<i32>(0), 0).x; }\n";
    let said = whole(&(picture.to_owned() + read)).unwrap_err();
    assert!(
        said.starts_with("material `own`: own.wgsl line 2: `map` is a binding of the shader's own"),
        "{said}"
    );
    let buffer = "@group(0) @binding(90) var<uniform> own: vec4<f32>;\nfn mine() -> f32 { return own.x; }\n";
    assert!(whole(buffer).unwrap_err().contains("own.wgsl line 1: `own` is a binding"));
    let said = whole("override far: f32;\nfn mine() -> f32 { return far; }\n").unwrap_err();
    assert!(said.contains("own.wgsl line 1: `far` has no value"), "{said}");
    // One that is not read is drawn, as one with a value and one of the text's own are.
    for fine in ["override far: f32;\n", picture, "override far = 2.0;\nvar<private> near: f32;\n"] {
        assert_eq!(whole(&(fine.to_owned() + "fn mine() -> f32 { return 1.0; }\n")), Ok(()));
    }
}
