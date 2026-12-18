// Fusion refuses: line 11: `half` is written by a function inside `Counted`, or read by a delegate made there, and is not a plain local or parameter of a type Fusion has (a `foreach`'s name, a `ref`, an `out` or a pattern's name cannot be kept in a closure object): it is not in Fusion, the part of C# that runs with no .NET under it
// A name a delegate writes lives in a closure object made where its block begins; an `out` name declared in an expression has no block that is its own.
using System;
using Coldwave;
[FusionCompile]
public static class Counts
{
    static bool Half(int n, out int half) { half = n / 2; return n % 2 == 0; }
    public static int Counted(int n)
    {
        if (!Half(n, out int half)) return 0;
        Action more = () => half++;
        more();
        return half;
    }
}
