# Fusion asks the engine, in a mixed game

Three C# scripts, in this order: `spawn.cs` (marked `[FusionCompile]`: Fusion's),
`judge.cs` (no mark: .NET's) and `tally.cs` (Fusion's). The two that are Fusion's ask the
engine while they step (find, get, set, spawn, despawn, send, random, input, tuning, a
sound at a thing, the engine's maths, a timer, a tween, the frame's size, where a thing is
placed); the one between them reads the events the first sent in the same step and writes
a text it makes as it runs, which Fusion does not compile yet. Each reads what the one
before it wrote in the same step, so the order is part of the game.

Under `frost run`, `frost dev` and `frost test` all three run in .NET, as any C#. An
export of it is a mixed game: the marked scripts as Fusion compiled them, the other as
.NET compiled it, stepped by one host in this order (docs/fusion-native.md, "Mixed
games").

`fusion.toml` is the same game without `judge.cs`: Fusion has it whole, so its web
export is Fusion's module alone in the page, asking the engine as it steps. Its `replay`
is .NET's run of it.

`checksums.txt` holds the whole world's checksum at steps 0 to 180 under .NET, measured on
macOS arm64 with .NET 11; the test never rewrites it. Run `cargo test -p frost_remote
--features dotnet,fusion-native --lib session::fusion`: it holds the mixed game through
the native door to .NET alone, every byte of every column and what is heard, at every
step. The recording is in `game.toml`; its `replay` is the run's checksum, so `frost test`
(with C#) plays it as every other fixture.
