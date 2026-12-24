//! Tells the binary that links this crate what the web needs at link time. Cargo does
//! not pass link arguments up from a library, so they travel as metadata (`links` in
//! `Cargo.toml`) and the binary's own build script applies them. Linux also names the
//! C# ABI symbols a script library resolves from its host.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        // ELF executables do not export their symbols to a loaded library by default.
        // Export only the typed ABI, and only in hosts that enable C#.
        println!("cargo:csharp_link_args=-Wl,--export-dynamic-symbol=frost_get_number -Wl,--export-dynamic-symbol=frost_get_bool -Wl,--export-dynamic-symbol=frost_has");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("emscripten") {
        return;
    }
    // What the page calls. The names from before `player_…` go along unless the build
    // is to carry none of them (the `neutral` feature).
    let new = "file file_room finger key pad pointer resize save time told wheel motion captured \
               safe active checksum drive step step_recorded reset seek frame timed timings";
    let old = "file file_room finger key pad pointer resize save time told wheel motion captured";
    let neutral = std::env::var_os("CARGO_FEATURE_NEUTRAL").is_some();
    // What the page says to its game, for one that listens (the `page` feature).
    let said = std::env::var_os("CARGO_FEATURE_PAGE").map(|_| "said");
    let names = new
        .split_whitespace()
        .chain(said)
        .map(|name| format!("_player_{name}"))
        .chain(old.split_whitespace().filter(|_| !neutral).map(|name| format!("_frost_{name}")));
    let exported = format!("-sEXPORTED_FUNCTIONS=_main,{}", names.collect::<Vec<_>>().join(","));
    let arguments = [
        // The heap must be able to grow: the default is a fixed 16 MB, below the script
        // host's own 64 MB limit, so a greedy script would abort the page instead of
        // being stopped with an error.
        "-sALLOW_MEMORY_GROWTH=1",
        // A megabyte of stack for every player, 2D and 3D: Emscripten's own 64 kB was
        // too little for a 2D player in WebGL2 (the physics template ran out as it loaded),
        // and a 3D one's Jolt keeps a few hundred kilobytes there in a step, as Jolt's own
        // web builds allow. It lies in the memory the page starts with, so it costs no
        // byte of download. `tests/web/stack.rs` reads it from each built player.
        "-sSTACK_SIZE=1048576",
        // The game module owns the first 64 KiB; the player starts above it.
        "-sGLOBAL_BASE=65536",
        // Luau and the WebGPU port are C++; this links the C++ runtime they need.
        "-sDEFAULT_TO_CXX",
        // What the page calls. Naming the exports also lets the linker drop thousands of
        // unused symbols that the WebGL2 path's dependencies mark as exported.
        exported.as_str(),
        "-sEXPORTED_RUNTIME_METHODS=ccall,HEAPU8",
        // Size: minify the JavaScript, leave out the file system, support browsers only,
        // and use the small allocator.
        "--closure=1",
        "-sFILESYSTEM=0",
        "-sMALLOC=emmalloc",
    ];
    // A threaded player (built with WebAssembly's atomics; `frost export` builds one beside
    // the plain player for a game with 3D physics on threads, and a cross-origin isolated
    // page loads it): Emscripten's threads, which share the player's memory, eight of them
    // started with the page so that the physics finds its workers ready (more are made
    // as asked, a frame later), each running this script in a worker.
    let threaded =
        std::env::var("CARGO_CFG_TARGET_FEATURE").unwrap_or_default().split(',').any(|f| f == "atomics");
    let threads: &[&str] = if threaded {
        &["-pthread", "-sPTHREAD_POOL_SIZE=8", "-sENVIRONMENT=web,worker"]
    } else {
        &["-sENVIRONMENT=web"]
    };
    let arguments: Vec<&str> = arguments.iter().chain(threads).copied().collect();
    println!("cargo:web_link_args={}", arguments.join(" "));
    // The page's side of the seam (`src/web/seam.js`), which the linker takes as a file.
    // It travels on its own, since its path may hold a space, and under a name that
    // changes with its text, so a binary links again when it changes.
    println!("cargo:rerun-if-changed=src/web/seam.js");
    let seam = std::fs::read_to_string("src/web/seam.js").expect("src/web/seam.js is part of this crate");
    // A page from before `Module["page"]` is found by its old global name, except by a
    // build that is to carry none of the old names.
    let before = " || globalThis[\"frost\"]";
    assert!(seam.contains(before), "seam.js finds an old page as this script knows it");
    let seam = if neutral { seam.replace(before, "") } else { seam };
    let seam = seam.into_bytes();
    let sum = seam.iter().fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let library = out.join(format!("seam-{sum:016x}.js"));
    std::fs::write(&library, seam).expect("the build folder takes a file");
    println!("cargo:web_js_library={}", library.display());
}
