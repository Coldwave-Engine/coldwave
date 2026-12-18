//! Compiles `src/ttf.c`, which holds stb_truetype (`stb/`), when the `fonts` feature is on.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "fonts")]
    {
        println!("cargo:rerun-if-changed=src/ttf.c");
        println!("cargo:rerun-if-changed=stb/VENDORED");
        let mut build = cc::Build::new();
        build.file("src/ttf.c").define("NDEBUG", None).warnings(false);
        // The same pixels on every machine: a compiler may otherwise fuse `a * b + c` into
        // one instruction that rounds once, as arm64 compilers do by default.
        build.flag_if_supported("-ffp-contract=off");
        // A debug build of the engine still gets an optimised rasteriser, like any
        // dependency. The optimisation level does not change the pixels.
        if std::env::var("OPT_LEVEL").as_deref() == Ok("0") {
            build.opt_level(2);
        }
        build.compile("frost_render_ttf");
    }
}
