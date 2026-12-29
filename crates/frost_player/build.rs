//! Applies the link arguments the platform, graphics and (with 3D) physics crates ask for. They publish
//! them as build metadata because Cargo passes link arguments only from the crate that
//! owns the binary. Linux C# players also export the typed script ABI.

fn main() {
    if std::env::var_os("CARGO_FEATURE_CSHARP").is_some() {
        let arguments = std::env::var("DEP_FROST_PLATFORM_CSHARP_LINK_ARGS").unwrap_or_default();
        for argument in arguments.split_whitespace() {
            println!("cargo:rustc-link-arg={argument}");
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
    // The page's side of the platform's seam, and of the graphics': files, each path one argument.
    for crate_name in ["FROST_PLATFORM", "FROST_GFX"] {
        if let Ok(library) = std::env::var(format!("DEP_{crate_name}_WEB_JS_LIBRARY")) {
            println!("cargo:rustc-link-arg-bins=--js-library={library}");
        }
    }
    for crate_name in ["FROST_PLATFORM", "FROST_GFX", "FROST_PHYSICS"] {
        let arguments = std::env::var(format!("DEP_{crate_name}_WEB_LINK_ARGS")).unwrap_or_default();
        for argument in arguments.split_whitespace() {
            // A game in C# on the web: the page calls five more functions (`frost_script`'s
            // `dotnet.rs`'s `page`), which a player without C# does not have.
            let csharp = std::env::var_os("CARGO_FEATURE_CSWEB").is_some();
            if csharp && argument.starts_with("-sEXPORTED_FUNCTIONS=") {
                println!("cargo:rustc-link-arg-bins={argument},_frost_cs_call,_frost_cs_math,_frost_cs_room,_frost_cs_read,_frost_cs_writes");
                continue;
            }
            println!("cargo:rustc-link-arg-bins={argument}");
        }
    }
}
