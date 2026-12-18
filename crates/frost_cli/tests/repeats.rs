//! One recording gives one picture: in one run of `frost` and in another. The game
//! is made here: a model of drooping ribbons (strips of small triangles that share
//! corners, hundreds over one another) painted with a small picture that is another
//! colour at every level, seen small, so every pixel reads it between two of its levels.
//! On an Apple card that read differed from frame to frame, in 140 to 195 pixels of this
//! tree, while a fragment function that could discard a pixel drew it; a part with no
//! mask is now drawn by one that cannot (`frost_gfx`'s `run/masks.rs`, and its own test
//! of the same tree in one process, `tests/draw/repeats.rs`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Numbers that are the same every run: a multiply and an add, the top bits given.
struct Chance(u64);
impl Chance {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next()
    }
}

/// A PNG 64 pixels a side of squares of 16, 4 and 2 pixels, each a colour of its own,
/// added up: no two of its levels are one colour anywhere.
fn squares() -> Vec<u8> {
    let (side, mut chance) = (64usize, Chance(9));
    let mut pixels = vec![0u8; side * side * 3];
    for size in [16, 4, 2] {
        let cells = side / size;
        let colours: Vec<[u8; 3]> =
            (0..cells * cells).map(|_| std::array::from_fn(|_| (chance.next() * 85.0) as u8)).collect();
        for (at, pixel) in pixels.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let colour = colours[(at / side / size) * cells + (at % side) / size];
            pixel.iter_mut().zip(colour).for_each(|(value, more)| *value += more);
        }
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, side as u32, side as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
    bytes
}

/// A binary glTF of 400 ribbons that arc out of a crown and droop, each 12 quads that
/// share their corners, narrowing to its tip: 9,600 triangles, both sides drawn, painted
/// with `squares`.
fn ribbons() -> Vec<u8> {
    let (mut chance, mut corners, mut indices) = (Chance(5), Vec::<[f32; 8]>::new(), Vec::<u32>::new());
    for _ in 0..400 {
        let turn = chance.between(0.0, std::f32::consts::TAU);
        let (near, top, long) =
            (chance.between(0.1, 0.5), chance.between(4.0, 6.0), chance.between(2.0, 4.5));
        let (wide, twist) = (chance.between(0.05, 0.16), chance.between(-1.0, 1.0));
        let (u, v) = (chance.between(0.0, 0.9), chance.between(0.0, 0.6));
        let (du, dv) = (chance.between(0.02, 0.08), chance.between(0.1, 0.4));
        let (out, base) = ([turn.cos(), turn.sin()], corners.len() as u32);
        for k in 0..=12u32 {
            let t = k as f32 / 12.0;
            let far = near + 3.0 * (t * 2.2).min(1.57).sin();
            let y = top + 1.2 * (t * 3.0).sin() - long * t * t * 1.6;
            let side = turn + twist * t * 0.6;
            let half = wide * (1.0 - 0.8 * t);
            for (sign, u) in [(-1.0, u), (1.0, u + du)] {
                let (x, z) =
                    (out[0] * far - side.sin() * half * sign, out[1] * far + side.cos() * half * sign);
                corners.push([x, y, z, out[0], 0.0, out[1], u, v + dv * t]);
            }
            if k < 12 {
                let b = base + 2 * k;
                indices.extend([b, b + 1, b + 3, b, b + 3, b + 2]);
            }
        }
    }
    // One buffer: places, normals, places in the picture, triangles, the picture.
    let mut buffer = Vec::new();
    let mut views = Vec::new();
    let mut part = |bytes: Vec<u8>, buffer: &mut Vec<u8>| {
        buffer.resize(buffer.len().next_multiple_of(4), 0);
        views.push(format!(
            "{{\"buffer\":0,\"byteOffset\":{},\"byteLength\":{}}}",
            buffer.len(),
            bytes.len()
        ));
        buffer.extend(bytes);
    };
    let floats = |from: usize, to: usize| -> Vec<u8> {
        corners
            .iter()
            .flat_map(|corner| corner[from..to].iter().flat_map(|value| value.to_le_bytes()))
            .collect()
    };
    part(floats(0, 3), &mut buffer);
    part(floats(3, 6), &mut buffer);
    part(floats(6, 8), &mut buffer);
    part(indices.iter().flat_map(|index| index.to_le_bytes()).collect(), &mut buffer);
    part(squares(), &mut buffer);
    buffer.resize(buffer.len().next_multiple_of(4), 0);
    let bound = |pick: fn(f32, f32) -> f32, start: f32| -> String {
        let of = |axis: usize| corners.iter().fold(start, |held, corner| pick(held, corner[axis]));
        format!("[{},{},{}]", of(0), of(1), of(2))
    };
    let (count, least, most) = (corners.len(), bound(f32::min, f32::MAX), bound(f32::max, f32::MIN));
    let mut json = format!(
        "{{\"asset\":{{\"version\":\"2.0\"}},\"scene\":0,\"scenes\":[{{\"nodes\":[0]}}],\"nodes\":[{{\"mesh\":0}}],\
         \"meshes\":[{{\"primitives\":[{{\"attributes\":{{\"POSITION\":0,\"NORMAL\":1,\"TEXCOORD_0\":2}},\"indices\":3,\"material\":0}}]}}],\
         \"materials\":[{{\"pbrMetallicRoughness\":{{\"baseColorTexture\":{{\"index\":0}},\"metallicFactor\":0}},\"doubleSided\":true}}],\
         \"textures\":[{{\"source\":0,\"sampler\":0}}],\"samplers\":[{{\"magFilter\":9729,\"minFilter\":9987}}],\
         \"images\":[{{\"bufferView\":4,\"mimeType\":\"image/png\"}}],\
         \"accessors\":[{{\"bufferView\":0,\"componentType\":5126,\"count\":{count},\"type\":\"VEC3\",\"min\":{least},\"max\":{most}}},\
         {{\"bufferView\":1,\"componentType\":5126,\"count\":{count},\"type\":\"VEC3\"}},\
         {{\"bufferView\":2,\"componentType\":5126,\"count\":{count},\"type\":\"VEC2\"}},\
         {{\"bufferView\":3,\"componentType\":5125,\"count\":{},\"type\":\"SCALAR\"}}],\
         \"bufferViews\":[{}],\"buffers\":[{{\"byteLength\":{}}}]}}",
        indices.len(),
        views.join(","),
        buffer.len()
    )
    .into_bytes();
    json.resize(json.len().next_multiple_of(4), b' ');
    let whole = 12 + 8 + json.len() + 8 + buffer.len();
    let mut glb = Vec::with_capacity(whole);
    glb.extend(b"glTF");
    glb.extend([2u32, whole as u32, json.len() as u32].iter().flat_map(|word| word.to_le_bytes()));
    glb.extend(b"JSON");
    glb.extend(json);
    glb.extend((buffer.len() as u32).to_le_bytes());
    glb.extend(b"BIN\0");
    glb.extend(buffer);
    glb
}

fn frost(args: &[&str], cache: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).env("FROST_CACHE", cache).output().unwrap()
}

/// Plays `game` to step 2 in one run of `frost` and draws that frame `times` times, each
/// picture's file named after `run`: their pixels, or None (having said why) on a machine
/// with no graphics adapter.
fn drawn_again(folder: &Path, game: &Path, run: &str, times: usize) -> Option<Vec<(String, Vec<u8>)>> {
    let shots: Vec<String> =
        (0..times).map(|at| format!("2={}", folder.join(format!("{run}-{at}.png")).display())).collect();
    let mut args = vec!["run", "--headless", "--steps", "2"];
    shots.iter().for_each(|shot| args.extend(["--shot", shot.as_str()]));
    args.push(game.to_str().unwrap());
    let output = frost(&args, &folder.join("cache"));
    let errors = String::from_utf8_lossy(&output.stderr).into_owned();
    if !output.status.success() && errors.starts_with("frost run: E0201: ") {
        eprintln!("SKIPPED: {}", errors.trim_end());
        return None;
    }
    assert!(output.status.success(), "{errors}");
    let pictures = shots.iter().map(|shot| {
        let file = shot.trim_start_matches("2=");
        let mut decoder = png::Decoder::new(std::io::BufReader::new(fs::File::open(file).unwrap()));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((frame.width, frame.height), (1280, 720));
        pixels.truncate(frame.buffer_size());
        (file.to_owned(), pixels)
    });
    Some(pictures.collect())
}

/// A folder of the test's own holding the tree and a game of `scene` that draws it.
fn tree_game(test: &str, scene: &str) -> (PathBuf, PathBuf) {
    let folder: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("tree.glb"), ribbons()).unwrap();
    fs::write(
        folder.join("game.toml"),
        "space = \"3d\"\nscene = \"scene.toml\"\n\n[window]\nsize = [1280, 720]\n",
    )
    .unwrap();
    fs::write(folder.join("scene.toml"), scene).unwrap();
    let game = folder.join("game.toml");
    (folder, game)
}

/// Fails naming the pictures of `pictures` that differ from its first, and in how many pixels.
fn all_one(pictures: &[(String, Vec<u8>)]) {
    let (name, first) = &pictures[0];
    for (other, pixels) in &pictures[1..] {
        let differ =
            first.as_chunks::<4>().0.iter().zip(pixels.as_chunks::<4>().0).filter(|(a, b)| a != b).count();
        assert_eq!(differ, 0, "{other} differs from {name} in {differ} pixels of 921,600");
    }
}

#[test]
fn a_recording_of_a_tree_of_ribbons_is_one_picture_in_one_run_and_in_the_next() {
    let scene = "[camera]\nTransform = { y = 4, z = 26 }\nCamera = { fov = 50 }\n\n[light]\nLight = { kind = \"ambient\", color = 0xffffff, energy = 1 }\n\n[near]\nTransform = { x = -5 }\nMesh = { file = \"tree.glb\" }\n\n[far]\nTransform = { x = 5, z = -8 }\nMesh = { file = \"tree.glb\" }\n";
    let (folder, game) = tree_game("frost_test_repeats", scene);
    // Two runs, each drawing the frame after step 2 three times.
    let mut pictures: Vec<(String, Vec<u8>)> = Vec::new();
    for run in ["first", "second"] {
        let Some(drawn) = drawn_again(&folder, &game, run, 3) else { return };
        pictures.extend(drawn);
    }
    // The trees are in it: thousands of colours.
    let (name, first) = &pictures[0];
    let colours: std::collections::BTreeSet<&[u8; 4]> = first.as_chunks::<4>().0.iter().collect();
    assert!(colours.len() > 1_000, "{} colours in {name}", colours.len());
    all_one(&pictures);
}

/// The first picture a run draws is the one it draws after it. Six of those trees,
/// each outlined, so a `distance` pass draws before the lit one and the trees' hulls read
/// it. A pipeline's first draws of the tree read its picture's levels otherwise at the
/// ribbons' edges: the first picture of five runs in six was 3 to 17 pixels apart from the
/// second, by up to 4 levels. A picture that is read back is now drawn again when it holds
/// such a first draw (`Gfx::drew_anew`).
#[test]
fn the_first_picture_of_a_run_of_outlined_trees_is_the_picture_drawn_after_it() {
    let mut scene = String::from(
        "[camera]\nTransform = { y = 4, z = 26 }\nCamera = { fov = 50 }\n\n[light]\nLight = { kind = \"ambient\", color = 0xffffff, energy = 1 }\n",
    );
    for (at, (x, z)) in
        [(-5, 0), (5, -8), (-12, -14), (12, -20), (0, -26), (-20, -30)].into_iter().enumerate()
    {
        scene += &format!(
            "\n[tree{at}]\nTransform = {{ x = {x}, z = {z} }}\nMesh = {{ file = \"tree.glb\" }}\nOutline = {{}}\n"
        );
    }
    let (folder, game) = tree_game("frost_test_first_picture", &scene);
    // Each run's first picture against its second: one run in six showed nothing before.
    for run in ["first", "second", "third", "fourth"] {
        let Some(drawn) = drawn_again(&folder, &game, run, 2) else { return };
        all_one(&drawn);
    }
}
