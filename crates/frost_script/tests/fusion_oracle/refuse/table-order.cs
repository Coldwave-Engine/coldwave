// Fusion refuses: line 11: naming what a method is given out of its order is not in Fusion, the part of C# that runs with no .NET under it: `new Table().Set(value: 2.0, path: "x")`
// What a table's `Set` is given is worked out in the order it is written, which is its own.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var table = new Table().Set(value: 2.0, path: "x");
        body.X[0] = table.Has("x") ? 1 : 0;
    }
}
