# Fusion's recorded world

`control.luau` turns recorded input into a numeric column and replaces an entity.
Two marked C# scripts then run in order. Their identical class names test module
namespacing; the first also keeps numbers, a boolean and a `Thing`. A Transform-only
entity makes component row indices differ, and replacement reuses an entity slot.

`checksums.txt` holds the complete world's checksum at steps 0–60. These values
were measured on macOS arm64 with .NET 11, independently matched by our emitted
module under Node, and are never rewritten by the test. The Node test uses the
actual page door, including a memory grow, and compares worlds at every step.
The input recording is in `game.toml`. Its `replay` holds the run's checksum, so `frost test` (with C#)
plays it as every other fixture; its last world is step 60 of `checksums.txt`.

Run `cargo test --offline -p frost_remote --features dotnet --lib session::fusion`.
The test explicitly skips if Node or the .NET SDK is unavailable. Neither a hash
of columns alone nor the checksum of only the final world substitutes for this list.
