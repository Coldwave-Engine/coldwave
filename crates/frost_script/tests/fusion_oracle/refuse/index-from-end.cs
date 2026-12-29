// Fusion refuses: line 12: writing to an element counted from the end (`a[^1]` is read, and written as `a[a.Length - 1]`) is not in Fusion, the part of C# that runs with no .NET under it: `xs[^1]`
// An element counted from the end is read; written, the place is found another way, which is not Fusion's yet.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var xs = new List<int> { 1, body.Rows };
        xs[^1] = 2;
        body.X[0] = xs[1];
    }
}
