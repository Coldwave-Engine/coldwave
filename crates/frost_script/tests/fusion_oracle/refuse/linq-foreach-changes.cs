// Fusion refuses: line 11: changing a list of the same items inside a `foreach` over a query of one is not in Fusion, the part of C# that runs with no .NET under it: `a.Add(x)`
// .NET stops at the next item when the body of a `foreach` changed the list its query goes over.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    public static int Grow(List<int> a)
    {
        foreach (int x in a.Where(x => x > 0)) a.Add(x);
        return a.Count;
    }
}
