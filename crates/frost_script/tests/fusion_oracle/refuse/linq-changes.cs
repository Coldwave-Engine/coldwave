// Fusion refuses: line 9: changing a list of the same items inside a query over one is not in Fusion, the part of C# that runs with no .NET under it: `a.Remove(x)`
// What .NET does when a lambda changes the list gone over depends on the operator: `Count` goes on over the list as it was, `Sum` stops.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    public static int Count(List<int> a) => a.Where(x => a.Remove(x)).Count();
}
