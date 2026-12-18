//! What a game's model pictures take of the heap in a browser, in both web builds.
//!
//! A browser never takes back memory a page's WebAssembly has grown into, so the most a
//! game ever held at once is what it holds for good. A game's model pictures all go to
//! the graphics device before its first frame, in one turn of the page's script. The
//! WebGL2 player (wgpu) keeps a copy of each write until the work it was submitted with
//! is done, and WebGL2 says nothing is done before the script returns to the browser: so
//! every picture's copy was held at once, and the heap grew by all of them (a large 3D game's
//! reached the 2 GiB a page may have, twice the WebGPU player's). Each copy is now let
//! go as its picture is on the device.

use super::browser::*;
use super::driven::Driven;
use std::fs;

/// How many pictures the game here has, each 1024 by 1024: 4 MiB as RGBA.
const PICTURES: usize = 24;

/// A game of [`PICTURES`] boxes, each painted with a picture of its own beside its model.
fn game_with_large_pictures(folder: &Path) -> PathBuf {
    let art = folder.join("art");
    fs::create_dir_all(&art).unwrap();
    let model = fs::read_to_string(fixture("jpeg").join("art").join("box.gltf")).unwrap();
    assert!(model.contains("\"boards.jpg\""), "the box names its picture as this test knows it");
    let mut scene = String::from(
        "[camera]\nTransform = { x = 0, y = 2.2, z = 9 }\nCamera = { fov = 50 }\n\n\
         [air]\nLight = { kind = \"ambient\", color = 0xffffff, energy = 1.0 }\n",
    );
    for at in 0..PICTURES {
        // One flat colour each: a small file that is 4 MiB once decoded.
        let file = fs::File::create(art.join(format!("p{at}.png"))).unwrap();
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), 1024, 1024);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let pixel = [(at * 10) as u8, 120, 200, 255];
        let pixels: Vec<u8> = pixel.iter().copied().cycle().take(1024 * 1024 * 4).collect();
        encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
        let named = model.replace("\"boards.jpg\"", &format!("\"p{at}.png\""));
        fs::write(art.join(format!("box{at}.gltf")), named).unwrap();
        let x = (at % 8) as f32 * 1.5 - 5.25;
        let y = (at / 8) as f32 * 1.5;
        scene += &format!(
            "\n[box{at}]\nTransform = {{ x = {x}, y = {y} }}\nMesh = {{ file = \"art/box{at}.gltf\" }}\n"
        );
    }
    fs::write(folder.join("scene.toml"), scene).unwrap();
    let game = folder.join("game.toml");
    fs::write(&game, "space = \"3d\"\nscene = \"scene.toml\"\nseed = 1\n\n[window]\nsize = [480, 270]\n")
        .unwrap();
    game
}

#[test]
fn model_pictures_take_no_more_of_the_heap_in_webgl2_than_in_webgpu() {
    let test = "model_pictures_take_no_more_of_the_heap_in_webgl2_than_in_webgpu";
    if !web_allowed(test) {
        return;
    }
    let folder = scratch("web_heap");
    let out = folder.join("site");
    let game = game_with_large_pictures(&folder.join("game"));
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (port, _reports) = serve(out.clone());
    let mut heaps = Vec::new();
    for backend in ["gpu", "gl"] {
        let mut page = Driven::open(port, backend, "480x270", folder.join(format!("chrome-{backend}")));
        // After the first frames: the pictures are on the device by then.
        let said = page.run(
            "await new Promise((done) => setTimeout(done, 1500)); \
             return { backend: frost.backend, heap: Module.HEAPU8.length, step: frost.drive(true).step };",
        );
        println!("{said}");
        assert_eq!(said["backend"], serde_json::json!(backend));
        assert!(said["step"].as_u64().unwrap() > 0, "{backend}: the game plays: {said}");
        heaps.push(said["heap"].as_u64().unwrap());
    }
    let (gpu, gl) = (heaps[0], heaps[1]);
    let pictures = (PICTURES as u64) * 1024 * 1024 * 4;
    println!("heap: WebGPU {gpu}, WebGL2 {gl}; the pictures decoded are {pictures}");
    // The two players are not the same program, so their heaps differ a little; a copy of
    // every picture held at once was 96 MiB more.
    assert!(
        gl < gpu + pictures / 2,
        "the WebGL2 player's heap ({gl}) is the WebGPU player's ({gpu}) and half the pictures' {pictures} bytes more"
    );
}
