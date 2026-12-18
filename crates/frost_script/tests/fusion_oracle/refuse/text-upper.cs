// Fusion refuses: line 11: `string.ToUpper` of these (Fusion has `StartsWith`, `EndsWith`, `IndexOf` and `LastIndexOf` of a string with no `StringComparison` or with `Ordinal`, which is how .NET compares here with none, `CompareTo`, `Contains`, `Substring`, `Split`, `Replace`, `Trim`, `TrimStart`, `TrimEnd`, `PadLeft`, `PadRight`, `ToUpperInvariant`, `ToLowerInvariant`, `Length`, `==` and `[i]`) is not in Fusion, the part of C# that runs with no .NET under it: `("koi" + body.Rows).ToUpper()`
// `ToUpper` with no culture named is not Fusion's yet (the engine's .NET has no culture, so it answers as `ToUpperInvariant`, which Fusion has).
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = ("koi" + body.Rows).ToUpper().Length;
    }
}
