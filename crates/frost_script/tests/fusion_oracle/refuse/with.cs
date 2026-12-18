// Fusion refuses: line 13: this (With) is not in Fusion, the part of C# that runs with no .NET under it: `pair with { A = body.Rows }`
// `with`: a copy of a record with some of it changed.
using System;
using System.Collections.Generic;
using Coldwave;
public record struct Pair(int A, int B);
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var pair = new Pair(1, 2);
        var other = pair with { A = body.Rows };
        body.X[0] = other.A;
    }
}
