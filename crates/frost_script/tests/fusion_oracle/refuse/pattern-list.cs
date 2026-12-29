// Fusion refuses: line 12: this pattern is not in Fusion, the part of C# that runs with no .NET under it: `[1, ..]`
// A pattern of a value's fields, items and type is compiled; one of what stands where in an array is not Fusion's yet.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        int[] xs = { 1, body.Rows };
        body.X[0] = xs is [1, ..] ? 1 : 0;
    }
}
