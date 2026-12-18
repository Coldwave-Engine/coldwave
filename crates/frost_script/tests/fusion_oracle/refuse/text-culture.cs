// Fusion refuses: line 10: `string.StartsWith` of these (Fusion has `StartsWith`, `EndsWith`, `IndexOf` and `LastIndexOf` of a string with no `StringComparison` or with `Ordinal`, which is how .NET compares here with none, `CompareTo`, `Contains`, `Substring`, `Split`, `Replace`, `Trim`, `TrimStart`, `TrimEnd`, `PadLeft`, `PadRight`, `ToUpperInvariant`, `ToLowerInvariant`, `Length`, `==` and `[i]`) is not in Fusion, the part of C# that runs with no .NET under it: `"koi".StartsWith("k", StringComparison.InvariantCultureIgnoreCase)`
// A `StringComparison` that is not `Ordinal`: a culture's rules or letters of either case, which Fusion has not. With none named a text is compared by code units, as the engine's .NET compares it, and compiles.
using System;
using Coldwave;
[FusionCompile]
public static class Words
{
    public static void Step(float dt, BodyColumns body)
    {
        bool first = "koi".StartsWith("k", StringComparison.InvariantCultureIgnoreCase);
        if (first) body.X[0] = 1f;
    }
}
