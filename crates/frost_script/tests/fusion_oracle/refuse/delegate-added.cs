// Fusion refuses: line 13: an operator on `System.Action<int>` is not in Fusion, the part of C# that runs with no .NET under it: `all += More`
// A delegate is one function: several joined with `+=` are not Fusion's.
using System;
using Coldwave;
[FusionCompile]
public static class Asks
{
    static int total;
    static void More(int x) { total += x; }
    public static int Asked(int n)
    {
        Action<int> all = More;
        all += More;
        all(n);
        return total;
    }
}
