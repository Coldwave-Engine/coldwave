// Fusion refuses: line 9: `Distinct` in a query (Fusion has `Where` and `Select`, and at the end `Count`, `Any`, `All`, `First`, `FirstOrDefault`, `Sum`, `Min`, `Max`, `Average`, `ToArray`, `ToList` or a `foreach`; instead: a `HashSet`: its `Add` says whether the item is new) is not in Fusion, the part of C# that runs with no .NET under it: `a.Distinct()`
// What was met is a set, made where the loop is.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    public static int Different(int[] a) => a.Distinct().Count();
}
