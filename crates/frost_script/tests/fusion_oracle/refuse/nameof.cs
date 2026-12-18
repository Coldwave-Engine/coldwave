// Fusion refuses: line 12: this (NameOf) is not in Fusion, the part of C# that runs with no .NET under it: `nameof(body)`
// `nameof`: a constant text C# works out, which the walk does not take yet.
using System;
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = nameof(body).Length;
    }
}
