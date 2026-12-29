// Fusion refuses: line 10: what `Where` asks of each item as anything but a lambda written in the call (`x => x.Hp > 0`) is not in Fusion, the part of C# that runs with no .NET under it: `Up`
// A lambda is written in the loop; a method's name is a function to call through a delegate.
using System;
using System.Collections.Generic; using System.Linq;
using Coldwave;
[FusionCompile]
public static class Asked
{
    static bool Up(int x) => x > 0;
    public static int Count(int[] a) => a.Where(Up).Count();
}
