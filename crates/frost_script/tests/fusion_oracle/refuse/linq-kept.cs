// Fusion refuses: line 11: a query that is kept, handed on or given back (.NET runs one each time it is asked; written where its answer is, with `Count`, `Any`, `All`, `First`, `Sum`, `Min`, `Max`, `Average`, `ToArray`, `ToList` or a `foreach` at its end, it is one loop) is not in Fusion, the part of C# that runs with no .NET under it: `a.Where(x => x > 0)`
// .NET runs a query kept in a name each time it is asked, over the list as it is then: no one loop is that.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    public static int Count(int[] a)
    {
        var up = a.Where(x => x > 0);
        return up.Count() + up.Sum();
    }
}
