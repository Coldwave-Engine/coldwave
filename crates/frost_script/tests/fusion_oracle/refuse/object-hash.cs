// Fusion refuses: line 21: calling `object.GetHashCode` (a `[FusionCompile]` class calls only methods of `[FusionCompile]` classes) is not in Fusion, the part of C# that runs with no .NET under it: `crate.GetHashCode()`
// An object's own `GetHashCode`, which .NET makes from where the object is: no two runs, nor
// two routes, need agree, and Fusion moves what it makes (the collector, functions written
// once), so it must never be a number a script can read.
using System;
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public sealed class Crate
{
    public int Size;
}

[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        Crate crate = new Crate();
        body.X[0] = crate.GetHashCode();
    }
}
