// Fusion refuses: line 12: this way of calling is not in Fusion, the part of C# that runs with no .NET under it: `Sum(1, 2, body.Rows)`
// A `params` array is the array C# makes of what is written; a `params` span is made another way and is not Fusion's yet.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    static int Sum(params ReadOnlySpan<int> xs) => xs.Length;
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = Sum(1, 2, body.Rows);
    }
}
