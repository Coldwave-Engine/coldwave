//! Compiles Box2D (`box2d/src`) and the one C file that calls it (`src/shim.c`), and with
//! the `3d` feature Jolt (`jolt/Jolt`) and the one C++ file that calls it (`src/jolt.cpp`),
//! and with the `nav3d` feature Recast and Detour (`recast/`) and the one C++ file that
//! calls them (`src/recast.cpp`).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/shim.c");
    println!("cargo:rerun-if-changed=box2d/VENDORED");
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let mut build = cc::Build::new();
    let mut sources: Vec<_> = std::fs::read_dir("box2d/src")
        .expect("box2d/src is part of this crate")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "c"))
        .collect();
    // A fixed order, so the library is the same bytes whatever order the folder lists.
    sources.sort();
    build.include("box2d/include").include("box2d/src");
    // The GNU dialect: Box2D's timer asks for the POSIX clock, which strict C17 hides
    // under Emscripten. Contraction is turned off by name below, not by the dialect.
    // Microsoft's compiler has no such dialect and needs none. (Not built there yet.)
    let microsoft = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    build.std(if microsoft { "c17" } else { "gnu17" }).define("NDEBUG", None).warnings(false);
    // How many Box2D worlds one program holds at once: Box2D's 128 (2,792 bytes each, kept
    // whether used or not), or with the `workers` feature, which only tools have, as many
    // as `frost sim` may make (`MOST_WORLDS` in `src/ffi.rs`; the table is set aside but
    // its pages are touched only as worlds are made). It changes no world's results.
    if std::env::var_os("CARGO_FEATURE_WORKERS").is_some() {
        build.define("B2_MAX_WORLDS", "16384");
    }
    // The same bits on every machine: a compiler may otherwise fuse `a * b + c` into one
    // instruction that rounds once, as arm64 compilers do by default. Measured: with
    // this flag an Apple arm64 build and both web builds give one checksum.
    build.flag_if_supported("-ffp-contract=off");
    // A debug build of the engine still gets an optimised Box2D, like any dependency
    // (DISCIPLINE 11). The optimisation level does not change the results.
    if var("OPT_LEVEL") == "0" {
        build.opt_level(2);
    }
    // Box2D picks NEON or SSE2 by the target, and on the web its SSE2 path, which
    // Emscripten gives as the browser's 128-bit SIMD: every browser a page lets in has it
    // (the page asks first; `docs/web-page.md`, "Which browser"). This is the engine's one
    // switch for it, on every road to a web player (`frost export`, the release's players,
    // the tests' programs), and there is no build without it. All of Box2D's paths give
    // the same bits (measured: the web tests' checksums are the native ones), so this is
    // about speed only.
    let web = var("CARGO_CFG_TARGET_OS") == "emscripten";
    if web {
        build.flag("-msimd128").flag("-msse2");
    }
    // A threaded web player (built with WebAssembly's atomics, its memory shared between
    // threads: `frost export` builds one for a game with 3D physics on threads) needs
    // every library in it compiled for that memory, and Jolt's jobs may then go to its
    // threads (`vj_space_create`).
    let threaded = web && var("CARGO_CFG_TARGET_FEATURE").split(',').any(|feature| feature == "atomics");
    if threaded {
        build.flag("-pthread");
    }
    // Box2D's solver of eight contacts at once, which it runs only on an x64 processor with
    // AVX2: clang and GCC are told so inside the file, Microsoft's compiler only by a flag,
    // and refuses the file without it. The flag is for that file alone, so that the rest
    // still runs on a processor without AVX2.
    if microsoft && var("CARGO_CFG_TARGET_ARCH") == "x86_64" {
        let eight = |path: &std::path::PathBuf| path.ends_with("contact_solver_w8.c");
        let mut alone = build.clone();
        alone.files(sources.iter().filter(|path| eight(path))).flag("/arch:AVX2");
        for object in alone.compile_intermediates() {
            build.object(object);
        }
        sources.retain(|path| !eight(path));
    }
    build.files(sources).file("src/shim.c").compile("frost_physics_box2d");
    if std::env::var_os("CARGO_FEATURE_3D").is_some() {
        jolt(web, threaded);
    }
    if std::env::var_os("CARGO_FEATURE_NAV3D").is_some() {
        recast(threaded);
    }
}

/// Recast, Detour and `src/recast.cpp`, built so that a mesh and a path are the same bits
/// on every machine: `src/recast.cpp` says what could part two machines and what is done
/// about each. What of it is done here:
fn recast(threaded: bool) {
    println!("cargo:rerun-if-changed=src/recast.cpp");
    println!("cargo:rerun-if-changed=src/recast_names.h");
    println!("cargo:rerun-if-changed=recast/VENDORED");
    let mut sources = Vec::new();
    for folder in ["recast/Recast/Source", "recast/Detour/Source"] {
        let files = std::fs::read_dir(folder).expect("recast/ is part of this crate").flatten();
        sources.extend(
            files.map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|end| end == "cpp")),
        );
    }
    sources.sort();
    let mut build = cc::Build::new();
    build.cpp(true).std("c++17").files(sources).file("src/recast.cpp");
    build.include("recast/Recast/Include").include("recast/Detour/Include");
    build.define("NDEBUG", None).warnings(false);
    // No fused multiply-add, as for Box2D and Jolt; and never fast maths, which no flag
    // here turns on.
    build.flag_if_supported("-ffp-contract=off");
    build.flag_if_supported("-fno-exceptions").flag_if_supported("-fno-rtti");
    // The C library's sort keeps no order between equals and differs between C
    // libraries: the libraries are given ours under its name. Its sine, cosine, arc
    // cosine and arc tangent differ in the last bit: the libraries are given names that
    // stop the program, and nothing we call reaches one. `src/recast_names.h` renames them,
    // put in front of every file after the C library's headers, so they are not renamed
    // inside those headers (glibc's are built from the names).
    let names = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"))
        .join("src/recast_names.h");
    let microsoft = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    build.flag(if microsoft { "/FI" } else { "-include" }).flag(names.to_str().expect("a path in UTF-8"));
    if std::env::var("OPT_LEVEL").unwrap_or_default() == "0" {
        build.opt_level(2);
    }
    if threaded {
        build.flag("-pthread");
    }
    build.compile("frost_physics_recast");
}

/// The stack a web program that steps Jolt needs, as Jolt's own web builds set it.
const STACK: &str = "-sSTACK_SIZE=1048576";

/// Every `.cpp` file under `folder`, but ObjectStream's (see `jolt/VENDORED`).
fn cpp_files(folder: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("jolt/Jolt is part of this crate").flatten() {
        let path = entry.path();
        if path.is_dir() {
            cpp_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "cpp") {
            let streams = path.parent().is_some_and(|parent| parent.ends_with("ObjectStream"));
            if !streams || path.ends_with("SerializableObject.cpp") {
                found.push(path);
            }
        }
    }
}

/// Jolt and `src/jolt.cpp`, built so that a step gives the same bits on every machine.
fn jolt(web: bool, threaded: bool) {
    println!("cargo:rerun-if-changed=src/jolt.cpp");
    println!("cargo:rerun-if-changed=src/jolt_contacts.h");
    println!("cargo:rerun-if-changed=src/jolt_jobs.h");
    println!("cargo:rerun-if-changed=src/jolt_questions.h");
    println!("cargo:rerun-if-changed=src/jolt_turns.h");
    println!("cargo:rerun-if-changed=src/jolt_joints.h");
    println!("cargo:rerun-if-changed=jolt/VENDORED");
    let mut sources = Vec::new();
    cpp_files(std::path::Path::new("jolt/Jolt"), &mut sources);
    sources.sort();
    let mut build = cc::Build::new();
    build.cpp(true).std("c++17").files(sources).file("src/jolt.cpp").include("jolt");
    // Each of these must be the same for Jolt and for jolt.cpp, which one build gives:
    // Jolt checks at start that its caller was compiled with its own settings.
    // JPH_CROSS_PLATFORM_DETERMINISTIC: Jolt's own promise of the same bits everywhere
    // (no fused multiply-add, its own sine and cosine, sums in a fixed order).
    // JPH_OBJECT_LAYER_BITS=32: a layer is the collider's 16 layer and 16 mask bits.
    build.define("JPH_CROSS_PLATFORM_DETERMINISTIC", None).define("JPH_OBJECT_LAYER_BITS", "32");
    build.define("NDEBUG", None).warnings(false);
    // As Jolt's own build does for a deterministic library: no contraction, and neither
    // exceptions nor run-time types (Jolt uses its own). Not `-ffp-model=precise`, which
    // in Clang turns contraction back on: measured, an arm64 build then parts from the
    // web build in the first steps of a pile of boxes.
    build.flag_if_supported("-ffp-contract=off");
    build.flag_if_supported("-fno-exceptions").flag_if_supported("-fno-rtti");
    let opt = std::env::var("OPT_LEVEL").unwrap_or_default();
    if opt == "0" {
        build.opt_level(2);
    }
    // On the web, 128-bit SIMD, as for Box2D: Jolt's SSE4.2 paths, which Emscripten gives
    // as the browser's SIMD. The same bits as without (measured: a 3D game of 5,241
    // bodies in a browser at steps 300 to 3,100, and the web tests), and Jolt's step in
    // that game's biggest collapse takes a sixth less in a page (17.6 ms to 14.7).
    if web {
        build.flag("-msimd128").flag("-msse4.2");
    }
    if threaded {
        build.flag("-pthread");
    }
    build.compile("frost_physics_jolt");
    // A program of this crate's own built for the web (an example, which the web tests
    // run in Node) links the C++ runtime Jolt needs, may grow its memory, and has the
    // stack Jolt's own web builds give it: a step keeps a few hundred kilobytes there,
    // past the 64 kB Emscripten gives by default. The player has all three from
    // `frost_platform`, which gives every player, 2D or 3D, the same stack.
    if web {
        for argument in ["-sDEFAULT_TO_CXX", "-sALLOW_MEMORY_GROWTH=1", STACK] {
            println!("cargo:rustc-link-arg-examples={argument}");
        }
        // The platform crate is linked for its pool of workers, and with it the calls its
        // web code makes into the page: the page's side of them, as the player links it.
        if let Ok(library) = std::env::var("DEP_FROST_PLATFORM_WEB_JS_LIBRARY") {
            println!("cargo:rustc-link-arg-examples=--js-library={library}");
        }
    }
}
