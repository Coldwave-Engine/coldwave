//! A thing scaled by a negative number is its own mirror image: a scene is drawn, drawn again
//! with every thing reflected (each placed, turned and scaled by -1 as a mirror has it), and
//! the second picture, turned round left for right, is the first. On a machine with no adapter
//! the test says so and passes without drawing.

use frost_core::{Entity, Value, World};
use frost_gfx::graph::Graph;
use frost_gfx::{Camera, Color, Gfx, GfxError, MeshData};
use frost_render::{Look, Parts, Renderer};

const SIDE: u32 = 256;

/// A sheet of `side` squares a side that rises and falls, so it is lit unevenly and has no
/// mirror image of its own; with uvs, and tangents along u. `bow` how much it is bent.
fn sheet(side: u32, bow: f32, alpha: u8) -> MeshData {
    let mut mesh = MeshData::default();
    let height = |u: f32, v: f32| bow * ((3.0 * u + v).sin() + 0.6 * (2.0 * v - 1.3 * u * u).cos());
    for (row, column) in (0..=side).flat_map(|row| (0..=side).map(move |column| (row, column))) {
        let [u, v] = [column, row].map(|n| n as f32 / side as f32);
        let step = 0.01;
        let [along, up] =
            [height(u + step, v) - height(u, v), height(u, v + step) - height(u, v)].map(|rise| rise / step);
        let one = |a: [f32; 3]| {
            let long = a.iter().map(|n| n * n).sum::<f32>().sqrt();
            a.map(|n| n / long)
        };
        mesh.positions.push([u - 0.5, v - 0.5, height(u, v)]);
        mesh.normals.push(one([-along, -up, 1.0]));
        let [x, y, z] = one([1.0, 0.0, along]);
        mesh.tangents.push([x, y, z, 1.0]);
        mesh.colors.push([(90.0 + 160.0 * u) as u8, (230.0 - 150.0 * v) as u8, 90, alpha]);
        mesh.uvs.push([u, v]);
    }
    for (row, column) in (0..side).flat_map(|row| (0..side).map(move |column| (row, column))) {
        let at = row * (side + 1) + column;
        let above = at + side + 1;
        mesh.indices.extend([at, at + 1, above + 1, at, above + 1, above]);
    }
    mesh
}

/// The same with no tangents, bent by one joint on its left and another on its right.
fn jointed(mut mesh: MeshData) -> MeshData {
    mesh.tangents.clear();
    mesh.joints = mesh.uvs.iter().map(|_| [0, 1, 0, 0]).collect();
    mesh.weights = mesh.uvs.iter().map(|uv| [1.0 - uv[0], uv[0], 0.0, 0.0]).collect();
    mesh
}

/// A picture of slopes that differ from left to right and from below to above.
fn slopes() -> Vec<u8> {
    let slope = |n: u32| if n % 8 < 5 { 200 } else { 60 };
    (0..32 * 32u32).flat_map(|at| [slope(at % 32), slope(at / 32 + 3), 220, 255]).collect()
}

/// A world and what draws it, seen as it is or in a mirror that stands along x.
struct Scene {
    world: World,
    renderer: Renderer,
    mirror: bool,
}

impl Scene {
    fn new(mirror: bool) -> Self {
        let mut world = World::new();
        world.declare(frost_core::Space::Three.transform()).unwrap();
        world.declare(frost_core::fur_schema()).unwrap();
        let mut renderer = Renderer::in_space(&mut world, false, frost_core::Space::Three).unwrap();
        renderer.set_model_picture("slopes", 32, 32, vec![slopes()]).unwrap();
        let mut scene = Self { world, renderer, mirror };
        let eye = scene.put([0.0, 0.0, 4.0], [0.0; 3]);
        scene.part(eye, "Camera", &[("fov", Value::F32(40.0))]);
        let sky = scene.put([0.0; 3], [0.0; 3]);
        let words = |word: &str| Value::Str(word.to_owned());
        scene.part(sky, "Light", &[("kind", words("ambient")), ("energy", Value::F32(0.25))]);
        let sun = scene.put([0.0; 3], [35.0, -40.0, 0.0]);
        scene.part(sun, "Light", &[("kind", words("sun")), ("shadows", Value::Bool(true))]);
        scene
    }

    fn part(&mut self, thing: Entity, part: &str, fields: &[(&str, Value)]) {
        let id = self.world.component(part).unwrap();
        self.world.insert(thing, id).unwrap();
        for (field, value) in fields {
            self.world.set(thing, id, field, value.clone()).unwrap();
        }
    }

    /// Something at `at`, turned by `turn` (degrees about y, x and z).
    fn put(&mut self, at: [f32; 3], [yaw, pitch, roll]: [f64; 3]) -> Entity {
        let thing = self.world.spawn();
        let turn = frost_core::quat::turn(yaw, pitch, roll).map(|n| n as f32);
        // What a mirror along x makes of a place and of a turn.
        let sign = if self.mirror { -1.0 } else { 1.0 };
        let fields = [
            ("x", at[0] * sign),
            ("y", at[1]),
            ("z", at[2]),
            ("qx", turn[0]),
            ("qy", turn[1] * sign),
            ("qz", turn[2] * sign),
            ("qw", turn[3]),
        ];
        self.part(thing, "Transform", &fields.map(|(field, value)| (field, Value::F32(value))));
        thing
    }

    /// One of the model `file`, scaled as the mirror says.
    fn model(&mut self, file: &str, at: [f32; 3], turn: [f64; 3], size: [f32; 3]) -> Entity {
        let thing = self.put(at, turn);
        let sign = if self.mirror { -1.0 } else { 1.0 };
        let scale = [("sx", size[0] * sign), ("sy", size[1]), ("sz", size[2])];
        self.part(thing, "Transform", &scale.map(|(field, value)| (field, Value::F32(value))));
        self.part(thing, "Mesh", &[("file", Value::Str(file.to_owned()))]);
        thing
    }

    /// The picture, turned round left for right for a mirror's.
    fn picture(&mut self, gfx: &mut Gfx) -> Vec<[u8; 4]> {
        let target = gfx.target(SIDE, SIDE).unwrap();
        let side = SIDE as f32;
        let camera = Camera { left: 0.0, right: side, bottom: 0.0, top: side };
        self.renderer.render(&self.world, gfx, &target, Color::rgb(0x223040), camera).unwrap();
        let mut picture = gfx.read(&target).unwrap().as_chunks::<4>().0.to_vec();
        if self.mirror {
            picture.chunks_mut(SIDE as usize).for_each(<[_]>::reverse);
        }
        picture
    }
}

/// What puts a scene's things in it.
type Make<'a> = &'a dyn Fn(&mut Scene);

/// How far the mirror's picture is from the scene's: how many in a thousand of its pixels are
/// more than two levels off.
fn apart(gfx: &mut Gfx, make: Make<'_>) -> f32 {
    let [mut plain, mut mirror] = [false, true].map(Scene::new);
    make(&mut plain);
    make(&mut mirror);
    let (plain, mirror) = (plain.picture(gfx), mirror.picture(gfx));
    assert!(plain.iter().any(|pixel| pixel != &plain[0]), "something is drawn");
    let off = |(a, b): (&[u8; 4], &[u8; 4])| (0..3).any(|k| a[k].abs_diff(b[k]) > 2);
    plain.iter().zip(&mirror).filter(|pair| off(*pair)).count() as f32 * 1000.0 / plain.len() as f32
}

const ALL: [f32; 3] = [2.0, 1.8, 1.4];

fn one(scene: &mut Scene, parts: Parts) -> Entity {
    scene.renderer.set_model("thing", parts);
    scene.model("thing", [0.1, 0.0, 0.0], [25.0, 15.0, 8.0], ALL)
}

#[test]
fn a_thing_scaled_by_a_negative_number_is_its_mirror_image() {
    let mut gfx = match Gfx::headless() {
        Ok(gfx) => gfx,
        Err(error @ GfxError::NoAdapter { .. }) => {
            eprintln!("SKIPPED a_thing_scaled_by_a_negative_number_is_its_mirror_image: {error}");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    let both = Look { double_sided: true, ..Look::default() };
    let see_through = Look { blend: true, ..both.clone() };
    let bumped = Look { normal: Some("slopes".to_owned()), ..Look::default() };
    let single = |look: &Look, mesh: MeshData| {
        let look = look.clone();
        move |scene: &mut Scene| {
            one(scene, vec![(mesh.clone(), look.clone())]);
        }
    };
    let bent = |scene: &mut Scene| {
        let parts = vec![(jointed(sheet(24, 0.12, 255)), Look { double_sided: true, ..Look::default() })];
        let thing = one(scene, parts);
        scene.renderer.set_posed(vec![(thing.index(), 1, "thing".to_owned())]);
        // The left as it is, the right turned toward the eye and raised.
        let turned = [[0.8, 0.0, 0.6, 0.0], [0.0, 1.0, 0.0, 0.2], [-0.6, 0.0, 0.8, 0.1]];
        let still = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
        *scene.renderer.joints_mut() = still.into_iter().chain(turned).collect();
    };
    let furry = |wet: f32| {
        move |scene: &mut Scene| {
            let thing = one(scene, vec![(sheet(24, 0.12, 255), Look::default())]);
            let fur = [("length", 0.3), ("density", 8.0), ("wet", wet), ("curl", 0.3)];
            let fur = fur.map(|(field, value)| (field, Value::F32(value)));
            scene.part(thing, frost_core::FUR, &fur);
        }
    };
    let far = |scene: &mut Scene| {
        scene
            .renderer
            .set_model("far", vec![(sheet(6, 0.12, 255), Look { double_sided: true, ..Look::default() })]);
        scene.renderer.set_levels("thing", [Some("far".to_owned()), None]);
        scene.renderer.set_lods([4.0, 0.0], 0.0, 0.1);
        one(scene, vec![(sheet(24, 0.12, 255), Look { double_sided: true, ..Look::default() })]);
    };
    let behind = |scene: &mut Scene| {
        let look = Look { double_sided: true, ..Look::default() };
        scene.renderer.set_model("thing", vec![(sheet(24, 0.12, 255), look)]);
        scene.model("thing", [0.1, 0.0, 0.0], [205.0, 15.0, 8.0], ALL);
    };
    // Between the sun and a wall.
    let shadow = |look: Look| {
        move |scene: &mut Scene| {
            scene.renderer.set_model("wall", vec![(sheet(1, 0.0, 255), Look::default())]);
            scene.model("wall", [0.0, 0.0, -1.0], [0.0; 3], [5.0, 5.0, 1.0]);
            one(scene, vec![(sheet(24, 0.2, 255), look.clone())]);
        }
    };
    let scenes: [(&str, Make<'_>); 12] = [
        ("one-sided", &single(&Look::default(), sheet(24, 0.12, 255))),
        ("two-sided", &single(&both, sheet(24, 0.12, 255))),
        ("two-sided, folded", &single(&both, sheet(24, 0.5, 255))),
        ("two-sided, from behind", &behind),
        ("see-through", &single(&see_through, sheet(24, 0.5, 120))),
        ("normal picture", &single(&bumped, sheet(24, 0.12, 255))),
        ("jointed", &bent),
        ("fur", &furry(0.0)),
        ("wet fur", &furry(1.0)),
        ("a far level", &far),
        ("a two-sided thing's shadow", &shadow(both.clone())),
        ("a one-sided thing's shadow", &shadow(Look::default())),
    ];
    let mut wrong = Vec::new();
    for cull in [false, true] {
        let mut graph = Graph::implicit_3d();
        (graph.raster.cull, graph.raster.shadows) = (cull, true);
        gfx.use_graph(&graph).unwrap();
        for (what, make) in scenes {
            let off = apart(&mut gfx, make);
            if off > 1.0 {
                wrong.push(format!("{what}, cull {cull}: {off} in a thousand pixels"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
