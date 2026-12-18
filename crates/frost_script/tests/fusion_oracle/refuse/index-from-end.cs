// Fusion refuses: line 13: this (ImplicitIndexerReference) is not in Fusion, the part of C# that runs with no .NET under it: `xs[^1]`
// An index counted from the end, `list[^1]`: written `list[list.Count - 1]` it compiles.
using System;
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var xs = new List<int> { 1, body.Rows };
        body.X[0] = xs[^1];
    }
}
