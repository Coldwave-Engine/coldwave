//! With the `basis` feature, compiles Basis Universal's transcoder and Zstandard (`basis/`,
//! see VENDORED there) and the one C++ file that calls them, `src/basis.cpp`.
//!
//! With the `cook` feature, tells the cook what its code is, as `FROST_COOK_SOURCE`: one
//! number for every file of this crate but its tests, and `Cargo.lock`, which says what
//! version of each crate it uses is built. It is `frost --version`'s source number, folded
//! of fewer files (`frost_cli/src/engine_source.rs`, included below). Every cooked blob's
//! key holds it (`src/importer.rs`), so two programs whose cook differs never take each
//! other's blobs from a cache they share, whatever version an importer says; two builds of
//! the same source, on any machine, have the same number and share them. Of the whole
//! crate, not of each importer's own files: the importers share most of their code (a
//! model's pictures are the image importer's, every kind goes through `cook.rs` and
//! `key.rs`), and which file cooks which kind would be one more list kept by hand, as the
//! version is.

#[cfg(feature = "cook")]
#[allow(dead_code)]
mod source {
    include!("../frost_cli/src/engine_source.rs");
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "cook")]
    {
        const COOK: &[&str] = &["Cargo.lock", "crates/frost_assets"];
        let root =
            std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default()).join("../..");
        for path in source::source_watch(&root, COOK) {
            println!("cargo:rerun-if-changed={}", path.to_string_lossy());
        }
        let code = source::source_number(&root, COOK)
            .map_or_else(|| "unknown".to_owned(), |sum| format!("{sum:016x}"));
        println!("cargo:rustc-env=FROST_COOK_SOURCE={code}");
    }
    #[cfg(feature = "basis")]
    {
        println!("cargo:rerun-if-changed=src/basis.cpp");
        println!("cargo:rerun-if-changed=basis/VENDORED");
        let quick = std::env::var("OPT_LEVEL").as_deref() == Ok("0");
        let mut build = cc::Build::new();
        build.cpp(true).std("c++17").file("src/basis.cpp").file("basis/transcoder/basisu_transcoder.cpp");
        // NDEBUG: a damaged file is answered, not asserted on. The rest are the outputs
        // the engine never asks for.
        build.include("basis").define("NDEBUG", None).warnings(false);
        for output in ["DXT1", "DXT5A", "PVRTC1", "PVRTC2", "ATC", "FXT1", "ETC2_EAC_RG11"] {
            build.define(&format!("BASISD_SUPPORT_{output}"), "0");
        }
        // As the library's own build has it: it reads its tables through other types.
        build.flag_if_supported("-fno-strict-aliasing");
        build.flag_if_supported("-fno-exceptions").flag_if_supported("-fno-rtti");
        build.flag_if_supported("-ffp-contract=off");
        let mut zstd = cc::Build::new();
        zstd.file("basis/zstd/zstd.c").define("NDEBUG", None).warnings(false);
        // A debug build of the engine still gets an optimised transcoder, like any
        // dependency (DISCIPLINE 11).
        if quick {
            build.opt_level(2);
            zstd.opt_level(2);
        }
        // The encoder, for the cook alone (src/encode.cpp): a tool makes a 2D picture into
        // blocks; a player only reads them. Compiled as the transcoder is, without
        // exceptions and with every float sum as written, so a picture makes the same bytes.
        #[cfg(feature = "cook")]
        {
            println!("cargo:rerun-if-changed=src/encode.cpp");
            let mut encoder = cc::Build::new();
            encoder.cpp(true).std("c++17").file("src/encode.cpp").include("basis").include("basis/encoder");
            let files = std::fs::read_dir("basis/encoder").expect("the encoder is in basis/encoder");
            let mut sources: Vec<_> = files
                .map(|entry| entry.expect("basis/encoder can be read").path())
                .filter(|path| path.extension().is_some_and(|end| end == "cpp"))
                .collect();
            sources.sort();
            encoder.files(sources);
            encoder
                .define("NDEBUG", None)
                .define("BASISU_SUPPORT_OPENCL", "0")
                .define("BASISU_SUPPORT_SSE", "0");
            encoder.warnings(false).flag_if_supported("-fno-strict-aliasing");
            encoder.flag_if_supported("-fno-exceptions").flag_if_supported("-fno-rtti");
            encoder.flag_if_supported("-ffp-contract=off");
            if quick {
                encoder.opt_level(2);
            }
            encoder.compile("frost_assets_encoder");
        }
        // Basis first: it is what asks for Zstandard.
        build.compile("frost_assets_basis");
        zstd.compile("frost_assets_zstd");
    }
}
