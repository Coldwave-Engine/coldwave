// Fusion refuses: line 12: a function inside the body of a `foreach` over `Concat` is not in Fusion, the part of C# that runs with no .NET under it: `foreach (int one in a.Concat(b)) { Func<int> twice = () => one * 2; sum += twice(); }`
// The body of a `foreach` over two lists joined is written twice, and a function inside it would be too.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Joined
{
    public static int Sum(List<int> a, List<int> b)
    {
        int sum = 0;
        foreach (int one in a.Concat(b)) { Func<int> twice = () => one * 2; sum += twice(); }
        return sum;
    }
}
