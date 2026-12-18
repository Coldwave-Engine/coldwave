// Fusion refuses: line 10: a function inside a method of a generic (each copy of the method would need a copy of it): it is not in Fusion, the part of C# that runs with no .NET under it
// A generic method is written once for each list of types; a function inside it would need a copy for each, named apart.
using System;
using Coldwave;
[FusionCompile]
public static class Asks
{
    static T Pick<T>(T a, T b, bool first)
    {
        T Chosen() => first ? a : b;
        return Chosen();
    }
    public static int Asked(int n) => Pick(n, 3, n > 0);
}
