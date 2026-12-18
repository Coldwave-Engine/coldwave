# What a step makes

`heap.cs` is one marked C# script whose step makes, every step, an array (every speed,
sorted), a `List<int>` (the fast rows, less the first), an object of a `[FusionCompile]`
class (a grid of counts, with a `ref` local into its array), a struct whose method changes
it, a `stackalloc` span, and a seeded `System.Random`. Under Fusion all of it comes from
the step's arena, which the next step starts empty (docs/fusion-native.md, "The step's
arena"); under .NET it is the garbage collector's. The two must leave the same world.

`checksums.txt` holds the whole world's checksum at steps 0–120, measured under .NET 11 on
macOS arm64 (`frost run --headless --steps N`). The gates hold Fusion to them: the page's
own door in node (`frost_remote`'s `session::fusion`), the machine code `frost export`
makes and plays (and the same C# for x86_64 under Rosetta, by tape), and the web player in
Chrome (`web_csharp`). `replay` in `game.toml` is the run's checksum, so `frost test` plays
it as every other fixture. The tests never rewrite either.
