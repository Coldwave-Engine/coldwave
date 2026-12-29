// Fusion refuses: line 9: a query of `decimal` is not in Fusion, the part of C# that runs with no .NET under it: `(decimal)x`
// A `decimal` is no number Fusion has.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    public static int Count(int[] a) => a.Select(x => (decimal)x).Count(x => x > 0);
}
