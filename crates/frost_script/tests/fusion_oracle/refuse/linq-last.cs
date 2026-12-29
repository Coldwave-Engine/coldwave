// Fusion refuses: line 9: `Last` in a query (Fusion has `Where` and `Select`, and at the end `Count`, `Any`, `All`, `First`, `FirstOrDefault`, `Sum`, `Min`, `Max`, `Average`, `ToArray`, `ToList` or a `foreach`; instead: `xs[^1]` of an array, `list[list.Count - 1]` of a list) is not in Fusion, the part of C# that runs with no .NET under it: `a.Last()`
// .NET goes from the end for some, and over all of them for others.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    public static int Last(int[] a) => a.Last();
}
