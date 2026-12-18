//! Compiles `src/ogg.c`, which holds stb_vorbis (`stb/`), when the `ogg` feature is on.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "ogg")]
    {
        println!("cargo:rerun-if-changed=src/ogg.c");
        println!("cargo:rerun-if-changed=stb/VENDORED");
        let mut build = cc::Build::new();
        build.file("src/ogg.c").define("NDEBUG", None).warnings(false);
        // The same samples on every machine: a compiler may otherwise fuse `a * b + c`
        // into one instruction that rounds once, as arm64 compilers do by default.
        build.flag_if_supported("-ffp-contract=off");
        // A debug build of the engine still gets an optimised decoder, like any
        // dependency: it runs where the sound device asks for samples.
        if std::env::var("OPT_LEVEL").as_deref() == Ok("0") {
            build.opt_level(2);
        }
        build.compile("frost_audio_ogg");
    }
}
