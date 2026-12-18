// Fusion refuses: line 13: this (CoalesceAssignment) is not in Fusion, the part of C# that runs with no .NET under it: `xs ??= new int[2]`
// `a ??= b`: written out as `if (a == null) a = b;` it compiles.
using System;
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        int[]? xs = null;
        xs ??= new int[2];
        body.X[0] = xs.Length;
    }
}
