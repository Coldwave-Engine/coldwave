// Fusion refuses: line 12: a local of type `System.Collections.Generic.IEnumerable<string>` is not in Fusion, the part of C# that runs with no .NET under it: `var paths = table.Paths;`
// A table's paths are gone over with `foreach`; handed on as a sequence they are .NET's.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        Table table = Data.Get("data/waves.toml");
        var paths = table.Paths;
        body.X[0] = paths == null ? 0 : 1;
    }
}
