// Fusion refuses: line 10: `string.IndexOf` of these (Fusion has `StartsWith`, `EndsWith`, `IndexOf` and `LastIndexOf` of a string with no `StringComparison` or with `Ordinal`, which is how .NET compares here with none, `CompareTo`, `Contains`, `Substring`, `Split`, `Replace`, `Trim`, `TrimStart`, `TrimEnd`, `PadLeft`, `PadRight`, `ToUpperInvariant`, `ToLowerInvariant`, `Length`, `==` and `[i]`) is not in Fusion, the part of C# that runs with no .NET under it: `("koi koi" + body.Rows).IndexOf("k", 4)`
// `IndexOf` of a string from a place: Fusion searches from the start. A 4 there is a place, and was once read as `StringComparison.Ordinal`, whose number is 4.
using System;
using Coldwave;
[FusionCompile]
public static class Words
{
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = ("koi koi" + body.Rows).IndexOf("k", 4);
    }
}
