use std::collections::HashMap;

use super::field::Field;
use super::thin::{Kind, Thinner};
use super::{contour, cross, dot, read, sub, text, unit, SOLIDS, V3};
use crate::{refusal_code, Model};

fn none(name: &str) -> Result<Vec<u8>, String> {
    Err(format!("no file {name}"))
}

fn cooked(source: &str) -> Model {
    let blob = crate::cook_uncached("thing.shape.toml", source.as_bytes(), "desktop", &none)
        .expect("an importer takes a shape")
        .unwrap_or_else(|reason| panic!("{reason}"));
    Model::from_bytes(&blob).unwrap()
}

fn refused(source: &str) -> String {
    crate::cook_uncached("thing.shape.toml", source.as_bytes(), "desktop", &none).unwrap().unwrap_err()
}

/// A model's triangles at its whole level, all its primitives together.
fn triangles(model: &Model) -> usize {
    let primitives = model.meshes.iter().flat_map(|mesh| &mesh.primitives);
    primitives.map(|primitive| primitive.levels[0].count as usize / 3).sum()
}

fn bounds(model: &Model) -> ([f32; 3], [f32; 3]) {
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for primitive in model.meshes.iter().flat_map(|mesh| &mesh.primitives) {
        for axis in 0..3 {
            low[axis] = low[axis].min(primitive.min[axis]);
            high[axis] = high[axis].max(primitive.max[axis]);
        }
    }
    (low, high)
}

/// Whether every edge of the surface is between exactly two triangles, once each way.
fn closed(source: &str) -> bool {
    let shape = text::read(source.as_bytes()).unwrap();
    let field = Field::of(&shape);
    let raw = contour::contour(&field, field.detail()).unwrap();
    let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
    for [a, b, c] in &raw.triangles {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            *edges.entry((*from.min(to), *from.max(to))).or_default() += if from < to { 1 } else { -1 };
        }
    }
    edges.values().all(|sum| *sum == 0)
}

#[test]
fn a_box_is_twelve_triangles_with_its_corners_where_the_text_puts_them() {
    let model = cooked("detail = 0.05\n[part.block]\nbox = [1.0, 0.6, 0.4]\nat = [0, 0.3, 0]\n");
    assert_eq!(triangles(&model), 12, "a flat side is two triangles however fine the cells");
    let (low, high) = bounds(&model);
    for (got, want) in low.iter().chain(&high).zip([-0.5, 0.0, -0.2, 0.5, 0.6, 0.2]) {
        assert!((got - want).abs() < 1e-4, "{low:?} to {high:?}");
    }
    // Sharp: each corner is written once a side, so 24 vertices, each with its side's normal.
    let primitive = &model.meshes[0].primitives[0];
    assert_eq!(primitive.vertex_count(), 24);
}

/// Every solid, some as flat or as steep as an author makes them.
const EVERY_SOLID: [&str; 13] = [
    "box = [0.4, 0.3, 0.2]\nround = 0.03",
    "sphere = 0.2",
    "sphere = [0.2, 0.15, 0.1]",
    "sphere = [0.3, 0.012, 0.2]",
    "capsule = [0.1, 0.5]",
    "cylinder = [0.2, 0.3]\nround = 0.02",
    "cone = [0.2, 0, 0.4]",
    "torus = [0.3, 0.08]",
    "wedge = [0.4, 0.3, 0.6]\nround = 0.02",
    "lathe = [[0, 0], [0.2, 0], [0.1, 0.4], [0, 0.4]]",
    "extrude = [[0, 0], [0.3, 0], [0.3, 0.1], [0.1, 0.1], [0.1, 0.3], [0, 0.3]]\nheight = 0.1",
    "tube = [[0, 0, 0], [0.3, 0.2, 0], [0.5, 0.2, 0.3]]\nradius = [0.05, 0.03]",
    "tube = [[0, 0, 0], [0, 0.1, 0], [0.1, 0.1, 0]]\nradius = [0.02, 0.2]\ncap = \"flat\"",
];

/// What changes a solid, each alone and all together.
const EVERY_CHANGE: [&str; 6] = [
    "",
    "taper = 0.3",
    "taper = 4",
    "twist = 300",
    "bend = 250",
    "taper = 0.5\ntwist = 90\nbend = -120\nshell = 0.03\nturn = [20, 30, 40]",
];

/// A part of `solid` changed by `change`, with what each way of joining and copying does.
fn joined(solid: &str, change: &str) -> String {
    format!(
        "[part.one]\n{solid}\n{change}\nat = [0.2, 0.1, 0]\nmirror = \"x\"\n\
         [part.dent]\nsphere = [0.1, 0.02, 0.1]\nat = [0.2, 0.2, 0]\nop = \"cut\"\nblend = 0.03\nin = \"one\"\n\
         [part.beads]\nsphere = 0.05\nat = [0.3, 0, 0]\nrepeat = {{ count = 5, around = \"y\" }}\nblend = 0.04\n\
         [part.pegs]\ncylinder = [0.03, 0.8]\nat = [-0.2, 0, 0.1]\nrepeat = {{ count = 3, step = [0.2, 0, 0] }}\n\
         [part.hole]\ncylinder = [0.03, 2]\nop = \"cut\"\n\
         [part.within]\nbox = [0.9, 0.7, 0.9]\nround = 0.1\nop = \"intersect\"\nblend = 0.05\n"
    )
}

/// Numbers from 0 to 1 that are the same in every run.
fn chances() -> impl FnMut() -> f64 {
    let mut state = 0x2545_f491_4f6c_dd1du64;
    move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[test]
fn what_the_field_says_of_a_ball_holds_for_every_place_in_it() {
    let mut chance = chances();
    for solid in EVERY_SOLID {
        for change in EVERY_CHANGE {
            for source in [format!("[part.one]\n{solid}\n{change}\n"), joined(solid, change)] {
                let shape =
                    text::read(source.as_bytes()).unwrap_or_else(|reason| panic!("{reason}\n{source}"));
                let field = Field::of(&shape);
                let all = field.bounds.wider(0.1);
                for _ in 0..60 {
                    let middle: V3 = std::array::from_fn(|axis| {
                        all.low[axis] + chance() * (all.high[axis] - all.low[axis])
                    });
                    let reach = 0.15 * chance() * chance();
                    let (least, most) = (field.over(middle, -reach), field.over(middle, reach));
                    for _ in 0..12 {
                        // Half of them at the ball's rim.
                        let way: V3 = std::array::from_fn(|_| chance() * 2.0 - 1.0);
                        let far = reach * (2.0 * chance()).min(1.0) / dot(way, way).sqrt().max(1e-9);
                        let d = field.distance(std::array::from_fn(|axis| middle[axis] + way[axis] * far));
                        assert!(
                            least <= d + 1e-9 && d <= most + 1e-9,
                            "{d} is not from {least} to {most}, {reach} round {middle:?} of\n{source}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn every_solid_makes_a_closed_surface() {
    let named: Vec<&str> = EVERY_SOLID.iter().map(|solid| solid.split(' ').next().unwrap()).collect();
    assert!(super::SOLIDS.iter().all(|solid| named.contains(solid)), "{named:?}");
    for solid in EVERY_SOLID {
        for change in EVERY_CHANGE {
            for source in [format!("[part.one]\n{solid}\n{change}\n"), joined(solid, change)] {
                assert!(closed(&format!("detail = 0.02\n{source}")), "{source}");
            }
        }
        assert!(triangles(&cooked(&format!("[part.one]\n{solid}\n"))) >= 4, "{solid}");
    }
}

/// A thin flat egg's distance inside was said to be the way to its far rim, and what of its
/// surface was in a block whose middle was near its own middle plane was never meshed.
#[test]
fn a_flat_egg_has_no_hole_in_it() {
    let leaf = "detail = 0.01\n[part.leaf]\nsphere = [0.5, 0.034, 0.5]\nat = [0, 0.005, 0]\n";
    let turned = format!("{leaf}turn = [-35, 30, 20]\n");
    let cutter = leaf.replace("detail = 0.01\n", "detail = 0.01\n[part.block]\nbox = [1.2, 0.2, 1.2]\n")
        + "op = \"cut\"\n";
    for source in [leaf.to_owned(), turned, cutter] {
        assert!(closed(&source), "{source}");
    }
    // Under the middle of its top, and as good as on its middle plane, where a digit lost
    // divided by nought.
    let places = [0.0, 1e-18, -1e-18, 1e-12].map(|off| [0.0, 0.005 + off, 0.0]);
    assert!(distances(leaf, places).iter().all(|d| (d + 0.034).abs() < 1e-9));
    let places = [1e-18, -1e-18, 1e-12].map(|off| [0.0, off, 0.1]);
    let egg = distances("[part.leaf]\nsphere = [0.5, 0.034, 0.5]\n", places);
    assert!(egg.iter().all(|d| (d + 0.034 * 0.96f64.sqrt()).abs() < 1e-3), "{egg:?}");
}

/// How far each place is from the surface of `source`.
fn distances<const N: usize>(source: &str, places: [V3; N]) -> [f64; N] {
    let shape = text::read(source.as_bytes()).unwrap_or_else(|reason| panic!("{reason}"));
    let field = Field::of(&shape);
    places.map(|place| field.distance(place))
}

/// The line a lathe's outline is closed along was a wall to `shell`: every vase had a rod
/// down its middle.
#[test]
fn a_hollow_lathe_has_nothing_down_its_middle() {
    let vase = "[part.vase]\nlathe = [[0, 0], [0.2, 0], [0.1, 0.4], [0, 0.4]]\nshell = 0.02\n";
    let [middle, floor, above] = distances(vase, [[0.0, 0.2, 0.0], [0.0, 0.01, 0.0], [0.0, 0.021, 0.0]]);
    // The way to the slanted wall, less the wall.
    let wall = 0.15 * 0.4 / (0.1f64 * 0.1 + 0.4 * 0.4).sqrt() - 0.02;
    assert!((middle - wall).abs() < 1e-9 && floor < 0.0 && above > 0.0, "{middle} {floor} {above}");
}

/// The wall was as much thicker as the change drew the part out at its steepest.
#[test]
fn a_wall_is_as_thick_as_its_shell_says_under_every_change() {
    let part = |change: &str| format!("[part.a]\nbox = [0.4, 0.3, 0.4]\nshell = 0.02\n{change}\n");
    // Up through the floor, and out through a side at the height that stays where it was.
    let floor = [[0.0, -0.1301, 0.0], [0.0, -0.1299, 0.0]];
    let side = [[0.1801, 0.0, 0.0], [0.1799, 0.0, 0.0]];
    for (change, places) in [
        ("", floor),
        ("taper = 0.5", floor),
        ("taper = 2", floor),
        ("twist = 90", floor),
        ("twist = 90", side),
        ("bend = 60", side),
        ("bend = -200", side),
    ] {
        let [wall, hollow] = distances(&part(change), places);
        assert!(wall < 0.0 && hollow > 0.0, "{change}: {wall} {hollow}");
    }
}

#[test]
fn a_bend_turns_a_part_by_its_degrees_a_metre_toward_its_own_x() {
    // A metre long at 90 degrees a metre: each half is an eighth of a circle of 2/PI m.
    let (radius, half) = (std::f64::consts::FRAC_2_PI, std::f64::consts::FRAC_1_SQRT_2);
    let (aside, up) = (radius * (1.0 - half), radius * half);
    let stick = |more: &str| format!("[part.a]\ncapsule = [0.03, 1.0]\n{more}\n");
    for (more, [x, z]) in [
        ("bend = 90", [aside, 0.0]),
        ("bend = -90", [-aside, 0.0]),
        // Its own x is the model's -z.
        ("bend = 90\nturn = [0, 90, 0]", [0.0, -aside]),
    ] {
        let on = distances(&stick(more), [[x, up, z], [x, -up, z], [0.03, 0.0, 0.0], [-0.03, 0.0, 0.0]]);
        assert!(on.iter().all(|d| d.abs() < 1e-9), "{more}: {on:?}");
    }
    // A whole turn closes a ring, with nothing between its ends and nothing in its middle.
    let circle = 0.5 / std::f64::consts::PI;
    let ring = "[part.a]\ncylinder = [0.03, 1.0]\nbend = 360\n";
    let [seam, middle] = distances(ring, [[2.0 * circle, 0.001, 0.0], [circle, 0.0, 0.0]]);
    assert!(seam < 0.0 && (middle - circle + 0.03).abs() < 1e-9, "{seam} {middle}");
}

#[test]
fn a_twist_turns_a_part_by_its_degrees_a_metre_as_its_turn_would() {
    let part = "[part.a]\nbox = [0.4, 1, 0.1]\ntwist = 90\n";
    for y in [-0.4, 0.0, 0.3] {
        let turn = super::turned([0.0, 90.0 * y, 0.0]);
        let [side, end] = [[0.0, y, 0.05], [0.2, y, 0.0]].map(|p| super::apply(&turn, p));
        assert!(distances(part, [side, end]).iter().all(|d| d.abs() < 1e-9), "{y}");
    }
}

/// A corner beside a shallow edge was put near it and faced half way over it, and one moved
/// along a hard edge faced as the other side: flat bands and flat sides were streaked.
#[test]
fn a_corner_on_an_edge_is_on_it_and_faces_as_its_triangle_does() {
    // All flat along their height, and no two sides meet at under 25 degrees.
    let vase = "[part.a]\nlathe = [[0, 0], [0.09, 0], [0.16, 0.12], [0.17, 0.22], [0.09, 0.36], [0.07, 0.42], [0.09, 0.46], [0, 0.46]]\n";
    let hood = "[part.a]\nbox = [0.4, 0.3, 0.4]\nat = [0, 0.15, 0]\ntaper = 0.5\nshell = 0.02\n[part.open]\nbox = [0.6, 0.6, 0.6]\nat = [0, 0.15, 0.3]\nop = \"cut\"\n";
    for source in [vase, hood] {
        let (gltf, _) = read("a.shape.toml", format!("detail = 0.006\n{source}").as_bytes()).unwrap();
        let drawn = &gltf.meshes[0].primitives[0];
        let (mut all, mut off) = (0.0, 0.0);
        for three in drawn.indices[..drawn.levels[0].0].chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|nth| drawn.positions[three[nth] as usize].map(f64::from));
            let twice = cross(sub(b, a), sub(c, a));
            let (area, face) = (dot(twice, twice).sqrt() / 2.0, unit(twice).expect("a triangle has an area"));
            all += area;
            if three.iter().any(|at| dot(face, drawn.normals[*at as usize].map(f64::from)) < 0.97) {
                off += area;
            }
        }
        assert!(off < 0.003 * all, "{off} of {all} square metres face away from their corners in\n{source}");
    }
}

#[test]
fn a_cut_takes_away_and_an_intersect_keeps_what_both_hold() {
    let whole = "detail = 0.02\n[part.a]\nbox = [0.4, 0.4, 0.4]\n";
    let cut = format!("{whole}[part.b]\nbox = [0.4, 0.4, 0.4]\nat = [0.2, 0.2, 0.2]\nop = \"cut\"\n");
    let both = format!("{whole}[part.b]\nbox = [0.4, 0.4, 0.4]\nat = [0.2, 0.2, 0.2]\nop = \"intersect\"\n");
    let (low, high) = bounds(&cooked(&cut));
    assert!(low.iter().all(|x| (x + 0.2).abs() < 1e-4) && high.iter().all(|x| (x - 0.2).abs() < 1e-4));
    assert!(triangles(&cooked(&cut)) > 12, "the corner is cut away");
    let (low, high) = bounds(&cooked(&both));
    assert!(low.iter().all(|x| x.abs() < 1e-4) && high.iter().all(|x| (x - 0.2).abs() < 1e-4));
}

#[test]
fn the_same_text_cooks_to_the_same_bytes_and_a_mirror_is_the_same_both_sides() {
    let source = "detail = 0.02\n[bone.root]\nat = [0, 0, 0]\n[part.body]\nsphere = [0.2, 0.15, 0.3]\n[part.arm]\ncapsule = [0.05, 0.3]\nat = [0.2, 0.05, 0.1]\nturn = [0, 0, 70]\nmirror = \"x\"\nblend = 0.04\ncolor = 0x3060c0\n";
    let cook = || crate::cook_uncached("a.shape.toml", source.as_bytes(), "desktop", &none).unwrap().unwrap();
    assert_eq!(cook(), cook());
    let (low, high) = bounds(&cooked(source));
    assert!((low[0] + high[0]).abs() < 1e-6, "{low:?} {high:?}");
}

/// A file of `fixtures/sculpt/art`, held here so a machine with no files (wasm32) has it.
macro_rules! sample {
    ($name:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/sculpt/art/", $name))
    };
}

/// The bytes are the text's alone: these sums are the same on arm64, x86-64 and wasm32. The
/// gate runs the first. A change that moves one raises `version` in `importers/shape.toml`
/// and is run on the other two, by `cargo test -p frost_assets --lib shape --target` with
/// `x86_64-apple-darwin` (Rosetta runs it), and with `wasm32-unknown-emscripten` under
///
/// ```sh
/// export CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_RUNNER=node
/// export CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_LINKER=em++
/// export CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_RUSTFLAGS="-C link-arg=-sALLOW_MEMORY_GROWTH=1 \
///   -C link-arg=-sSTACK_SIZE=8MB -C link-arg=-sERROR_ON_UNDEFINED_SYMBOLS=0"
/// export CXXFLAGS_wasm32_unknown_emscripten="-fno-strict-float-cast-overflow -sSUPPORT_LONGJMP=wasm"
/// ```
#[test]
fn a_shape_cooks_to_the_bytes_it_always_did_on_every_architecture() {
    let beside = |name: &str| match name {
        "fox.rig.toml" => Ok(sample!("fox.rig.toml").to_vec()),
        "dog.gltf" => Ok(sample!("dog.gltf").to_vec()),
        _ => Err(format!("no file {name}")),
    };
    let sum = |name: &str, source: &[u8]| {
        crate::sha256::sha256(&crate::cook_uncached(name, source, "desktop", &beside).unwrap().unwrap())
    };
    // Every solid under every change, joined and copied every way, as one sum of theirs.
    let mut all = String::new();
    for solid in EVERY_SOLID {
        for change in EVERY_CHANGE {
            let source = format!("detail = 0.03\ntriangles = 1500\n{}", joined(solid, change));
            all += &sum("a.shape.toml", source.as_bytes());
        }
    }
    let sums = [
        ("lantern", sum("lantern.shape.toml", sample!("lantern.shape.toml"))),
        ("fox", sum("fox.shape.toml", sample!("fox.shape.toml"))),
        ("rover", sum("rover.shape.toml", sample!("rover.shape.toml"))),
        ("every solid and change", crate::sha256::sha256(all.as_bytes())),
    ];
    let kept = [
        ("lantern", "sha256:48f5b474b52b38599628dcda550e09a4dabfd8898af2e1ecb105605470d45996"),
        ("fox", "sha256:392a78c188339ad67096d8913144e4b892c97835e5dfbe6d584cc323c8ff1b04"),
        ("rover", "sha256:9c9ecc193101363d960e2677a9d67b04c6be2261b26ca41b5e7abe0f5f5682b9"),
        ("every solid and change", "sha256:8bd8153f4e8eee7f7ea74f0e58bdb5ed215297dc39616e99fa4dc65e18a385da"),
    ];
    assert_eq!(sums.each_ref().map(|(name, sum)| (*name, sum.as_str())), kept);
}

#[test]
fn a_budget_is_kept_and_the_coarser_levels_draw_from_the_same_vertices() {
    let model = cooked("triangles = 600\n[part.ball]\nsphere = 0.5\n[part.horn]\ncone = [0.2, 0, 0.6]\nat = [0, 0.6, 0]\nblend = 0.1\n");
    let primitive = &model.meshes[0].primitives[0];
    let counts: Vec<u32> = primitive.levels.iter().map(|level| level.count / 3).collect();
    assert_eq!(counts, [600, 300, 150]);
    assert!(primitive.levels.windows(2).all(|pair| pair[0].error <= pair[1].error));
    let most = primitive.indices.iter().max().unwrap();
    assert!((*most as usize) < primitive.vertex_count());
    // The model of a level alone, as a player draws it.
    let coarser = model.level(1).unwrap();
    assert_eq!(triangles(&coarser), 300);
    assert_eq!(coarser.meshes[0].primitives[0].vertices, primitive.vertices);
    assert_eq!(cooked("[part.a]\nbox = [1, 1, 1]\n").level(1), None, "a box has nothing coarser");
}

#[test]
fn parts_are_painted_by_colour_and_by_material() {
    let model = cooked(
        "detail = 0.02\n[material.iron]\ncolor = 0x404040\nmetal = 1.0\nrough = 0.4\n[material.lamp]\ncolor = 0xffcc66\nglow = 2.0\n[part.a]\nbox = [0.4, 0.4, 0.4]\ncolor = 0xff0000\n[part.b]\nbox = [0.2, 0.2, 0.2]\nat = [0.3, 0, 0]\nmaterial = \"iron\"\n[part.c]\nsphere = 0.1\nat = [-0.3, 0, 0]\nmaterial = \"lamp\"\n",
    );
    let names: Vec<&str> = model.materials.iter().map(|material| material.name.as_str()).collect();
    assert_eq!(names, ["shape", "iron", "lamp"]);
    assert_eq!((model.materials[1].metallic, model.materials[1].roughness), (1.0, 0.4));
    assert_eq!(model.materials[2].emissive_strength, 2.0);
    assert!(model.materials[2].emissive[0] > 0.9);
    // The plain material's part is red in every corner: COLOR_0, linear.
    let plain = model.meshes[0].primitives.iter().find(|primitive| primitive.material == Some(0)).unwrap();
    let colours = plain.extras.iter().find(|extra| extra.name == "COLOR_0").unwrap();
    assert!(colours.values.chunks(4).all(|c| c[0] > 0.99 && c[1] < 0.01 && c[2] < 0.01 && c[3] == 1.0));
}

/// The three places and colours of every triangle of a model's levels, one after another.
fn painted(model: &Model) -> Vec<[(V3, [f32; 3]); 3]> {
    let mut found = Vec::new();
    for primitive in model.meshes.iter().flat_map(|mesh| &mesh.primitives) {
        let colours = &primitive.extras.iter().find(|extra| extra.name == "COLOR_0").unwrap().values;
        for three in primitive.indices.chunks(3) {
            found.push([0, 1, 2].map(|nth| {
                let at = three[nth] as usize;
                let bytes = &primitive.vertices[at * crate::mesh::VERTEX..];
                let place = [0, 1, 2]
                    .map(|axis| f64::from(f32::from_le_bytes(bytes[axis * 4..][..4].try_into().unwrap())));
                (place, [0, 1, 2].map(|part| colours[at * 4 + part]))
            }));
        }
    }
    found
}

/// The area of the first level's triangles that are red, then blue; every triangle of every
/// level is one of them alone.
fn red_and_blue(source: &str) -> [f64; 2] {
    let model = cooked(source);
    let mut areas = [0.0; 2];
    for (at, three) in painted(&model).iter().enumerate() {
        let blue = usize::from(three[0].1[2] > 0.5);
        let one = [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]][blue];
        assert!(three.iter().all(|(_, colour)| *colour == one), "{three:?} is of two colours in\n{source}");
        if at < triangles(&model) {
            let [a, b, c] = three.map(|(place, _)| place);
            let twice = cross(sub(b, a), sub(c, a));
            areas[blue] += dot(twice, twice).sqrt() / 2.0;
        }
    }
    areas
}

/// A cell whose planes met outside it had its corner moved into it along one of them and off
/// the others: a slanted edge was notched.
#[test]
fn a_corner_is_on_the_surface_where_the_planes_of_its_cell_meet_outside_it() {
    let shape =
        text::read(b"detail = 0.006\n[part.a]\nbox = [0.4, 0.3, 0.4]\nat = [0, 0.15, 0]\ntaper = 0.5\n");
    let shape = shape.unwrap();
    let field = Field::of(&shape);
    let raw = contour::contour(&field, 0.006).unwrap();
    let far = raw.points.iter().map(|point| field.distance(*point).abs()).fold(0.0, f64::max);
    assert!(far < 0.1 * 0.006, "{far} m from the surface");
}

/// Thinning took the corners off the line between two flush parts, which left one smear or
/// one colour of them.
#[test]
fn flush_parts_keep_the_line_between_their_colours() {
    let one = |name: &str, x: f64, colour: &str| {
        format!("[part.{name}]\nbox = [0.4, 0.2, 0.4]\nat = [{x}, 0, 0]\ncolor = {colour}\n")
    };
    let three = one("a", -0.4, "0xff0000") + &one("b", 0.0, "0x0000ff") + &one("c", 0.4, "0xff0000");
    let [red, blue] = red_and_blue(&format!("detail = 0.02\n{three}"));
    // Each its two flats and two sides; the red ones an end each too.
    assert!((blue - 0.48).abs() < 1e-3 && (red - 1.12).abs() < 1e-3, "{red} {blue}");
}

/// A thinned triangle's colour was asked a little way into it, where it cuts under what
/// stands on it: a rivet's brass ran up the iron beside it.
#[test]
fn a_part_that_stands_on_another_leaves_no_colour_on_it() {
    let source = "detail = 0.012\ntriangles = 700\n[part.base]\ncylinder = [0.3, 0.2]\ncolor = 0xff0000\n[part.rivet]\nsphere = 0.035\nat = [0.29, 0.03, 0]\ncolor = 0x0000ff\nrepeat = { count = 10, around = \"y\" }\n";
    let [red, blue] = red_and_blue(source);
    assert!(red > 0.8 && blue > 0.03, "{red} {blue}");
}

/// Each move of a thinning may turn a triangle a little, and many turned one right round: a
/// bright needle under a fox's belly.
#[test]
fn no_triangle_turns_away_from_the_surface_it_stands_for() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/sculpt/art/fox.shape.toml");
    let shape = text::read(&std::fs::read(path).unwrap()).unwrap();
    let field = Field::of(&shape);
    let raw = contour::contour(&field, field.detail()).unwrap();
    let face = |three: [u32; 3]| {
        let ([a, b, c], _) = raw.places(three);
        unit(cross(sub(b, a), sub(c, a)))
    };
    let (fans, kinds) = (raw.fans(), vec![Kind { slot: 0, paint: None }; raw.triangles.len()]);
    let mut thinner = Thinner::new(&raw, &fans, &kinds);
    for most in [4000, 2000, 1000, 200] {
        thinner.thin(most, 0.0);
        let left = thinner.left();
        assert!(left.len() <= most, "{} of {most}", left.len());
        for (three, _) in left {
            let now = face(three).expect("a triangle has an area");
            for corner in three {
                let first = fans[corner as usize].iter().filter_map(|at| face(raw.triangles[*at as usize]));
                let nearest = first.map(|was| dot(was, now)).fold(-1.0, f64::max);
                assert!(nearest > 0.29, "{three:?} faces {now:?}, {nearest} from the surface at {corner}");
            }
        }
    }
}

#[test]
fn bones_are_a_rig_and_a_smooth_join_shares_its_corners_between_two() {
    let model = cooked(
        "detail = 0.03\n[bone.hips]\nat = [0, 0, 0]\n[bone.\"arm.l\"]\nat = [0.3, 0, 0]\nparent = \"hips\"\nmirror = \"x\"\n[socket.grip]\nat = [0.7, 0, 0]\nbone = \"arm.l\"\n[part.body]\nsphere = 0.3\nbone = \"hips\"\n[part.arm]\ncapsule = [0.08, 0.5]\nat = [0.45, 0, 0]\nturn = [0, 0, 90]\nblend = 0.1\nmirror = \"x\"\nbone = \"arm.l\"\n",
    );
    let rig = model.rig.as_ref().expect("a shape with bones has a rig");
    let names: Vec<&str> = rig.nodes.iter().map(|node| node.name.as_str()).collect();
    assert_eq!(names, ["hips", "arm.l", "arm.r", "grip", "thing"]);
    assert_eq!(rig.nodes[2].parent, Some(0));
    assert_eq!(rig.nodes[3].parent, Some(1), "a socket hangs from its bone");
    assert_eq!(rig.skins[0].joints, [0, 1, 2]);
    let primitive = &model.meshes[0].primitives[0];
    let stream = |name: &str| &primitive.extras.iter().find(|extra| extra.name == name).unwrap().values;
    let (joints, weights) = (stream("JOINTS_0"), stream("WEIGHTS_0"));
    let (mut shared, mut left, mut right) = (0, 0, 0);
    for (at, (joints, weights)) in joints.chunks(4).zip(weights.chunks(4)).enumerate() {
        assert!((weights.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        let x = f32::from_le_bytes(primitive.vertices[at * crate::mesh::VERTEX..][..4].try_into().unwrap());
        shared += usize::from(weights[1] > 0.05);
        // The far end of each arm is its own bone's alone: the copy across x, the twin's.
        if x > 0.6 {
            left += 1;
            assert_eq!((joints[0], weights[0]), (1.0, 1.0));
        }
        if x < -0.6 {
            right += 1;
            assert_eq!((joints[0], weights[0]), (2.0, 1.0));
        }
    }
    assert!(shared > 0 && left > 0 && right > 0, "{shared} {left} {right}");
}

/// A bone, part or socket called "a.b" was refused as a key `b` of one called "a", and a
/// material called "shape" was never found.
#[test]
fn a_name_may_have_dots_and_be_any_word() {
    let shape = text::read(
        b"[bone.leg.l]\nat = [0.1, 0.4, 0]\nparent = \"hips\"\nmirror = \"x\"\n[bone.leg.l.shin]\nat = [0.1, 0.2, 0]\nparent = \"leg.l\"\n\
          [bone.hips]\nat = [0, 0.5, 0]\n[bone.\"FrontLeg.01.L\"]\nat = [0, 0, 0]\n[bone.FrontLeg.02.L]\nat = [0, 0, 0]\n\
          [material.shape]\ncolor = 0xff0000\n[socket.hand.l]\nat = [0, 0, 0]\nbone = \"leg.r\"\n\
          [part.wheel]\ncylinder = [0.2, 0.1]\nmaterial = \"shape\"\n[part.wheel.repeat]\ncount = 4\nstep = [1, 0, 0]\n\
          [part.wheel.hub]\nsphere = 0.1\nin = \"wheel\"\n",
    )
    .unwrap_or_else(|reason| panic!("{reason}"));
    let bones: Vec<(&str, Option<usize>)> =
        shape.bones.iter().map(|bone| (bone.name.as_str(), bone.parent)).collect();
    assert_eq!(
        bones,
        [
            ("leg.l", Some(3)),
            ("leg.r", Some(3)),
            ("leg.l.shin", Some(0)),
            ("hips", None),
            ("FrontLeg.01.L", None),
            ("FrontLeg.02.L", None)
        ]
    );
    let parts: Vec<(&str, Option<usize>)> =
        shape.parts.iter().map(|part| (part.name.as_str(), part.inside)).collect();
    assert_eq!(parts, [("wheel", None), ("wheel.hub", Some(0))]);
    assert_eq!(shape.parts[0].repeat, Some(super::Repeat::Line { count: 4, step: [1.0, 0.0, 0.0] }));
    assert_eq!(shape.paints[shape.parts[0].paint].slot, 1, "the file's own material, not the plain one");
    assert_eq!((shape.sockets[0].name.as_str(), shape.sockets[0].bone), ("hand.l", Some(1)));
}

#[test]
fn a_rig_file_beside_a_shape_is_named_after_it() {
    assert_eq!(crate::rig::file::beside_name("art/fox.shape.toml").as_deref(), Some("fox.rig.toml"));
    assert_eq!(crate::rig::file::beside_name("art/fox.glb").as_deref(), Some("fox.rig.toml"));
}

#[test]
fn what_is_wrong_is_refused_with_its_code_its_line_and_what_to_write() {
    let cases = [
        ("[part.a]\nbox = [1, 1, 1]\ncolour = 0xff0000\n", "E0610", "line 3", "Did you mean `color`?"),
        ("[part.a]\nbox = [1, 1]\n", "E0610", "line 2", "Write `box = [0.4, 0.3, 0.2]`"),
        ("[part.a]\nat = [1, 1, 1]\n", "E0610", "line 1", "`box = [0.4, 0.3, 0.2]`"),
        ("[part.a]\nsphere = 0.1\nround = 0.01\n", "E0610", "line 3", "Take `round` out"),
        ("[part.a\nsphere = 0.1\n", "E0610", "line 1", "not TOML"),
        ("[part.a]\ncapsule = [0.1, 2]\nbend = -300\n", "E0610", "line 3", "Write `bend = -180`"),
        (
            "[part.a]\nbox = [1, 1, 1]\nbone = \"hip\"\n[bone.hips]\nat = [0, 0, 0]\n",
            "E0611",
            "line 3",
            "Write \"hips\"",
        ),
        ("[part.a]\nbox = [1, 1, 1]\nmaterial = \"iron\"\n", "E0611", "line 3", "Add `[material.iron]`"),
        ("[part.a]\nsphere = 0.1\nin = \"b\"\n", "E0611", "line 3", "Write \"a\""),
        ("[parts.a]\nbox = [1, 1, 1]\n", "E0610", "line 1", "Did you mean `part`?"),
        ("[part.a]\nbox = [1, 1, 1]\n[part.a.repeat.b]\ncount = 2\n", "E0610", "line 3", "Its keys: count"),
        // What the author wrote as a value is one, and a name written two ways is one name.
        ("[bone.leg]\nat = [0, 0, 0]\nl = { at = [0, 0, 0] }\n", "E0610", "line 3", "Its keys: at, parent"),
        (
            "[bone.\"leg.l\"]\nat = [0, 0, 0]\n[bone.leg.l]\nat = [0, 0, 0]\n",
            "E0610",
            "line 3",
            "Name one of them otherwise",
        ),
        ("detail = 0.001\n[part.a]\nbox = [1, 1, 1]\n", "E0612", "cells", "Write `detail = "),
        ("detail = 0.5\n[part.a]\nsphere = 0.1\n", "E0612", "no surface", "Write a smaller `detail`"),
    ];
    for (source, code, line, fix) in cases {
        let reason = refused(source);
        assert_eq!(refusal_code(&reason), code, "{reason}");
        assert!(reason.contains(line) && reason.contains(fix), "{reason}");
    }
    assert!(read("a.shape.toml", b"").is_err(), "a file with no part is refused");
}

/// Four rows of 64, each `in` the last, were 16.8 million solids a question, asked for hours,
/// and a chain of some thousand parts ran the stack out.
#[test]
fn a_shape_whose_cook_would_never_end_is_refused_before_it_starts() {
    let within = |parts: usize, more: &str| {
        let one = |at: usize| match at {
            0 => format!("[part.p0]\nsphere = 0.1\n{more}"),
            _ => format!("[part.p{at}]\nsphere = 0.1\n{more}in = \"p{}\"\n", at - 1),
        };
        (0..parts).map(one).collect::<String>()
    };
    let row = "repeat = { count = 64, step = [0, 0, 0.001] }\n";
    for (source, said) in [
        (within(4, row), "the shape makes 17043520 solids, each copy counted (part \"p0\" on line 1"),
        (within(5000, ""), "the shape makes a chain of 17 parts by `in`, down to part \"p16\" on line 48"),
        (within(17, ""), "Write it `in` a part nearer the first"),
        (within(9, &format!("{row}mirror = \"xyz\"\n")), "Write a smaller `count`"),
    ] {
        let reason = refused(&source);
        assert_eq!(refusal_code(&reason), "E0612", "{reason}");
        assert!(reason.contains(said), "{reason}");
    }
    assert!(text::read(within(16, "").as_bytes()).is_ok(), "sixteen deep is read");
}

/// A place past what the sums can tell apart made an axis of no cells, which the limit let by
/// and the grid could not hold, or a mesh that was thinned for hours; and a size whose square
/// is no number belonged to none of its part's copies.
#[test]
fn a_number_of_any_size_ends_in_a_model_or_a_refusal() {
    for (size, at) in [("1e18, 1, 1", "0, 1e20, 0"), ("1, 1, 1", "1e18, 0, 0"), ("1, 1, 1", "0, 0, 1e12")] {
        let reason = refused(&format!("detail = 1\n[part.a]\nbox = [{size}]\nat = [{at}]\n"));
        assert_eq!(refusal_code(&reason), "E0612", "{reason}");
        assert!(reason.contains("nearer the origin"), "{reason}");
    }
    let keys = [
        "box = [N, 1, 1]",
        "sphere = N",
        "sphere = [1, N, 1]",
        "capsule = [N, 1]",
        "capsule = [0.1, N]",
        "cylinder = [N, 1]",
        "cone = [1, N, 1]",
        "torus = [N, 0.1]",
        "wedge = [1, N, 1]",
        "lathe = [[0, 0], [N, 0], [0.5, 1]]",
        "extrude = [[0, 0], [N, 0], [0, 1]]\nheight = 1",
        "tube = [[0, 0, 0], [0, N, 1]]\nradius = 0.3\ncap = \"flat\"",
        "tube = [[0, 0, 0], [0, 1, 1]]\nradius = N",
        "at = [0, N, 0]",
        "turn = [N, 0, 0]",
        "round = N",
        "shell = N",
        "taper = N",
        "twist = N",
        "bend = N",
        "blend = N",
        "repeat = { count = 3, step = [0, N, 0] }",
        "repeat = { count = 3, around = \"y\", centre = [N, 0, 0] }",
    ];
    for key in keys {
        for number in
            ["1e-300", "1e-30", "1e-9", "-1e-9", "1e5", "1e9", "-1e18", "1e160", "1.7e308", "1e400", "nan"]
        {
            let said = key.replace('N', number);
            let own =
                if SOLIDS.iter().any(|solid| said.starts_with(solid)) { "" } else { "box = [1, 1, 1]\n" };
            let whole = "detail = 0.1\n[part.whole]\nbox = [1, 1, 1]\n";
            for source in [
                format!("detail = 0.1\n[part.a]\n{own}{said}\n"),
                format!("{whole}[part.a]\n{own}{said}\nop = \"cut\"\n"),
            ] {
                let cook =
                    || crate::cook_uncached("a.shape.toml", source.as_bytes(), "desktop", &none).unwrap();
                match std::panic::catch_unwind(cook) {
                    Ok(Ok(blob)) => assert!(Model::from_bytes(&blob).is_ok(), "{source}"),
                    Ok(Err(reason)) => {
                        assert!(["E0610", "E0612"].contains(&refusal_code(&reason)), "{reason}\n{source}")
                    }
                    Err(_) => panic!("the cook stopped on\n{source}"),
                }
            }
        }
    }
}

/// Each smooth cut wrote whose surface it bared a second time, so forty of them where they
/// overlap were a million million owners.
#[test]
fn many_smooth_cuts_of_one_place_cook_as_fast_as_they_are_many() {
    let dents = |colour: &str| {
        let dent = |at: usize| {
            format!(
                "[part.d{at}]\nsphere = 0.4\nat = [{}, 0.5, 0]\nop = \"cut\"\nblend = 0.3\n{}\n",
                at as f64 * 0.001,
                colour.replace('N', &at.to_string())
            )
        };
        let cuts: String = (0..40).map(dent).collect();
        format!("detail = 0.1\n[part.block]\nbox = [1, 1, 1]\n[part.top]\nbox = [0.4, 0.2, 0.4]\nat = [0, 0.5, 0]\nblend = 0.2\ncolor = 0xff0000\n{cuts}")
    };
    let begun = std::time::Instant::now();
    assert!(triangles(&cooked(&dents(""))) > 100);
    assert!(triangles(&cooked(&dents("color = 0x0000N"))) > 100);
    assert!(begun.elapsed().as_secs_f64() < 1.0, "{:?}", begun.elapsed());
}

/// The bone of a shape with sockets and none of its own, and the node its mesh is drawn by,
/// were called what a socket was, and a thing finds each by its name.
#[test]
fn no_name_of_a_socket_or_a_bone_is_one_the_cook_gives() {
    let part = "[part.a]\nbox = [1, 1, 1]\n";
    for named in [
        "[socket.root]\nat = [0, 1, 0]\n",
        "[socket.thing]\nat = [0, 1, 0]\n",
        "[bone.thing]\nat = [0, 1, 0]\n",
    ] {
        let names: Vec<String> =
            cooked(&format!("{part}{named}")).rig.unwrap().nodes.into_iter().map(|node| node.name).collect();
        let once = names.iter().all(|name| names.iter().filter(|other| *other == name).count() == 1);
        assert!(once, "{names:?}");
    }
}

#[test]
fn about_says_what_a_shape_is_without_meshing_it() {
    let about = super::about(
        b"[bone.root]\nat = [0, 0, 0]\n[part.a]\nbox = [1.28, 0.5, 0.5]\n[part.b]\nsphere = 0.1\n",
    )
    .unwrap();
    assert_eq!((about.parts, about.bones), (vec!["a".to_owned(), "b".to_owned()], vec!["root".to_owned()]));
    assert_eq!((about.detail, about.triangles), (0.02, 4000));
}
