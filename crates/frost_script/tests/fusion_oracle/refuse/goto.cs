// Fusion refuses: line 13: this (Labeled) is not in Fusion, the part of C# that runs with no .NET under it: `again:`
// A label and `goto`: Fusion's trees have loops, `break` and `continue`.
using System;
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        int k = body.Rows;
    again:
        if (k < 3) { k++; goto again; }
        body.X[0] = k;
    }
}
