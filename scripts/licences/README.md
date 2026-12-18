# Licence texts for crates that ship none

Some crates built into `frost` name their licence in `Cargo.toml` and carry no licence
file in their package: the file is at the top of their repository, which a package of
one crate of it leaves out. `scripts/release` puts the files kept here into the
download for those crates, by the repository each comes from. Each was copied
unchanged from that repository; `rust-dispatch` has no licence file there either, so
its is the MIT text with the author its `Cargo.toml` names.

| Folder | Repository | Crates |
| --- | --- | --- |
| `objc2` | https://github.com/madsmtm/objc2 | `objc2`, `block2`, `dispatch2`, `objc-sys`, `objc2-encode`, `objc2-*` |
| `gilrs` | https://gitlab.com/gilrs-project/gilrs | `gilrs`, `gilrs-core` |
| `dasp` | https://github.com/RustAudio/dasp | `dasp_sample` |
| `profiling` | https://github.com/aclysma/profiling | `profiling` |
| `rust-dispatch` | https://github.com/SSheldon/rust-dispatch | `dispatch` |
| `jni-rs` | https://github.com/jni-rs/jni-rs | `jni` (Android) |
| `ndk` | https://github.com/rust-mobile/ndk | `ndk`, `ndk-sys`, `ndk-context` (Android) |
| `rspirv` | https://github.com/gfx-rs/rspirv | `spirv` (Android) |
| `androidx` | https://github.com/androidx/androidx (`LICENSE.txt`) | the Java an Android export fetches for GameActivity (`java androidx`), all Apache-2.0 |

When `scripts/release` stops with a crate that has no licence text, or `frost export`
warns of one, copy the licence files of its repository into a folder here and add a
`kept` line for the repository to `libraries.txt`.

## `libraries.txt`

The one table of what is built into a program besides the crates `cargo tree` names: the
`kept` lines above, the crates a build script compiles in (Luau), and the sources kept
under `crates/` (Box2D, Jolt, stb, Basis Universal with Zstandard, meshoptimizer), each with the crate and the feature that compiles it.
`scripts/release` reads it for the download's `licences/` and for the list of libraries
beside each player (`players/NAME/licences.txt`); `frost export` reads the same file,
built into `frost`, for the `licences.txt` of a game exported from a checkout. A source
added under `crates/` with a licence needs a `vendored` line: the release stops without
one, and so does a test of `frost_cli`.

## What the toolchain builds in

`frost export` lists what the compilers put into a player beside the crates
(`crates/frost_cli/src/export/licences.rs`, `runtimes` and `dotnet`), with these texts,
built into `frost` so a downloaded one writes them too. Each is the project's own file:

| Folder | What | From |
| --- | --- | --- |
| `rust-std` | the Rust standard library, in every player | `COPYRIGHT` (as `NOTICE`), `LICENSE-APACHE`, `LICENSE-MIT` of rust-lang/rust at 1.99.1, the pinned toolchain |
| `emscripten` | Emscripten's runtime and its C library, musl, on the web | `LICENSE` and `system/lib/libc/musl/COPYRIGHT` (as `LICENSE-MUSL`) of Emscripten 7.0.1 |
| `libcxx` | LLVM's libc++ and libc++abi, on the web and (the NDK's, linked statically) on Android | `system/lib/libcxx/LICENSE.TXT` and `libcxxabi/LICENSE.TXT` of Emscripten 7.0.1 |
| `dotnet` | .NET's runtime, compiled with a game's C# ahead of time for a desktop or a phone | `LICENSE.TXT` of dotnet/runtime, and `THIRD-PARTY-NOTICES.TXT` of the `Microsoft.DotNet.ILCompiler` 11.0.0 package |
