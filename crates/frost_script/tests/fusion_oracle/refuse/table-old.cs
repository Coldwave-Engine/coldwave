// Fusion refuses: line 12: `Table.Number` (a table in Fusion has `new Table()`, `Set`, `Remove`, `Has`, `GetNumber`, `GetString`, `GetBool`, `Count` and `foreach` over its `Paths`) is not in Fusion, the part of C# that runs with no .NET under it: `Data.Get("data/waves.toml").Number("first.count")`
// A table's names from before (W0314) tell the engine once for each line that used one; Fusion has the names of now.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
#pragma warning disable CS0618
        body.X[0] = (float)Data.Get("data/waves.toml").Number("first.count");
#pragma warning restore CS0618
    }
}
