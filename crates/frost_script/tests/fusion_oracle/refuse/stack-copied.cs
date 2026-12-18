// Fusion refuses: line 13: this way of making a `List` is not in Fusion, the part of C# that runs with no .NET under it: `new List<int>(spare)`
// A list made from a stack takes its items from the top down, which the list a stack is
// kept as does not say: its `ToArray()` does.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var spare = new Stack<int>();
        var all = new List<int>(spare);
        body.X[0] = all.Count;
    }
}
