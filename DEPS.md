# Dependencies

Every direct dependency, with what it does and why we do not write it (DISCIPLINE 4).

Before a dependency is added, its assessment lists the licence of every crate it pulls
in, on every target we build for (three desktops and the web), not only its own: `cargo
tree -p CRATE --target TARGET -e normal --format "{p} | {l}"` for each. `deny.toml` holds
the allowed list and `cargo deny check licenses` holds the whole tree to it in CI, so a
crate with another licence anywhere in the tree fails the build. Nothing is added to that
list, and no exception is written, without the maintainers.

| Crate | Used by | What it does | Why not ours |
| --- | --- | --- | --- |

| `toml` 1.2 | `frost_scene`, `frost_remote`, `frost_assets` (feature `cook`) | Parses TOML into values that carry their position in the file | A correct TOML 1.1 parser is large, and positions give every scene error a line number |
| `wgpu` 30 | `frost_gfx` | One graphics API over Metal, Vulkan and Direct3D 12, with a WGSL shader compiler | Three native backends and a shader translator are years of work, and the WebGPU model is the one the web target needs later |
| `png` 0.18 | `frost_remote` (feature `protocol`) | Encodes the frames `frame.capture` returns and `frost run` writes; the tests decode them | A deflate encoder with checksums is not engine work; pictures are how a headless run is checked |
| `serde_json` 1 | `frost_remote`, `frost_cli`, `frost_assets` (feature `cook`) | Parses and writes the JSON of the protocol and of MCP, as plain values, and reads glTF's JSON for the `model` importer | Every protocol line from an editor or an agent is untrusted input; a JSON parser that is correct on escapes, surrogates, number edges and deep nesting is easy to get subtly wrong |
| `mlua` 0.12 | `frost_script` | Builds the Luau interpreter from source and gives it a safe Rust interface | Luau is a whole language, with a compiler and a virtual machine, and wrapping its C API safely is a project of its own |
| `libm` 0.2 | `frost_script`, `frost_core` | `sin`, `cos`, `exp`, `pow` and their kin for scripts, and the sines of a 3D game's turns (`frost_core`'s `quat`), in plain Rust, so they give the same bits on every machine and in a browser | Fourteen functions that must each be right to the last bit over their whole range; this is the Rust port of a C library's, tested against it |
| `winit` 0.30 | `frost_platform` | Opens a window and delivers its events on macOS, Windows, X11 and Wayland | Each of those four is its own event loop, key table and set of lifecycle rules; a window that behaves on all of them is a project of its own |
| `objc2-ui-kit` 0.2, `objc2-foundation` 0.2 | `frost_platform` (iPhone only) | UIKit's feedback generators as Rust: the buzz of `haptic.play` (`src/ios.rs`) | The bindings `winit` is built on, at its versions, so a player's build gains no crate; written by hand the same five calls would be signatures of ours, with nothing to hold them to Apple's headers |
| `objc2-metal` 0.3, `objc2-io-surface` 0.3, `objc2-core-foundation` 0.3 | `frost_gfx` (macOS, feature `shared`, which `frost_remote`'s `show` turns on) | Apple's Metal, IOSurface and Core Foundation calls as Rust: the pictures `frame.show` shares with an editor (`src/iosurface.rs`) | The first and last are the bindings `wgpu`'s Metal backend is built on, at its versions; `objc2-io-surface` (Zlib, Apache-2.0 or MIT; bindings generated from Apple's headers, needing only crates already built) is the one crate it adds to the build of `frost`, and none to a player's. Written by hand they would be foreign declarations and layouts of ours, each one `unsafe` |
| `raw-window-handle` 0.6 | `frost_gfx`, `frost_platform` (web only) | The two traits by which a window hands its operating-system handle to a graphics library | It is the type `wgpu` and `winit` already agree on; a handle type of ours would rebuild it with `unsafe` on both sides |
| `cc` 1 | `frost_assets` (build only, feature `basis`), `frost_gfx` (build only, feature `webgpu`), `frost_physics` (build only), `frost_render` (build only, feature `fonts`), `frost_audio` (build only, feature `ogg`) | Runs the Emscripten C compiler on `browser.c`, the WebGPU backend, and the target's C compiler on Box2D, on `ttf.c`, which holds stb_truetype, and on `ogg.c`, which holds stb_vorbis | Finding and driving a C compiler per host and target is what it is for; why the backend is C at all is argued at the top of `crates/frost_gfx/src/lib.rs` |
| `miniz_oxide` 0.9 | `frost_assets` (feature `png`, which `frost_remote`'s `render` turns on) | Inflates the compressed pixel data of the PNG files a game's sprites name | Inflate with its checksum is the one part of reading a PNG that is long and easy to get wrong; the rest of the format is 200 lines in `crates/frost_assets/src/image.rs` |
| `cpal` 0.18 | `frost_audio` (feature `device`) | Opens the default sound device of macOS, Windows and Linux and asks for samples in its own thread | Three operating-system sound APIs behind one call; the mixer that fills its buffer is ours, in `crates/frost_audio/src/device.rs` |
| `gilrs` 0.11 | `frost_platform` (feature `pads`, desktops only) | Reads gamepads on macOS, Windows and Linux, and lays each out by the SDL controller database it carries | Three operating-system pad APIs and a database of thousands of pads' button orders; the seats and the standard layout on top are ours, in `crates/frost_platform/src/pads.rs` |
| `zune-jpeg` 0.5 | `frost_assets` (feature `jpeg`: the tools, and a player of a game that ships a JPEG) | Decodes the JPEG pictures a game's sprites and models name, in a tool and in the game that ships them | Huffman and progressive scans, every subsampling, restart markers and the damaged files of the world are a decoder's life's work; ours would be a year behind on files that are met every day |
| `flate2` 1 | `frost_cli` | Compresses an exported game with gzip to report and guard what a browser downloads | The number must be what a web host's gzip produces, so it has to be a real deflate encoder |
| `wasmprinter` 0.258 | `frost_cli` (feature `dotnet`: the `frost` with C#, never a player) | Prints a game's Fusion module as WebAssembly's text for `frost fusion inspect --functions` and the editor's Fusion panel | A printer for every instruction WebAssembly has, SIMD's 128-bit ones among them, kept in step with the standard by the people who write its validator; printed from the module's own bytes, the text cannot differ from what ships |
| `quinn-udp` 0.6 | `frost_remote` (feature `relay`: the relay, never a player) | Reads and writes the relay's one UDP socket many datagrams a call where the system has it (`recvmmsg`, 32 at a time on Linux, with GRO), one at a time where it has not | Batched receive, its control messages and each system's quirks are `unsafe` calls to the C library; this is the crate Quinn, a QUIC stack, runs on |
| `chacha20poly1305` 0.11 | `frost_remote` (feature `relayed`: the relay, and the player of a game that names one) | Encrypts and authenticates every packet between a client and a relay (ChaCha20-Poly1305) | Cryptography is never ours: a constant-time cipher and MAC, reviewed and tested against the RFC's vectors |
| `x25519-dalek` 3 | `frost_remote` (feature `relayed`: the relay, and the player of a game that names one) | The key exchange by which a client and a relay agree on a connection's keys, the game pinning the relay's public key | As above: curve arithmetic that is correct and constant-time is a specialist's work |
| `blake3` 1.8 (`pure`) | `frost_remote` (feature `relayed`: the relay, and the player of a game that names one) | Derives the relay's keys from its one secret, signs connect tokens, makes the challenge cookie and the key's fingerprint | One hash that is also a MAC and a key derivation function, in pure Rust with its `pure` feature |
| Jolt Physics 5.7.0 (C++ source in `crates/frost_physics/jolt`, not a crate) | `frost_physics` (feature `3d`) | 3D rigid bodies: collision between boxes, spheres, capsules, cylinders, hulls and meshes, a solver with stacking and sleeping, continuous collision, joints, a character controller and wheeled vehicles, and a state it can save and put back | The same as for Box2D in 3D, harder: 110,000 lines that Horizon Forbidden West and Death Stranding 2 shipped on, with a build mode that gives the same bits on every machine |
| Recast and Detour 1.6.0 (C++ source in `crates/frost_physics/recast`, not a crate) | `frost_physics` (feature `nav3d`) | Paths in a 3D game: Recast bakes a mesh of walkable polygons from triangles (slopes, steps, headroom, an agent's width), in tiles; Detour joins the tiles and finds a path over them, counted in polygons | A voxel rasteriser, region and contour builders, a triangulator and a mesh search, 19,522 lines that most shipped 3D engines carry; the maintainers chose it on 6 Dec 2026 |
| Basis Universal's transcoder 1.16 (C++ source in `crates/frost_assets/basis`, not a crate) | `frost_assets` (feature `basis`) | Makes a KTX2 picture's ETC1S or UASTC levels into ASTC, BC7, ETC2 or RGBA as a game loads | Two compressed formats and four outputs, with tables of conversions worked out for each: 17,479 lines and the tables beside them |
| Basis Universal's encoder 1.16 (C++ source in `crates/frost_assets/basis/encoder`, not a crate) | `frost_assets` (feature `cook`: the tools, never a player) | Makes a 2D picture, or a model's picture with every level, into a KTX2 file of UASTC blocks for the cook, when a game asks for its sprites' or its models' pictures in blocks (`src/blocks.rs`) | UASTC blocks chosen well for each 4 by 4 of pixels, and packed so the transcoder above reads them, is 29,086 lines of search; it is the same copy the transcoder came from, so the two agree |
| Zstandard 1.4.9 (C source in `crates/frost_assets/basis/zstd`, not a crate) | `frost_assets` (feature `basis`) | Unpacks the levels of a UASTC KTX2 picture, which the transcoder asks it for | It is the format KTX2 names, and the transcoder calls this library |
| Box2D 3.2.0 (C source in `crates/frost_physics/box2d`, not a crate) | `frost_physics` | 2D rigid bodies: collision between boxes, circles, capsules, polygons and chains, a solver with stacking and sleeping, continuous collision, rays, overlaps and a character mover | A solver that stacks 200 boxes without jitter and a collision pipeline without tunnelling are years of tuning; this one is 44,000 lines with no dependencies, and gives the same bits on every target we measured |

Tools the web build needs, which are not crates: the **Emscripten SDK** (`emcc`), pinned
to 7.0.1 in `.github/workflows/ci.yml`, and its **emdawnwebgpu** port (`webgpu.h` and the
JavaScript behind it), which that SDK release pins to v20261105.214757 with a checksum in
`tools/ports/emdawnwebgpu.py`. Neither is needed for a desktop build.

Source that a game's own library is compiled with, never a player (Fusion native,
docs/fusion-native.md; owner approved 3 Dec 2026): **wasm2c's `wasm-rt.h`**
(WABT 1.0.42, Apache-2.0, one header in `crates/frost_script/wasm2c`), which the C that
wasm2c writes of a game's module includes; nothing else of wasm2c's runtime is used, the
door (`src/fusion/door.c`, ours) gives the three things it asks for. **simde 0.8.2's
`simde/wasm/simd128.h`** (MIT, one amalgamated header in `crates/frost_script/simde`,
636,665 bytes), which that C includes for WebAssembly's four-row instructions and which
turns them into NEON on Arm and SSE on x86: every such instruction on two processor
families, each to the last bit, is not ours to rewrite. One function in it is changed
(`simde_wasm_u32x4_trunc_sat_f32x4`'s SSE code, marked `COLDWAVE`: as released it gave
2^31 for every value from 2^31 up to 2^32), and a test holds x86 to node. Both are built
into a `frost` with C# as text and compiled only at `frost export`. **wasm2c itself**
(WABT 1.0.42, Apache-2.0, with its copy of picosha2, MIT) is a program `frost export`
runs, not a dependency of any crate: `scripts/release` builds it from WABT's source
archive for the download with C# (`fusion/wasm2c`), because writing a WebAssembly module
out as C that every platform's compiler takes is a project of its own and theirs is the
one the WebAssembly group keeps.
**.NET's seeded `Random`** (`crates/frost_script/dotnet-random/random.ir`, MIT, .NET
Foundation): `System.Random(seed)` written as Fusion's trees after .NET's runtime
(`CompatPrng`, `Net5CompatSeedImpl`), so that a game's C# that draws from a seeded `Random`
draws the same numbers under Fusion as under .NET; it is in a game's module only when its
C# calls it. Matching another implementation's numbers to the bit is the point, so its
algorithm is .NET's, with its notice (approved 4 Dec 2026).
**.NET's sort** (`crates/frost_script/dotnet/lib/FusedSort.cs`, MIT, .NET Foundation):
`List<T>.Sort` and `Array.Sort` as Fusion compiles them, adapted from .NET's runtime
(`ArraySortHelper.cs`: its introspective sort, by a comparison and by the items' own
`CompareTo`), with its licence header on the file and its licence's text beside the
seeded `Random`'s (`dotnet-random/LICENSE.TXT`, the same text). A sort that is not stable
leaves equal items where the algorithm puts them, so a game is the same game under Fusion
as under .NET only if the algorithm is .NET's own; it is in a game's module only when its
C# sorts, and such a game's `licences.txt` names it (not yet approved by a
maintainer, as the `Random`'s was).
**musl's maths** (`crates/frost_script/dotnet/lib/Musl.cs`, MIT, musl 1.2 by way of the
`libm` crate below, the routines FreeBSD's under Sun's notice, which the file carries):
the sine, cosine, tangent, arc tangent, exponential, logarithm and power of a `double`,
written in C# operation for operation, so that a game's C# computes them itself (.NET
ahead of time and Fusion's machine code alike) to the very bits the engine gives Luau's
`math` with that crate. A routine that must match another's to the last bit over every
`double` is that routine, with its notice, not one of ours; it adds no crate and nothing
to a player (it is in a game's own library when its C# asks one, and that game's
`licences.txt` names it with musl's licence, `crates/frost_script/musl/LICENSE`). Issue
387, the maintainers' word of 8 Dec 2026.

Source that is not a crate: **stb_truetype** v1.28 (one C header in
`crates/frost_render/stb`, public domain or MIT), which reads TrueType and OpenType font
files and draws their glyphs for `frost_render`'s `fonts` feature. Writing our own would
mean a parser for two outline formats (TrueType's quadratic curves, CFF's charstring
programs), the character maps, kerning from two kinds of table, and an anti-aliased
rasteriser: 5,000 lines here that fifteen years of fonts have been thrown at.

**stb_vorbis** v1.25 (one C file in `crates/frost_audio/stb`, public domain or MIT)
decodes Ogg Vorbis sound for `frost_audio`'s `ogg` feature. Writing our own would mean
the Ogg container, Vorbis's codebooks, floors and residues, and an inverse MDCT, with
seeking to an exact sample: 5,600 lines here.

Code taken from another project, not a dependency: the rule `frost` writes a frame of at
most 256 colours by (a palette in first-seen order, `tRNS` for alpha, the strongest
zlib level, no row filter) is that of the maintainers' own asset tool (not public), ported into `crates/frost_remote/src/picture.rs` with credit
there. It needs nothing but the `png` crate already listed.

**meshoptimizer** 0.25 (github.com/zeux/meshoptimizer, MIT, by Arseny Kapoulkine): its
vertex, triangle and index decoders and three filters, ported into safe Rust in
`crates/frost_assets/src/meshopt.rs` from the copy kept by the maintainers' asset tool, with its licence in
`crates/frost_assets/meshopt/LICENSE.md`. Feature `cook`: the tools, never a player. The C++
library would need a file allowed `unsafe` for a decoder of some 400 lines. Its size in `frost`
is not measured.

## Cost of each dependency

- **Basis Universal's transcoder and Zstandard**, added 3 Dec 2026 as source, not as crates:
  the copy kept by the maintainers' asset tool (not public), transcoder 1.16
  (Apache-2.0, Binomial) and Zstandard 1.4.9 (BSD-3-Clause, Facebook), unchanged in
  `crates/frost_assets/basis`; `VENDORED` there says what is kept. They depend on nothing
  but the C and C++ libraries. `build.rs` compiles them through `src/basis.cpp` with `cc` only
  for the `basis` feature, without exceptions, and without the outputs the engine never
  asks for. Approved by the maintainers, as is the one `unsafe` file it brings,
  `crates/frost_assets/src/basis.rs`. The upstream releases' dates are not in that
  copy and were not looked up. Measured on 3 Dec 2026, an Apple M4 Max, `ship` profile, a
  game of one sprite exported with its picture as a PNG and as a KTX2 file (so without
  and with the player's `basis` feature, which also brings the engine's own reader):
  - the desktop player (macOS arm64): 3,639,488 bytes without, 3,960,320 with: 320,832 more;
  - the WebGPU player's wasm: 1,484,774 bytes (636,786 with gzip) without, 1,725,074
    (761,753) with: 240,300 more, 124,967 with gzip;
  - the WebGL2 player's wasm: 3,916,929 bytes (1,498,757 with gzip) without, 4,157,093
    (1,622,030) with: 240,164 more, 123,273 with gzip.
  A game with no KTX2 picture pays none of it. `basis.cpp` and the libraries took 52,683
  damaged or cut copies of two real files under AddressSanitizer with no error. Not
  measured: the added build time, and any build on Linux, Windows, x64, iOS or Android.
- **Basis Universal's encoder**, added 7 Dec 2026 as source, not as a crate: `encoder/` of
  the same copy (the encoder of 1.16, Apache-2.0, Binomial), unchanged in `crates/frost_assets/basis/encoder` beside the
  transcoder it came with (`VENDORED`). It depends on the transcoder and Zstandard already
  here and on the C++ library. `build.rs` compiles it with `src/encode.cpp`, ours, only for
  the `cook` feature, which tools have and a player never does, so no player's size moves;
  without exceptions, OpenCL or SSE, with `-ffp-contract=off` and no rate-distortion pass, so a
  picture makes the same bytes; its blocks are shared by up to 8 threads, which make the same
  bytes as one (a test holds it; 1.16's rate-distortion pass does not, measured 13 Dec 2026). Its one call is in
  `crates/frost_assets/src/basis.rs`, the `unsafe` file the maintainers allowed for the
  transcoder; no other file gains `unsafe`. Measured on 7 Dec 2026, an Apple M4
  Max: its 18 files compile in 10.8 s one after another at `-O2` (cc runs them beside the
  Rust crates of a clean build), to 836 KB of objects. Not measured: the linked size it adds
  to `frost`, and any build on Linux, Windows, x64, iOS or Android. Upstream's release date
  is not in the copy and was not looked up.
- **Box2D**, added 23 Nov 2026 as source, not as a crate: release v3.2.0 (18 Oct 2026),
  commit 178495ba, MIT, by Erin Catto. `crates/frost_physics/box2d` holds its `include/`
  and `src/` unchanged and its licence (1.6 MB, 44,322 lines); `VENDORED` there says what
  is kept and how to move to another release. It has no dependencies of its own and calls
  nothing of the C mathematics library in the simulation. `build.rs` compiles it with
  `cc` (already a build dependency of `frost_gfx`; with `find-msvc-tools` and `shlex`, all
  MIT or Apache-2.0), with `-ffp-contract=off`, and on the web without SIMD. Chosen by
  the maintainers over Rapier on measurements made before it was added (a fifth of the web
  size, a tenth of the build time, no crates pulled in). Measured again inside the
  player on 23 Nov 2026, an Apple M4 Max, `ship` profile, the player built with and
  without its `physics` feature and nothing else changed:
  - the desktop player (macOS arm64): 3,279,840 bytes without, 3,471,216 with: 191,376 more;
  - the WebGL2 player's wasm: 3,365,474 bytes (1,266,487 with gzip) without, 3,586,949
    (1,370,134) with: 221,475 more, 103,647 with gzip;
  - the WebGPU player's wasm: 1,303,677 bytes (535,630 with gzip) without, 1,525,415
    (638,855) with: 221,738 more, 103,225 with gzip;
  - a clean build of `frost_physics` alone, Box2D included: 5.1 s in a debug build (Box2D
    is compiled optimised there too) and 7.1 s in a release build.
  A game with no collider pays none of it: `frost export` leaves the feature out
  (`fixtures/empty` exports as before). `fixtures/physics` (200 crates, a character, 900
  steps) ends on one checksum and one picture on Metal and in both web builds
  (`FROST_WEB_TESTS=1 cargo test -p frost_cli --test web two_hundred`). Not measured: any
  build on Linux, Windows (MSVC has not compiled this source here) or x64, so "the same
  bits everywhere" is proven for arm64 macOS and wasm only. The one `unsafe` file this
  brings, `crates/frost_physics/src/ffi.rs`, is the exception written into DISCIPLINE.
- **Jolt Physics**, added 24 Nov 2026 as source, not as a crate: release v5.7.0 (14 Nov
  2026), commit cf16769b of github.com/jrouwe/JoltPhysics, MIT, by Jorrit Rouwe.
  `crates/frost_physics/jolt` holds its `Jolt/` folder unchanged, less the GPU compute
  backends and shaders no build of ours compiles, and its licence (5.1 MB, 110,002 lines
  of `.cpp`, `.h` and `.inl`, 138 files compiled); `VENDORED` there says what is kept and
  how to move to another release. It has no dependencies of its own but the C++ standard
  library. `build.rs` compiles it with `cc` only for the `3d` feature, with
  `JPH_CROSS_PLATFORM_DETERMINISTIC`, `-ffp-contract=off` and no exceptions or run-time
  types, as Jolt's own build makes a deterministic library. Chosen by the maintainers for 3D on
  24 Nov 2026 after a spike: one checksum for a 2,000-box pile, twenty ragdolls and a
  driven car over 3,000 steps natively on 0 and 8 threads, in WebAssembly with and without
  SIMD and in Chrome, and a saved state put back bit for bit. Measured here, an Apple M4
  Max under a load of about 30: `frost_physics` with Jolt takes 98 s of processor time to
  build from clean (Box2D and the crate included); the time on a quiet machine and what
  it adds to a player are not measured yet, since no player links it. A 2D game pays none of it: nothing builds Jolt without
  the feature. `fall` (640 boxes, 600 steps) ends on one checksum natively and in the web
  build (`FROST_WEB_TESTS=1 cargo test -p frost_cli --test web_node boxes`). Not measured: any
  build on Linux, Windows or x64. The one `unsafe` file it brings,
  `crates/frost_physics/src/jolt.rs`, is the exception written into DISCIPLINE.
- **Recast and Detour**, added 6 Dec 2026 as source, not as a crate: release v1.6.0 (21
  May 2023, the latest; more than 18 months old, which is why it is kept here and not
  taken as a package), commit 6dc1667f of github.com/recastnavigation/recastnavigation,
  Zlib, by Mikko Mononen and contributors. The release's archive was compared with a
  clone of its tag before it was copied. `crates/frost_physics/recast` holds the
  `Include/` and `Source/` folders of `Recast/` and `Detour/` unchanged and the licence
  (29 files, 19,522 lines, 0.6 MB; no DetourCrowd, DetourTileCache, DebugUtils, demo or
  tests); `VENDORED` there says what is kept and how to move to another release. They
  depend on nothing but the C and C++ libraries. `build.rs` compiles them with `cc` only
  for the `nav3d` feature (which has `3d`), with no exceptions or run-time types, and
  built so that a mesh and a path are the same bits everywhere: `-ffp-contract=off`; a
  sort of ours that keeps the order of equals given to them under the name `qsort`; the
  C library's `cosf`, `sinf`, `acosf` and `atan2f` given names that stop the program
  (nothing we call reaches one: which triangles are walked is worked out in Rust with
  `libm`); and every block of memory they ask for filled first. Measured, an Apple M4
  Max: without the first an arm64 build's mesh differs from its first stage on, and
  without the second a tile's bytes differ (the order of its bounding boxes). The
  `mesh` example (246 colliders, about 11,000 triangles, 60 tiles, 320 paths) prints one
  line of sums in an arm64 build, an x86-64 build under Rosetta and the web build in
  Node, with two fills of memory (`FROST_WEB_TESTS=1 FROST_X64_TESTS=1 cargo test -p
  frost_cli --test web_node a_navigation`). What it costs, measured on that machine
  under a load of 25 to 38 by exporting `fixtures/paths3d` and the same game without its
  `[navigation]` table: the macOS desktop player 153,648 bytes more (7,157,696 to
  7,311,344); the WebGPU player's module 58,834 bytes more with gzip (1,834,315 to
  1,893,149; 144,375 raw) and the WebGL2 one's 60,887 (2,712,450 to 2,773,337; 144,555
  raw); a clean build about 3 s of processor time more (19 C++ files). Only a 3D game
  with a `[navigation]` table has the feature: the empty game, every 2D game and a 3D
  game that asks for no path ship none of it, and `budgets.toml` is as it was. A
  downloaded `frost` has no player with it yet: `scripts/release` builds none, so such
  a game is exported from a checkout until the maintainers say which players carry it. Not
  measured: any build on Linux, Windows or a real x64 machine, or a phone (the gate
  compiles it for Android arm64). The one `unsafe` file it brings,
  `crates/frost_physics/src/recast.rs`, is the eleventh exception in DISCIPLINE, allowed
  on 6 Dec 2026.
- **stb_vorbis**, added 23 Nov 2026 as source, not as a crate: v1.25, commit 6b5799ba
  of github.com/nothings/stb (the file last changed in 033efa1b, 19 Nov 2026), by Sean
  Barrett and contributors, public domain or MIT; the engine takes it under MIT.
  `crates/frost_audio/stb` holds the file unchanged with the licence, and `VENDORED`
  there says how to move to another version. It depends on nothing but the C library.
  `build.rs` compiles it through `src/ogg.c` with `cc`, with `-ffp-contract=off`,
  optimised in a debug build too, and without its file reading, its push API and its
  conversion to integers. Chosen by the maintainers over libvorbis, lewton and symphonia on
  measurements made before it was added. Measured again inside the player on 23 Nov
  2026, an Apple M4 Max, `ship` profile, `fixtures/music` exported as it is and with
  its two Ogg files taken out (so with and without the player's `ogg` feature, which
  also brings the engine's own streaming):
  - the desktop player (macOS arm64): 3,365,104 bytes without, 3,398,832 with: 33,728 more;
  - the WebGPU player's wasm: 1,316,903 bytes (541,188 with gzip) without, 1,349,107
    (557,641) with: 32,204 more, 16,453 with gzip;
  - the WebGL2 player's wasm: 3,378,442 bytes (1,273,273 with gzip) without, 3,410,680
    (1,287,405) with: 32,238 more, 14,132 with gzip.
  A game with no Ogg sound pays none of it: `frost export` leaves the feature out. What
  a browser is handed is, bit for bit, what a desktop decodes, in both web builds
  (`FROST_WEB_TESTS=1 cargo test -p frost_cli --test web music_is_held`, with
  `a_file_is_poured_in_parts_that_are_the_whole_of_it_in_order` in `frost_audio`). Not
  measured: any build on Linux, Windows or x64, and no browser but Chrome. The library
  gives no security guarantee and must not read untrusted files: the engine gives it
  only sounds the project file names. It brings one `unsafe` file,
  `crates/frost_audio/src/vorbis.rs`, which calls `ogg.c`; that C file's functions take
  numbers, arrays and one handle Rust never looks into. `fixtures/music`'s two Ogg files
  (70 KB together) were encoded with libvorbis's example encoder, which is not in the
  repository; `make.py` there says how.
- **stb_truetype**, added 23 Nov 2026 as source, not as a crate: v1.28, commit 6b5799ba
  of github.com/nothings/stb (the file last changed in 9f755b60, 12 Nov 2026), by Sean
  Barrett and contributors, public domain or MIT; the engine takes it under MIT.
  `crates/frost_render/stb` holds the header unchanged with the licence, and `VENDORED`
  there says how to move to another version. It depends on nothing but the C library
  (`malloc`, `floor`, `sqrt` and their kin; the cosine and power it also names are used
  only for a kind of glyph image the engine does not ask for). `build.rs` compiles it
  through `src/ttf.c` with `cc` (already a build dependency of `frost_gfx`), with
  `-ffp-contract=off`, optimised in a debug build too. Chosen by the maintainers over
  FreeType, fontdue, ab_glyph and swash on measurements made before it was added.
  Measured again inside the player on 23 Nov 2026, an Apple M4 Max, `ship` profile, the
  same game exported with and without `[fonts]` (so with and without the player's
  `fonts` feature, which also brings the engine's own layout and glyph pages):
  - the desktop player (macOS arm64): 2,109,680 bytes without, 2,126,592 with: 16,912 more;
  - the WebGPU player's wasm: 391,314 bytes (181,450 with gzip) without, 418,403
    (195,142) with: 27,089 more, 13,692 with gzip;
  - the WebGL2 player's wasm: 2,475,335 bytes (927,373 with gzip) without, 2,502,253
    (940,138) with: 26,918 more, 12,765 with gzip;
  - compiling `ttf.c` and `frost_render` again in a debug build: 1.5 s.
  A game with no `[fonts]` pays none of it: `frost export` leaves the feature out.
  `fixtures/fonts` is one picture on Metal and in both web builds, to the pixel
  (`FROST_WEB_TESTS=1 cargo test -p frost_cli --test web text_in_font_files`). Not measured:
  any build on Linux, Windows or x64. The library gives no security guarantee and must
  not read untrusted files: the engine gives it only fonts the project file names. It
  brings one `unsafe` file, `crates/frost_render/src/ttf.rs`, which calls `ttf.c`; that C
  file's functions take numbers and arrays, so no structure of the library is declared
  in Rust. The fixture's DejaVu Sans (757 KB, the DejaVu licence beside it, free to use
  and ship) is a test asset, not part of any player.

- **`toml`**, added 22 Nov 2026 with only its `parse` feature (no serde, no writer).
  Licence MIT or Apache-2.0. Latest release 1.2.2. Pulls in `toml_parser`, `toml_datetime`,
  `serde_spanned` and `winnow`, all MIT or Apache-2.0. A clean build of the whole workspace
  took under one second on the development laptop. A compiler cache may have helped, so the
  number is not trusted until CI reports its own. Binary size is not measured on its own.
  `frost_remote` uses the same crate with the same feature to read project files
  (`crates/frost_remote/src/project.rs`), so it adds nothing to the build.
- **`wgpu`**, added 22 Nov 2026 as 30.0.2 (released 12 Nov 2026), with features `std`,
  `wgsl`, `metal`, `vulkan` and `dx12` only: no GLES, WebGL, WebGPU or `parking_lot`
  feature. Licence MIT or Apache-2.0. It pulls in `wgpu-core`, `wgpu-hal`, `wgpu-types` and
  `naga`, and on macOS the `objc2` Metal bindings: `frost_gfx` has 80 crates below it on
  macOS, all under MIT, Apache-2.0, Zlib, BSD, ISC or Unicode-3.0. Measured on the
  development laptop (Apple M4 Max, 14 cores), each from an empty build folder:
  `cargo build --release -p frost_gfx` took 13.5 s. The release `frost` binary went from
  515,824 bytes to 6,096,608 bytes (4,762,368 stripped) with `wgpu` and `png` together, and
  its clean release build from 1.1 s to 18.7 s. A clean debug build of the whole workspace
  took 19.5 s. With fat LTO, one codegen unit, `panic = "abort"` and strip, the same binary
  is 3,138,240 bytes and builds in 34.2 s. Not measured: Linux and Windows, where the
  Vulkan and Direct3D 12 backends are built instead of Metal; CI build time.
- **`png`**, added 22 Nov 2026 as 0.18.1 (released 14 Feb 2026), default features. Licence
  MIT or Apache-2.0. Pulls in `flate2`, `miniz_oxide`, `fdeflate`, `crc32fast`,
  `simd-adler32`, `adler2`, `bitflags` and `cfg-if`, all MIT, Apache-2.0, Zlib or 0BSD.
  `cargo build --release -p png` from an empty build folder took 1.6 s on the same laptop.
  Its share of the binary is not measured on its own; it is inside the `frost` numbers above.
  It moved from `frost_cli` to `frost_remote` with the protocol, because `frame.capture`
  returns a PNG. A player that ships without `frost_remote` does not carry it.
- **No executor crate.** `wgpu` hands back futures for the adapter and the device. On the
  native backends they are ready on the first poll, so `frost_gfx` polls them with a
  ten-line loop instead of depending on `pollster`.
- **`libm`**, added 23 Nov 2026 with no features. Licence MIT. Latest release 0.2.16. It
  pulls in nothing and was already in the lock file, built for `num-traits`, so it adds
  no build time. In the release `frost` binary on the development laptop its code is 20,276
  bytes (summed from the symbol table). A script's call of a replaced function costs
  about 110 ns against about 35 ns for a function Luau builds in (40 million calls of
  `math.sin` against `math.sqrt`, release build): a thousand calls a step is 0.1 ms. Not
  measured: other platforms.
- **`mlua`**, added 22 Nov 2026 with only its `luau` and `vendored` features (no JIT, no
  serde, no async). Licence MIT. Latest release 0.12.2, on 3 Oct 2026. Pulls in `mlua-sys`
  and `luau0-src` (Luau 0.740, C++, MIT, compiled by `cc`), and `bstr`, `memchr`, `either`,
  `libc`, `num-traits`, `parking_lot`, `lock_api`, `parking_lot_core`, `scopeguard`,
  `smallvec`, `cfg-if` and `rustc-hash`, all MIT or Apache-2.0. Its build script also
  compiles the small `lua-src`, `luajit-src`, `pkg-config` and `which` crates, which the
  `vendored` feature switches on for other Lua versions; none of their code is linked.
  Measured on the development laptop (Apple M4 Max, 14 cores, macOS, no compiler cache)
  with two throwaway release binaries, one that steps a world in Rust and one that steps it
  through `frost_script`. Clean release build: 0.4 s without, 12.6 s with (two runs each:
  0.47 and 0.33 s; 13.3 and 11.9 s), so about 12 s added.
  Binary size: 458,640 bytes without, 2,388,064 with, so 1.84 MiB added; stripped, 393,600
  and 1,949,808 bytes, so 1.48 MiB added. Link-time optimisation was off. Not measured:
  other platforms, and CI.
  **Web:** `mlua` builds for `wasm32-unknown-emscripten` only (`wasm32-unknown-unknown`
  has no C or C++ standard library, so Luau's sources stop at `#include <string.h>`).
  That is why Emscripten is the engine's one web target. In the exported 2D fixture the
  script host is the difference between the two WebGPU players: 266,100 bytes of
  WebAssembly without it and 1,115,083 with it (123,096 and 453,819 with gzip).
  With `frost_cli` now linking `frost_script`, the release `frost` binary is 7,964,624 bytes on
  the same laptop (6,096,608 before), without link-time optimisation or stripping.
  The script debugger (`frost_script`'s `debug` feature) adds no dependency and no feature
  of this one: it calls Luau's own debugging functions (`lua_breakpoint`,
  `lua_singlestep`, `lua_getinfo`, `lua_getlocal`), which `mlua` exposes unwrapped as
  `mlua::ffi`, from the one file `crates/frost_script/src/debug.rs`.
- **`serde_json`**, added 22 Nov 2026 as 1.0.154 (released 11 Oct 2026), with
  `default-features = false` and only `std`: no `preserve_order`, no `raw_value`, and no
  serde derive anywhere; the code uses `serde_json::Value` and the `json!` macro. Licence
  MIT or Apache-2.0. Pulls in `serde_core`, `itoa`, `zmij` and `memchr` (already in the
  tree through `mlua`), all MIT or Apache-2.0; no proc-macro crate is compiled. Measured on
  the development laptop (Apple M4 Max, 14 cores, macOS), `cargo build --release -p
  frost_cli` from an empty build folder, two runs each: 17.6 and 18.5 s before, 19.5 and
  18.5 s after, so about one second, close to the spread between runs. The release `frost`
  binary went from 7,964,624 to 8,250,752 bytes (286,128 more), without link-time
  optimisation or stripping; that figure is `serde_json` together with all of
  `frost_remote`'s own new code, and the split between them is not measured. Not measured:
  other platforms, and CI.
- **`winit`**, added 22 Nov 2026 as 0.30.13 (released 2 Mar 2026), the newest stable
  release; 0.31 exists only as a beta (0.31.0-beta.4). Licence Apache-2.0. Features
  `rwh_06`, `x11`, `wayland` and `wayland-dlopen` only. Left out: `wayland-csd-adwaita`,
  which draws a title bar on Wayland compositors that draw none themselves (GNOME) and
  pulls in a font rasteriser, so on GNOME under Wayland the window has no title bar yet.
  Below `frost_platform` there are 29 crates on macOS (the `objc2` AppKit bindings), 13 on Windows
  and 58 on Linux (`x11-dl`, `x11rb`, `wayland-client`, `smithay-client-toolkit`, `xkbcommon-dl`, `rustix` and others), all
  under MIT, Apache-2.0, Zlib, BSD, ISC, Unlicense or Unicode-3.0. `Cargo.lock` grew from
  146 to 268 packages across all platforms. Measured on the development laptop (Apple M4
  Max, 14 cores, macOS), from an empty build folder: `cargo build --release -p
  frost_platform` took 6.3 s; `cargo build --release -p frost_cli` took 19.1 and 23.4 s (two
  runs), against 19.5 and 18.5 s before, so between nothing and a few seconds: the build
  is still bounded by `wgpu` and Luau, which compile beside it. The release `frost` binary
  went from 8,250,752 to 9,066,544 bytes (815,792 more; 7,119,424 stripped), without
  link-time optimisation; that figure is `winit` together with the window path of `wgpu`
  and the new code of `frost_platform`, `frost_profile` and `frost dev`, and the split is not
  measured. Linux: the workspace compiles, lints and passes its tests in a `rust:slim`
  container (arm64) with only `g++` added, so no X11 or Wayland development package is
  needed to build; the libraries are opened at run time. Not measured: Linux and Windows
  build time and size, CI, and whether a window opens on either.
- **`objc2-ui-kit` and `objc2-foundation`**, named by `frost_platform` for an iPhone since
  22 Dec 2026, at the 0.2.2 `winit` already brings there (MIT). `Cargo.lock` gains no
  package. The features asked for beyond `winit`'s own are the three classes of haptic
  feedback, `UIFeedbackGenerator`, `UIImpactFeedbackGenerator` and
  `UINotificationFeedbackGenerator`; `NSThread` gives the proof that a call is on the main
  thread.
- **`winit`, patched for iOS 27**, 5 Dec 2026 (the maintainers have not yet said
  yes to it: see the issue). `[patch.crates-io]` in `Cargo.toml` takes `winit` from
  `https://github.com/molenick/winit` at commit `94d6a23c` of its branch
  `uiscene-minimal-v0.30`, pinned by that revision: the 0.30.13 tag (`e9809ef5`) and one
  commit by the author of rust-windowing/winit#4723, "ios: support the UIScene lifecycle",
  which is open upstream and in no release (0.30.13 is the newest stable; 0.31.0-beta.4
  does not have it). The commit is 20 lines, read whole before it was taken: two more
  `objc2-ui-kit` features (`UIScene`, `UIWindowScene`, no new crate), a changelog line,
  and in `src/platform_impl/ios/window.rs` a new window is given the application's
  connected `UIWindowScene` on iOS 13 and later. Nothing outside `platform_impl/ios`
  changes, so macOS, Windows, Linux and Android build the code of 0.30.13. Without it
  iOS 27 starts no game built with its SDK: tried on the iOS 27.2 simulator, the
  released 0.30.13 with the scene manifest starts with a window 0 by 0 and draws nothing
  (`docs/export.md`, iOS). Licence Apache-2.0,
  as before. What it costs: the build fetches one git repository beside the registry
  (`Cargo.lock` holds the revision), a fork its owner could delete, and `dpi`, which
  `winit` takes from its own repository, is that tag's 0.1.1 in place of the registry's
  0.1.2 (only `winit` uses it). Drop the patch when a `winit` release has scene support.
  **7 Dec 2026, the fork moved to `https://github.com/joydle/winit`**, branch
  `ios-scene-fixes`, commit `6cba6f7f`, made by the maintainers' choice: the commit above and one
  more, about 25 lines in `src/platform_impl/ios/window.rs` and a changelog line. When a
  `UIWindowScene` is connected a new window is made in it (`initWithWindowScene`, then the
  asked frame), not made with `initWithFrame` and attached after: a window attached after
  keeps the safe-area insets of the screen held upright, so a landscape game was told top
  62, bottom 34 points instead of left and right 62 (iOS 27.2 simulator, iPhone 17). Still
  iOS only; the other platforms build 0.30.13's code. The fork is ours, so it cannot vanish;
  drop it when a `winit` release has both.
- **`android-activity`, patched and built for GameActivity**, 7 Dec 2026 (decided:
  GameActivity for every Android build, its cost accepted). `winit`'s
  `android-game-activity` feature in place of `android-native-activity` builds the crate's
  GameActivity glue (C from Android's games-sdk) into the player, which androidx's
  GameActivity loads; that Java is no crate, and comes into the apk by `frost export android
  --fetch` (`crates/frost_cli/src/export/game_activity.rs`, pinned by `game_activity.lock`, 42
  Apache-2.0 libraries, their licence in the apk's `licences.txt`). `[patch.crates-io]` takes
  `android-activity` from `https://github.com/joydle/android-activity` at `9b77b9df`: the
  v0.6.1 tag and one fix to the glue (rust-mobile/android-activity#261, rust-mobile/android-activity#262; the same in
  rust-mobile/android-games-sdk#1): when `android_main` returns while the glue waits for it to
  take a command, Android's main thread no longer waits for ever, so a game that ends by itself
  is finished. Licence MIT or Apache-2.0, as before; no crate is added (`simd_cesu8` was in the
  tree already). Measured on the API 36 emulator: cold start 69 to 112 ms (median), the apk
  835 KB larger. Drop the patch when a release has the fix.
- **`raw-window-handle`**, named 22 Nov 2026 as 0.6.2 (released 17 May 2024, more than 18
  months ago: it is a finished interface, and the version both `wgpu` 30 and `winit` 0.30
  require). Licence MIT, Apache-2.0 or Zlib. No dependencies. It was already in the tree
  through `wgpu`, so naming it adds no build time and no size. Why it crosses between
  crates is argued at the top of `crates/frost_gfx/src/lib.rs`.
- **`wgpu` on the web**, 23 Nov 2026: on `wasm32-unknown-emscripten` the manifest adds
  the `gles` feature, and `wgpu` becomes an optional dependency of `frost_gfx` (feature
  `wgpu`, on by default) so that the WebGPU player links none of it. Measured on the
  development laptop with emsdk 7.0.1 and the `ship` profile (named `web` then) (opt-level `z`, fat LTO, one
  codegen unit, `panic = "abort"`, strip), 2D fixture: the WebGL2 player is 3,159,783
  bytes of WebAssembly and 32,403 of JavaScript (1,182,083 and 11,536 with gzip); the
  WebGPU player, without `wgpu`, is 1,115,083 and 18,748 (453,819 and 8,000). Clean
  builds of one player: 44.3 s with `wgpu`, 22.1 s without. `wgpu` over WebGL2 calls two
  EGL 1.5 functions Emscripten does not have; `frost_platform/src/web.rs` supplies them as
  functions that do nothing.
- **`cc`**, named 23 Nov 2026 as a build dependency of `frost_gfx`, optional, used only
  with the `webgpu` feature. In the lock file as 1.11.3 (released 20 Nov 2026). Licence
  MIT or Apache-2.0. It was already in the tree, building Luau for `mlua`, with `shlex`
  and `find-msvc-tools`, so it adds no crate. It runs at build time and none of it is
  linked. Compiling `browser.c` is inside the 22.1 s above; its own time is not measured.
- **`zune-jpeg`**, added 29 Nov 2026 in `frost_assets`, optional (feature `jpeg`, which
  `cook` turns on), with `default-features = false` and no feature on. In the lock file as
  0.5.15, with its one dependency `zune-core` 0.5.3 (the same author's byte reader and
  options; its `log`, `serde` and `std` features off). Licence of both: MIT, Apache-2.0 or Zlib. Both were
  in the local registry; nothing else came with them. With no feature the crate is
  `#![forbid(unsafe_code)]` (its `x86` and `neon` features are what let `unsafe` in, and
  they pick a processor's path at run time whatever a decoder's options say, so they
  must stay off: a test in `frost_cli` holds the manifest line and the resolved graph),
  and what is left is whole-number arithmetic: the same file gives the same bytes on
  every machine, which nine kept files' checksums hold. Measured 29 Nov 2026 on an Apple
  M4 Max: built with and without `neon`, 59 files (50 from real scenes, to 8192 a side)
  decoded to the same bytes either way, and the scalar build took 6.03 s for all of them
  against 5.60 s; against libjpeg-turbo the kept files differ by at most 3 levels in a
  channel. `frost` grows by 150,080 bytes in a release build (21,623,200 to 21,773,280)
  and 640,272 in a debug one. Since 22 Dec 2026 a player links it too, when its game ships
  a JPEG (`frost export` asks for the feature `jpeg`): a JPEG then travels as its own
  file, where the PNG of its pixels was five to nine times as large. It adds 42,529 bytes
  with gzip to a web player (627,012 to 669,541, the smallest there is) and 99,312 to a
  macOS one (3,305,280 to 3,404,592); a game with none is the size it was. Chosen over
  `jpeg-decoder` (the `image` crate left it for this one; it has `rayon` on by default and
  reads lossless JPEG, which nothing here needs), which was not built or measured here.
  Known of 0.5.15 and worked around in `jpeg.rs`: asked for RGBA from a four-ink (CMYK, YCCK) file it writes wrong bytes, so those are asked
  for as RGB; and its strict mode accepts a file cut short in its last rows, so the
  reader requires the end marker itself. Not measured: the x86 feature's bytes (it is
  never built), decoding speed against other decoders, a build on Windows or Linux.
- **`flate2`**, named 23 Nov 2026 in `frost_cli`, default features (the pure-Rust
  `miniz_oxide`). In the lock file as 1.1.11 (released 6 Nov 2026). Licence MIT or
  Apache-2.0. It was already in the tree through `png`, with `miniz_oxide`, `crc32fast`
  and `adler2`, so it adds no crate and no build time. Its added size in `frost` is not
  measured on its own. The player does not link it (a test checks).
- **`miniz_oxide`**, named 23 Nov 2026 in `frost_remote`, optional (feature `render`),
  with `default-features = false` and only `with-alloc`: inflate and deflate in pure Rust,
  no SIMD feature. In the lock file as 0.9.1 (released 13 Mar 2026). Licence MIT, Zlib or
  Apache-2.0. Pulls in `adler2` (0BSD, MIT or Apache-2.0). Both were already in the tree
  through `flate2`, so it adds no crate and no build time. It is what the player reads
  sprite pictures with, and the player is what every browser downloads, so three ways
  were built and measured on the 2D fixture's web players (emsdk 7.0.1, `ship` profile (named `web` then),
  development laptop), as WebAssembly bytes, raw and with gzip:

  | Decoder | WebGPU player | WebGL2 player |
  | --- | --- | --- |
  | none (pictures refused) | 1,163,199 / 474,369 | 3,227,746 / 1,209,839 |
  | `image.rs` over `miniz_oxide` | 1,182,290 / 484,650 | 3,246,766 / 1,220,870 |
  | the `png` crate 0.18 | 1,252,372 / 522,913 | 3,316,910 / 1,257,662 |

  So reading PNG costs a browser 10 KB with gzip this way and 49 KB with the `png`
  crate, which carries a second inflate (`fdeflate`), interlacing and its encoder's
  shared parts. The reader in `image.rs` handles every colour type and bit depth,
  checks every chunk's CRC and the zlib checksum, and refuses interlaced files by name.
  The `png` crate stays where it was, behind `protocol`, to write captured frames; the
  player still does not link it (a test checks). Not measured: the native size on its
  own, other platforms, and decoding speed.
- **`raw-window-handle` in `frost_platform`**: on the web only, to hand the canvas to
  `frost_gfx` through the same two traits `winit` implements on a desktop. Same crate and
  version as above.
- **`serde_json` in `frost_cli`**: named directly since `frost dev --web` writes the messages
  it sends to a tab. Same crate, version and features as in `frost_remote`.
- **Player sizes**, 23 Nov 2026, development laptop. `frost_player` links 98 crates on
  macOS with every feature, against 110 for `frost`. Built natively with the `ship` profile (named `web` then):
  1,993,104 bytes with `render` only (the empty game; budget 5 MB) and 3,096,352 with
  `script` as well. A plain release build of `frost_player` is 8,396,336 bytes and of `frost`
  9,305,744, without link-time optimisation or stripping.
- **No WebSocket crate.** `frost dev --web` needs the server's half of the handshake and
  unmasked text frames: `crates/frost_cli/src/web_socket.rs` is 70 lines, before its tests, with a SHA-1
  checked against the FIPS 180 examples and the handshake checked against RFC 6455's.
- **No file-watching crate.** `frost dev` asks the file system for the modification time of
  the game's files once a frame (`crates/frost_platform/src/files.rs`): three files cost
  0.01 to 0.03 ms a frame, and a save is seen within one frame. `notify` would be needed
  for projects with thousands of files; there are none yet.
- **No base64 crate.** `frame.capture` returns a PNG as base64 text. The encoder is 15
  lines in `crates/frost_remote/src/commands.rs`, checked against the RFC 4648 test vectors.
- **No async runtime.** The servers read and write lines with blocking `std` I/O. `frost
  serve` uses one thread and one TCP client at a time; `frost dev` adds one thread per
  client that only carries lines to and from the thread that runs the game.
- **`cpal`**, added 23 Nov 2026 in `frost_audio`, optional (feature `device`), default
  features. In the lock file as 0.18.2 (released 16 Aug 2026). Licence Apache-2.0. Pulls
  in, on macOS, `coreaudio-rs`, `mach2`, `dasp_sample`, `num-derive` and four `objc2-*`
  sound crates; on Linux `alsa` and `alsa-sys`, which need the ALSA headers to build
  (`libasound2-dev`; CI installs them); on Windows the `windows` crates. The licence of
  every crate under it was read on four targets: 17 crates on macOS, 19 on Windows, 9 on
  Linux and 4 on the web target, each MIT, Apache-2.0, BSD-2-Clause or Zlib (one Windows
  crate adds Unicode-3.0 for its data tables). Eleven new entries in `Cargo.lock`. Measured on the
  development laptop with the `ship` profile, on a desktop export of Pong: the player is
  3,179,904 bytes without sound and 3,281,728 with it (+101,824). A clean release build of
  `frost_audio` takes 5.3 s with it and 0.4 s without. A game that lists no sounds is
  exported without it, so the empty game's budget is untouched. On the web it is not
  linked at all: there `cpal` has no sound for our target (`wasm32-unknown-emscripten`
  gets its silent host), so the page plays sound with the browser's Web Audio. That path
  costs, measured on Pong: 3,086 bytes of page (886 with gzip) and about 4,650 bytes of
  WebAssembly (2,360 with gzip) in each build; a game with no sounds carries neither.
- **No `kira`.** It was the first choice, and it was measured:
  kira 0.12.6 with cpal made the same player 3,315,408 bytes (+135,504), added twenty
  entries to `Cargo.lock` and took 6.9 s to build. It was not used because it depends,
  with no way to turn it off, on `triple_buffer`, whose licence is MPL-2.0, and because
  the script API is only what the browser does alike, which a mixer of 250 lines covers.
  That mixer takes no lock and asks for no memory in the device's thread, and is tested
  with no device: its tests fill a buffer and compare the samples.
- **No sound decoder crate.** WAV is read by 80 lines in `crates/frost_audio/src/wav.rs`.
  `symphonia` is MPL-2.0; `lewton` (Ogg Vorbis) has had no release since January 2021.
  Compressed music is a card on the board.
- **`gilrs`**, added 23 Nov 2026 as 0.11.2 (released 30 May 2026, its newest) in
  `frost_platform`, optional (feature `pads`), with its default features off and `xinput`
  on: no serde, and on Windows XInput only. Licence Apache-2.0 or MIT. `frost` has the
  feature, for `frost dev`; an exported player has it only when the game binds a pad key or
  stick, and a web player never (the page reads pads). `Cargo.lock` grew from 289 to 304
  packages. What it pulls in, with the release date of the version locked: `gilrs-core`
  0.6.8 (30 May 2026), `uuid` 1.29.3 (17 Nov 2026), `fnv` 1.0.7 (14 May 2020), `vec_map`
  0.8.2 (6 May 2020); on macOS `objc2-io-kit` 0.3.2 and `objc2-core-foundation` 0.3.2 (4
  Oct 2025); on Linux `libudev-sys` 0.1.4 (7 Jan 2018), `nix` 0.31.4 (17 Nov 2026),
  `inotify` 0.11.5 (14 Aug 2026) and `inotify-sys` 0.1.8 (7 Jul 2026); on Windows
  `rusty-xinput` 1.3.0 (17 Dec 2023), `lazy_static` 1.5.1 (1 Oct 2026) and `winapi` 0.3.9
  (26 Jun 2020). All MIT, Apache-2.0, Zlib or ISC. **Five are past the 18-month rule**:
  `fnv`, `vec_map`, `libudev-sys`, `rusty-xinput` and `winapi`. Each is a finished leaf
  (a hash, a map, and bindings to system interfaces that do not change), and `gilrs`
  itself is maintained; they were accepted on that ground by a maintainer, and are to be
  looked at again if `gilrs` goes quiet. Measured on the development laptop (Apple M4
  Max, macOS arm64), `ship` profile: the exported `fixtures/blank` player is 3,432,944
  bytes with the feature and 3,279,760 without (153,184 more); the empty game, which
  binds no pad, is 2,093,120 bytes and does not link it. A clean release build of
  `gilrs` alone took about 3.6 s. Linux needs the libudev headers to build with the
  feature (`libudev-dev` on Debian and Ubuntu). Not measured: Linux and
  Windows sizes and build times. Not run: no pad has been plugged into a build of this
  engine; what is tested is the seating of pads as they come and go.

- **`wasmprinter`**, added 11 Dec 2026 to `frost_cli` behind its `dotnet` feature (the
  download with C#), default features off. It pulls in `wasmparser` 0.258.3 (the same
  repository, wasm-tools), `anyhow` and `termcolor`: all Apache-2.0 WITH LLVM-exception OR
  Apache-2.0 OR MIT, or MIT OR Apache-2.0 (`anyhow`), or Unlicense OR MIT (`termcolor`), each
  package with its licence files, which `scripts/release` puts in the download with C#
  (`licences(..., dotnet=True)`); `cargo deny check licenses` passes with and without the
  feature. Measured 11 Dec 2026 on an Apple M4 Max, a release binary stripped with LTO that
  prints a module: 933,584 bytes against 302,608 for the same binary without it, so about
  631 KB, 1.8% of the r488 `frost` with C# (34,436,720 bytes). The plain `frost` and every
  player are unchanged. It keeps a module's alignments as written, so an access Fusion
  proved inside the memory (`align=1`, "Checks proved away") reads as such.

- **`quinn-udp`**, added 19 Dec 2026 as 0.6.3 (released 30 Sep 2026) to `frost_remote`
  behind its `relay` feature, `default-features = false` (no `tracing`, no `log`), and
  without `fast-apple-datapath`: on macOS it reads one datagram a call, with Apple's
  public calls only. Licence MIT OR Apache-2.0. It pulls in `socket2` 0.6.7 (MIT OR
  Apache-2.0, new to the lock) and `libc` (already ours); `cfg_aliases` builds it (already
  ours). Measured 19 Dec 2026 on an Apple M4 Max in a scratch crate outside the repository
  (deleted after), from an empty target folder: a clean release build 1.4 s at a load of
  17, and 7.2 KB more in a release binary that sends and reads one datagram. No player and
  no other build of `frost` has it. Its `unsafe` is its own (the `sendmsg`, `recvmsg` and
  `recvmmsg` calls); ours stays `forbid`. What it changes, measured, is in
  `docs/multiplayer.md`, "Through one relay".

- **`chacha20poly1305`, `x25519-dalek` and `blake3`**, added 19 Dec 2026 to `frost_remote`
  behind its `relay` feature only (the maintainers' decision of that day, with `blake3`
  chosen over `blake2`): `chacha20poly1305` 0.11.0 (28 Jun 2026, Apache-2.0 OR MIT,
  `default-features = false`), `x25519-dalek` 3.0.0 (6 Jul 2026, BSD-3-Clause,
  `static_secrets` and `zeroize` only), `blake3` 1.8.9 (1 Dec 2026, CC0-1.0 OR Apache-2.0
  OR Apache-2.0 WITH LLVM-exception, `pure` only: no C, no assembly; its `build.rs` runs
  `cc` only without `pure`). Together they add 23 crates to the lock, all MIT, Apache-2.0,
  BSD-3-Clause or CC0 among their choices; `cargo deny check licenses` passes. Measured on
  an Apple M4 Max in scratch crates outside the repository (deleted after), clean release
  builds: 3.5 s, 2.4 s and 2.3 s, and 21 KB, 23 KB and 24 KB more in a release binary.
  Their `unsafe` is theirs (SIMD backends, constant-time selects); ours stays `forbid`.
  The case for each, and the alternatives weighed, is `docs/design/net-relay-deps.md`;
  what they cost the relay a datagram is `docs/multiplayer.md`, "Through one relay".
  Since 22 Dec 2026 they are behind `relayed`, which the player of a game that names a relay
  has too, a browser's among them, and no other player.
  Measured on `fixtures/duel/link.toml`, exported with its relay and without (22 Dec 2026,
  gzip -9 of the module and its script): 1,735,674 and 1,568,622 bytes with WebGPU, 2,506,203
  and 2,343,328 with WebGL2, so 167 and 163 KB for the network, the relay's client and these.

## Where each fork and copied source stands

What the engine carries from another project, and the exact place in that project it is at.
To see what changed upstream since, compare that tag or commit with upstream's newest. A line
here changes in the same commit that moves the source.

| Source | Upstream | At | Carried as |
| --- | --- | --- | --- |
| `android-activity` | https://github.com/rust-mobile/android-activity | tag v0.6.1 and one commit, `9b77b9df95f42b1a03660bba492da59df0260658` (upstream's open rust-mobile/android-activity#262) | a fork, https://github.com/joydle/android-activity, branch `gameactivity-wait-destroyed`; `[patch.crates-io]` in Cargo.toml |
| `winit` | https://github.com/rust-windowing/winit | 0.30.13 and the UIScene commits of rust-windowing/winit#4723, with one fix: `6cba6f7f` | a fork, https://github.com/joydle/winit, branch `ios-scene-fixes`; `[patch.crates-io]` in Cargo.toml |
| Box2D | https://github.com/erincatto/box2d | release 3.2.0 | C source, `crates/frost_physics/box2d` |
| Jolt Physics | https://github.com/jrouwe/JoltPhysics | release 5.7.0 | C++ source, `crates/frost_physics/jolt` |
| Recast and Detour | https://github.com/recastnavigation/recastnavigation | release 1.6.0 | C++ source, `crates/frost_physics/recast` |
| Basis Universal | https://github.com/BinomialLLC/basis_universal | release 1.16 | C++ source, `crates/frost_assets/basis` |
| Zstandard | https://github.com/facebook/zstd | release 1.4.9 (as Basis Universal 1.16 carries it) | C source, `crates/frost_assets/basis/zstd` |
| simde | https://github.com/simd-everywhere/simde | release 0.8.2, `simde/wasm/simd128.h` amalgamated, with the change marked `COLDWAVE` | one header, `crates/frost_script/simde` |
| meshoptimizer | https://github.com/zeux/meshoptimizer | release 0.25, the parts `crates/frost_assets/src/meshopt.rs` names | Rust, ported |
| musl's maths | https://musl.libc.org | 1.2 | C#, `crates/frost_script/dotnet/lib/Musl.cs` |
