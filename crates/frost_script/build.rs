//! Refuses to build the script host for the web with a Luau that loses table keys.
//!
//! Luau asks whether a number is a small whole one by converting it to 32 bits, which
//! C++ leaves undefined for a number too large. The web's compiler then takes every
//! whole number for a small one, and a table reads back nil for a key past 32 bits: the
//! number of any entity whose slot was used before. `-fno-strict-float-cast-overflow`
//! gives the conversion a meaning. The engine's `.cargo/config.toml` hands it to the
//! web's C++ compiler; a build from anywhere that file does not reach would get a Luau
//! without it and no word of it, so this stops that build and says what to set.

const FLAG: &str = "-fno-strict-float-cast-overflow";
/// Where the `cc` crate, which compiles Luau, looks for a target's C++ flags.
const NAMES: [&str; 4] = [
    "CXXFLAGS_wasm32_unknown_emscripten",
    "CXXFLAGS_wasm32-unknown-emscripten",
    "TARGET_CXXFLAGS",
    "CXXFLAGS",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    for name in NAMES {
        println!("cargo:rerun-if-env-changed={name}");
    }
    // Only a build with Luau in it compiles Luau (the `luau` feature): a player whose scripts
    // are all C# has none.
    let luau = std::env::var_os("CARGO_FEATURE_LUAU").is_some();
    let web = luau && std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "emscripten");
    // The first of the names that is set is the one `cc` uses.
    let given = NAMES.iter().find_map(|name| std::env::var(name).ok()).unwrap_or_default();
    if web && !given.split_whitespace().any(|flag| flag == FLAG) {
        panic!(
            "E0308: Luau for the web must be compiled with `{FLAG}`, and this build does not give it. \
             Without it a script's table loses what is stored under a whole number past 32 bits, \
             such as an entity whose slot was used before. Build from a checkout of the engine \
             (its `.cargo/config.toml` sets it), or set the environment variable \
             `{}=\"{FLAG}\"` and build again in a clean target folder.",
            NAMES[0]
        );
    }
}
