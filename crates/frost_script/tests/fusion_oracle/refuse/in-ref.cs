// Fusion refuses: line 8: handing one local to one call by `in` and by `ref` or `out` (the method would see through the one what it writes through the other) is not in Fusion, the part of C# that runs with no .NET under it: `in n`
// Under .NET both name one place, so what the method writes through the `ref` it reads through the `in`. Fusion hands a copy of each.
using Coldwave;
[FusionCompile]
public static class Looks
{
    static int Seen(in int n, ref int m) { m = 5; return n; }
    public static int Asked(int k) { int n = k; return Seen(in n, ref n); }
}
