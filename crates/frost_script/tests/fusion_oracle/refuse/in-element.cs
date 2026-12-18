// Fusion refuses: line 8: handing an element of a `int[]` by `in` to `Seen`, where `Seen` writes an element of a `int[]` (.NET's method reads the element where it is, and Fusion hands it what was there at the call, which is the same only when nothing can write an element of that type while it runs) is not in Fusion, the part of C# that runs with no .NET under it: `in all[1]`
// C# hands a method the place of what it takes by `in`, so it sees the element change when anything writes an array of its type while it runs: here the method writes it itself, and Fusion hands what was there at the call.
using Coldwave;
[FusionCompile]
public static class Looks
{
    static int Seen(in int n, int[] all) { all[1] = 5; return n; }
    public static int Asked(int k) { var all = new int[] { 1, 2, 3 }; return Seen(in all[1], all); }
}
