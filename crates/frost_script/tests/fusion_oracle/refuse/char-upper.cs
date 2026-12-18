// Fusion refuses: line 11: calling `char.ToUpper` (a `[FusionCompile]` class calls only methods of `[FusionCompile]` classes) is not in Fusion, the part of C# that runs with no .NET under it: `char.ToUpper((char)(97 + body.Rows))`
// `char.ToUpper` with no culture named is not Fusion's yet (the engine's .NET has no culture, so it answers as `char.ToUpperInvariant`, which Fusion has).
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = char.ToUpper((char)(97 + body.Rows));
    }
}
