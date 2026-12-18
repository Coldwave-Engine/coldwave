# A game on the kit

`flight.cs` is written the way C# from another engine is written, on the kit a game gets
with `frost add kit` (docs/kit.md): a ship flies from buoy to buoy by `Vector3.MoveTowards`
and `Quaternion.Slerp` towards `LookRotation`, a moon under it goes round in the ship's own
frame, a lamp's colour follows `Color.HSVToRGB`, `Time` is a `Clock` the game keeps, and
its launch is a `Sequence`: a wait in seconds, a second of growing, two waits for a leg
of the flight. Everything it keeps is a struct of numbers in `[State]`.

`kit/` is the engine's kit as `frost add kit` writes it, byte for byte: `frost_cli`'s
`tests/csharp/kit.rs` fails when it is not, and `frost_script`'s `tests/csharp_kit.rs`
holds every member of it to a value. The recording is held by `frost test`, put back at
every checkpoint by `frost test --restore`, compiled ahead of time for the desktop
(`tests/csharp_aot.rs`) and played in a browser (`tests/web_csharp.rs`): one checksum.
