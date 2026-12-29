// Fusion refuses: line 12: a `foreach` whose name is not of the answers' own type is not in Fusion, the part of C# that runs with no .NET under it: `foreach (long x in a.Where(x => x > 0)) sum += x;`
// C# converts each answer to the name's type: the name here is the answer itself.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    public static long Sum(int[] a)
    {
        long sum = 0;
        foreach (long x in a.Where(x => x > 0)) sum += x;
        return sum;
    }
}
