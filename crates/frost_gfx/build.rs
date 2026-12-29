//! Compiles the browser WebGPU backend when it is the one chosen, and tells the binary
//! that links this crate what each web backend needs at link time (as metadata, which
//! the binary's build script applies; see `links` in `Cargo.toml`).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let feature = |name: &str| std::env::var_os(format!("CARGO_FEATURE_{name}")).is_some();
    let web = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("emscripten");
    let browser = !feature("WGPU");
    if browser && !feature("WEBGPU") {
        panic!(
            "frost_gfx: no graphics backend was chosen. Enable the `wgpu` feature (the default) or `webgpu`."
        );
    }
    if browser && !web {
        panic!(
            "frost_gfx: the `webgpu` feature without `wgpu` is the browser's WebGPU and exists only on \
             the web. Build for wasm32-unknown-emscripten, or enable the `wgpu` feature."
        );
    }
    if !web {
        return;
    }
    if browser {
        #[cfg(feature = "webgpu")]
        {
            println!("cargo:rerun-if-changed=src/browser.c");
            println!("cargo:rerun-if-changed=src/browser_indirect.h");
            println!("cargo:rerun-if-changed=src/browser_cull.h");
            println!("cargo:rerun-if-changed=src/browser_module.h");
            println!("cargo:rerun-if-changed=src/browser_paint.h");
            println!("cargo:rerun-if-changed=src/browser_sprite.h");
            println!("cargo:rerun-if-changed=src/browser_quads.h");
            println!("cargo:rerun-if-changed=src/browser_sky.h");
            println!("cargo:rerun-if-changed=src/browser_glass.h");
            println!("cargo:rerun-if-changed=src/browser_mask.h");
            println!("cargo:rerun-if-changed=src/browser_lit.h");
            println!("cargo:rerun-if-changed=src/browser_shelf.h");
            println!("cargo:rerun-if-changed=src/browser_baked.h");
            println!("cargo:rerun-if-changed=src/browser_mirror.h");
            let mut build = cc::Build::new();
            // What a 2D game's player has only when it asks (`pixel`, `masks`, `3d`, 2D lights,
            // their shadows and normal maps): the C of the others leaves it out.
            for (name, define) in [
                ("PIXEL", "FROST_PIXEL"),
                ("MASKS", "FROST_MASKS"),
                ("3D", "FROST_3D"),
                ("LIGHTS2D", "FROST_LIGHTS2D"),
                ("SHADOWS2D", "FROST_SHADOWS2D"),
                ("NORMALS2D", "FROST_NORMALS2D"),
                ("BAKED", "FROST_BAKED"),
                ("MIRROR", "FROST_MIRROR"),
                ("JPEG", "FROST_JPEG"),
            ] {
                if feature(name) {
                    build.define(define, None);
                }
            }
            build
                .file("src/browser.c")
                .flag("--use-port=emdawnwebgpu")
                .warnings(true)
                .compile("frost_gfx_browser");
        }
        println!("cargo:web_link_args=--use-port=emdawnwebgpu");
    } else {
        // wgpu reaches the canvas through Emscripten's EGL, as WebGL2 and nothing older.
        println!("cargo:web_link_args=-sMIN_WEBGL_VERSION=2 -sMAX_WEBGL_VERSION=2");
        println!("cargo:rerun-if-changed=src/clip.js");
        let here = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it");
        println!("cargo:web_js_library={here}/src/clip.js");
    }
}
