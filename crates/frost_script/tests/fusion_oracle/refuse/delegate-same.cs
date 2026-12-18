// Fusion refuses: line 12: comparing two delegates (which function one stands for is not a number Fusion gives out) is not in Fusion, the part of C# that runs with no .NET under it: `one == two`
// .NET compares the functions and their targets; Fusion gives out neither a function's number nor an address as something to compare.
using System;
using Coldwave;
[FusionCompile]
public static class Asks
{
    static int Twice(int x) => x * 2;
    public static int Asked(int n)
    {
        Func<int, int> one = Twice, two = Twice;
        return one == two ? n : 0;
    }
}
