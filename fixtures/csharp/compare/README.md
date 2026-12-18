# Which text is first, and by how much

`compare.cs` asks `string.Compare(a, b)` and `a.CompareTo(b)` of 24 texts each with each,
one text a step, and folds every number into what it keeps (`Kept.Hash`, the least, the
most and the last). C# fixes the sign of such a number and not its size; with invariant
globalization, which .NET has on every route of the engine's, it is how far apart
the first two code units that differ are, or the difference of the lengths, and Fusion
gives that number (docs/fusion-native.md, "Text compared by culture"). The texts are the
ones a culture's rules treat otherwise (a soft hyphen, an accent composed and not, a pair
of surrogates and half of one), none, nothing, and long texts that differ only at their
ends, which .NET compares several characters at a time.

`replay` in `game.toml` is the run under `frost run` (.NET on the host, held to the code
units' numbers on 87 million cases by `StartsProof.cs`). The tests hold every other route
to it, the world's checksum after each of its 48 steps: compiled ahead of time for a
desktop, Fusion's machine code, and in a browser .NET compiled ahead of time, .NET
interpreted and Fusion's module.
