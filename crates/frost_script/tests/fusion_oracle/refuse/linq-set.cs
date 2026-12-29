// Fusion refuses: line 9: a query over a `System.Collections.Generic.HashSet<int>` (Fusion has them over an array, a list and a string) is not in Fusion, the part of C# that runs with no .NET under it: `a`
// Queries go over arrays, lists and strings.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    public static int Count(HashSet<int> a) => a.Count(x => x > 0);
}
