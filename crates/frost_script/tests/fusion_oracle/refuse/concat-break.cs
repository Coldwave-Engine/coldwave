// Fusion refuses: line 10: a `break` out of a `foreach` over `Concat` (it would leave two loops) is not in Fusion, the part of C# that runs with no .NET under it: `foreach (int one in a.Concat(b)) if (one > 3) break;`
// A `break` out of a `foreach` over two lists joined would have to leave both of the loops Fusion writes for it.
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Joined
{
    public static int First(List<int> a, List<int> b)
    {
        foreach (int one in a.Concat(b)) if (one > 3) break;
        return 0;
    }
}
