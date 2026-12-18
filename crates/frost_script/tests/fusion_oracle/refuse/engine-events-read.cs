// Fusion refuses: line 11: `foreach` is not in Fusion, the part of C# that runs with no .NET under it: `foreach (Event hit in Events.Read("hit")) body.X[0] += (float)hit.Number;`
// `Events.Read` gives a list whose `foreach` makes an enumerator; `Events.Count` and `Events.At` are the same events with none.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        foreach (Event hit in Events.Read("hit")) body.X[0] += (float)hit.Number;
    }
}
