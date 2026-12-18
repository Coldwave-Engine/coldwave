// Fusion refuses: line 9: handing an element of a `int[]` by `in` to `Seen`, where `Seen` hands a `int[]` to `Array.Fill`, which could write an element (.NET's method reads the element where it is, and Fusion hands it what was there at the call, which is the same only when nothing can write an element of that type while it runs) is not in Fusion, the part of C# that runs with no .NET under it: `in all[1]`
// An element of an array handed by `in` to a method that gives an array of its type to .NET, which could write any element of it while the method runs.
using Coldwave;
using System;
[FusionCompile]
public static class Looks
{
    static int Seen(in int n, int[] all) { Array.Fill(all, 5); return n; }
    public static int Asked(int k) { var all = new int[] { 1, 2, 3 }; return Seen(in all[1], all); }
}
