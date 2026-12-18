// Fusion refuses: line 11: `string.Split` of these (Fusion has `StartsWith`, `EndsWith`, `IndexOf` and `LastIndexOf` of a string with no `StringComparison` or with `Ordinal`, which is how .NET compares here with none, `CompareTo`, `Contains`, `Substring`, `Split`, `Replace`, `Trim`, `TrimStart`, `TrimEnd`, `PadLeft`, `PadRight`, `ToUpperInvariant`, `ToLowerInvariant`, `Length`, `==` and `[i]`) is not in Fusion, the part of C# that runs with no .NET under it: `("a b" + body.Rows).Split(new[] { (char)32, (char)44 }, StringSplitOptions.RemoveEmptyEntries)`
// `Split` that leaves out the empty parts, or takes several characters: Fusion has it by one character or one string.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = ("a b" + body.Rows).Split(new[] { (char)32, (char)44 }, StringSplitOptions.RemoveEmptyEntries).Length;
    }
}
