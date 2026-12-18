//! Meshes a script builds (`mesh.make`, `mesh.rewrite`) in a game: a collider made from
//! one is the collider made from the same triangles in a model file, bit for bit; the
//! mesh is the world's, so a seek puts it back and the checksum covers it; and what a
//! script may not build is refused in a sentence.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

/// The quarry's models (fixtures/quarry/art): a concave bowl with a wall, and a rock.
fn quarry(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/quarry/art").join(name)).unwrap()
}

/// A model's corners and its triangles' corners as the engine cooks it, which is what a
/// collider of it is made from: every primitive's whole mesh, one after another.
fn cooked(name: &str) -> (Vec<[f32; 3]>, Vec<u32>) {
    let bytes = quarry(name);
    let none = |other: &str| Err(format!("nothing beside it: {other}"));
    let blob = frost_assets::cook_uncached(name, &bytes, "desktop", &none).unwrap().unwrap();
    let model = frost_assets::Model::from_blob(blob).unwrap();
    let (mut points, mut indices) = (Vec::new(), Vec::new());
    for primitive in model.meshes.iter().flat_map(|mesh| &mesh.primitives) {
        let first = points.len() as u32;
        for vertex in primitive.vertices.chunks(frost_assets::mesh::VERTEX) {
            let number = |at: usize| f32::from_le_bytes(vertex[at * 4..at * 4 + 4].try_into().unwrap());
            points.push([number(0), number(1), number(2)]);
        }
        let whole = primitive.levels[0];
        let range = whole.first as usize..(whole.first + whole.count) as usize;
        indices.extend(primitive.indices[range].iter().map(|at| first + at));
    }
    (points, indices)
}

/// A Luau call that builds the mesh `name` of exactly these corners and triangles: each
/// 32-bit number written as the 64-bit number it is, so it comes back to the bit.
fn make(name: &str, (points, indices): &(Vec<[f32; 3]>, Vec<u32>)) -> String {
    let points: Vec<String> = points.iter().flatten().map(|n| format!("{:?}", f64::from(*n))).collect();
    let corners: Vec<String> = indices.iter().map(|at| (at + 1).to_string()).collect();
    format!(
        "    mesh.make(\"{name}\", {{ points = {{ {} }}, triangles = {{ {} }} }})\n",
        points.join(", "),
        corners.join(", ")
    )
}

/// A 3D game of the quarry's bowl and twelve rocks dropped into it, the bowl's collider
/// its triangles ("mesh") and each rock's the hull of its corners: by model files, or by
/// meshes a script built of the same corners and triangles (`built`).
fn quarry_game(built: bool) -> Vec<(String, Vec<u8>)> {
    let (bowl, rock) = if built { ("bowl", "rock") } else { ("art/bowl.gltf", "art/rock.gltf") };
    let mut scene = format!(
        "[camera]\nTransform = {{ y = 6, z = 18 }}\nCamera = {{}}\n\n[bowl]\nTransform = {{}}\nMesh = {{ file = \"{bowl}\" }}\nCollider = {{ shape = \"mesh\" }}\n"
    );
    for i in 0..12 {
        let (x, z) = (f64::from(i % 4) * 2.5 - 3.75, f64::from(i / 4) * 2.5 - 2.5);
        scene += &format!(
            "\n[rock{i}]\nTransform = {{ x = {x}, y = {}, z = {z}, turn = {{ y = {}, x = {} }}, sx = 1.3, sy = 1.1, sz = {} }}\nMesh = {{ file = \"{rock}\" }}\nCollider = {{ shape = \"hull\" }}\nBody = {{}}\n",
            5 + i % 3,
            i * 37,
            i * 23,
            if i % 4 == 0 { -1.2 } else { 1.2 },
        );
    }
    let mut script = String::from("function on_scene()\n");
    if built {
        script += &make("bowl", &cooked("bowl.gltf"));
        script += &make("rock", &cooked("rock.gltf"));
    }
    script += "end\n\nfunction step()\n    local low = math.huge\n    for i = 0, 11 do\n        low = math.min(low, get(find(\"rock\" .. i), \"Transform\", \"y\"))\n    end\n    state.lowest = low\nend\n";
    let project = "space = \"3d\"\nscene = \"s.toml\"\nscripts = [\"drop.luau\"]\n\n[window]\nsize = [64, 36]\n\n[physics]\n";
    let mut files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), scene.into_bytes()),
        ("drop.luau".to_owned(), script.into_bytes()),
    ];
    if !built {
        files.push(("art/bowl.gltf".to_owned(), quarry("bowl.gltf")));
        files.push(("art/rock.gltf".to_owned(), quarry("rock.gltf")));
    }
    files
}

fn served(files: Vec<(String, Vec<u8>)>) -> Server {
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Trusted)
}

/// Where every thing is and how it moves: the checksum of `Transform` and `Body` alone,
/// which leaves out what names the models (`Mesh.file`) and the script's meshes.
fn places(server: &mut Server) -> String {
    let reply = call(server, "world.checksum", json!({"only": ["Transform", "Body"]}));
    reply["result"]["checksum"].as_str().unwrap_or_else(|| panic!("{reply}")).to_owned()
}

#[test]
fn a_collider_made_from_a_script_s_mesh_is_the_one_made_from_the_same_triangles_in_a_model() {
    let (mut files, mut built) = (served(quarry_game(false)), served(quarry_game(true)));
    let mut seen = Vec::new();
    for _ in 0..8 {
        for server in [&mut files, &mut built] {
            let stepped = call(server, "game.step", json!({"steps": 40}));
            assert!(stepped.get("error").is_none(), "{stepped}");
        }
        let (one, other) = (places(&mut files), places(&mut built));
        assert_eq!(one, other, "the rocks went another way after {} steps", (seen.len() + 1) * 40);
        seen.push(one);
    }
    seen.dedup();
    assert!(seen.len() > 4, "the rocks fell and rolled: {seen:?}");
    // They lie in the bowl, whose bottom is at 0: none fell through it.
    let state = call(&mut built, "script.state", json!({}));
    let lowest = state["result"]["states"]["drop.luau"]["lowest"].as_f64().unwrap();
    assert!(lowest > -0.5 && lowest < 2.0, "the lowest rock lies at {lowest}");
}

/// A game whose script builds a strip and rewrites it from its step's number, and keeps
/// the step's number in `state`.
fn strip() -> Vec<(String, Vec<u8>)> {
    let project =
        "space = \"3d\"\nscene = \"s.toml\"\nscripts = [\"strip.luau\"]\n\n[window]\nsize = [64, 36]\n";
    let scene = "[camera]\nTransform = { z = 8 }\nCamera = {}\n\n[strip]\nTransform = {}\nMesh = { file = \"strip\" }\n";
    let script = r#"
local function corners(n)
    local points = {}
    for i = 0, 7 do
        for _, up in { 0.1, -0.1 } do
            table.insert(points, i - 3.5)
            table.insert(points, math.sin(i + n / 10) + up)
            table.insert(points, 0)
        end
    end
    return points
end

function on_scene()
    local triangles = {}
    for i = 0, 6 do
        local a = i * 2 + 1
        for _, corner in { a, a + 2, a + 1, a + 1, a + 2, a + 3 } do
            table.insert(triangles, corner)
        end
    end
    mesh.make("strip", { points = corners(0), triangles = triangles })
end

function step()
    state.n = (state.n or 0) + 1
    mesh.rewrite("strip", corners(state.n))
end
"#;
    vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), scene.as_bytes().to_vec()),
        ("strip.luau".to_owned(), script.as_bytes().to_vec()),
    ]
}

/// The world's checksum, or of the parts `only` names.
fn checksum(server: &mut Server, only: &[&str]) -> String {
    let asked = if only.is_empty() { json!({}) } else { json!({"only": only}) };
    let reply = call(server, "world.checksum", asked);
    reply["result"]["checksum"].as_str().unwrap_or_else(|| panic!("{reply}")).to_owned()
}

#[test]
fn a_mesh_a_script_rewrites_is_in_the_checksum_and_a_seek_puts_it_back() {
    let mut server = served(strip());
    call(&mut server, "game.step", json!({"steps": 30}));
    let (thirty, meshes) = (checksum(&mut server, &[]), checksum(&mut server, &["meshes"]));
    call(&mut server, "game.step", json!({"steps": 30}));
    assert_ne!(checksum(&mut server, &["meshes"]), meshes, "the rewrite moved the mesh's corners");
    let sought = call(&mut server, "game.seek", json!({"step": 30}));
    assert_eq!(sought["result"]["checksum"].as_str(), Some(thirty.as_str()), "{sought}");
    assert_eq!(checksum(&mut server, &["meshes"]), meshes, "the mesh is as it was at step 30");
    // Played on from there, it comes to the same moment as before.
    call(&mut server, "game.step", json!({"steps": 30}));
    let mut again = served(strip());
    call(&mut again, "game.step", json!({"steps": 60}));
    assert_eq!(checksum(&mut server, &[]), checksum(&mut again, &[]));
}

/// A game whose script runs `body` in `on_scene`.
fn building(body: &str) -> Result<Session, frost_remote::RemoteError> {
    let project = "space = \"3d\"\nscene = \"s.toml\"\nscripts = [\"b.luau\"]\n";
    let scene = "[camera]\nTransform = { z = 8 }\nCamera = {}\n";
    let script = format!("function on_scene()\n    {body}\nend\n");
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), scene.as_bytes().to_vec()),
        ("b.luau".to_owned(), script.into_bytes()),
    ];
    Session::from_files(Path::new("game.toml"), files)
}

#[test]
fn what_a_script_may_not_build_is_refused_in_a_sentence() {
    let refused = |body: &str| building(body).err().map(|error| error.to_string()).unwrap_or_default();
    let one = "points = { 0, 0, 0, 1, 0, 0, 0, 1, 0 }, triangles = { 1, 2, 3 }";
    assert!(building(&format!("mesh.make(\"ok\", {{ {one} }})")).is_ok());
    let said = refused(&format!("mesh.make(\"art/a.glb\", {{ {one} }})"));
    assert!(said.contains("a model file's name"), "{said}");
    let said = refused(&format!("mesh.make(\"box\", {{ {one} }})"));
    assert!(said.contains("built-in shape"), "{said}");
    let said = refused("mesh.make(\"t\", { points = { 0, 0, 0, 1, 0 }, triangles = { 1, 2, 3 } })");
    assert!(said.contains("not 3 a corner"), "{said}");
    let said =
        refused("mesh.make(\"t\", { points = { 0, 0, 0, 1, 0, 0, 0, 1, 0 }, triangles = { 1, 2, 4 } })");
    assert!(said.contains("names corner 4 of its 3"), "{said}");
    let said = refused(&format!("mesh.make(\"t\", {{ {one}, colors = {{ 1, 2 }} }})"));
    assert!(said.contains("3 corners and 2 colors"), "{said}");
    let said = refused(&format!("mesh.make(\"t\", {{ {one}, sides = 2 }})"));
    assert!(said.contains("was given `sides`"), "{said}");
    let said = refused(&format!("mesh.make(\"t\", {{ {one} }}); mesh.rewrite(\"t\", {{ 0, 0, 0 }})"));
    assert!(said.contains("has 3 corners, and its rewrite gives 1 corners"), "{said}");
    let said = refused("mesh.rewrite(\"none\", { 0, 0, 0 })");
    assert!(said.contains("There is no mesh \"none\""), "{said}");
}

#[test]
fn a_mesh_named_by_no_script_is_refused_with_a_code_that_says_how_to_build_it() {
    let project = "space = \"3d\"\nscene = \"s.toml\"\n";
    let scene = "[camera]\nTransform = { z = 8 }\nCamera = {}\n\n[thing]\nTransform = {}\nMesh = { file = \"road\" }\n";
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), scene.as_bytes().to_vec()),
    ];
    let said = Session::from_files(Path::new("game.toml"), files).err().map(|error| error.to_string());
    let said = said.unwrap_or_default();
    assert!(
        said.starts_with("E0438: the Mesh of entity e1.0 names the mesh \"road\", which no script built"),
        "{said}"
    );
}
