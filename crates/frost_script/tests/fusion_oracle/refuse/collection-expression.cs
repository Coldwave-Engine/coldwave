// Fusion refuses: line 12: this (CollectionExpression) is not in Fusion, the part of C# that runs with no .NET under it: `[1, 2, body.Rows]`
// A collection written in square brackets: which type it makes is chosen by where it is put.
using System;
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        int[] xs = [1, 2, body.Rows];
        body.X[0] = xs[2];
    }
}
