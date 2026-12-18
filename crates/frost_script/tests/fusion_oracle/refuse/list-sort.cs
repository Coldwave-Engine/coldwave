// Fusion refuses: line 13: `List.BinarySearch` of a `string` (Fusion sorts a whole list or array of strings, `Sort()` and `Sort(string.CompareOrdinal)`, by the characters as .NET does here; a search or a part of one by a string's own order is not in it yet) is not in Fusion, the part of C# that runs with no .NET under it: `names.BinarySearch("b")`
// A sorted list of strings searched by their own order: `Sort()` of strings is Fusion's (by code units, as the engine's .NET sorts), the search is not yet.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var names = new List<string> { "b", "a" };
        names.Sort();
        body.X[0] = names.BinarySearch("b");
    }
}
