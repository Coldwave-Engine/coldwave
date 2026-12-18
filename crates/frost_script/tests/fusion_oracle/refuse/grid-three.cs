// Fusion refuses: line 7: a local of type `int[*,*,*]` is not in Fusion, the part of C# that runs with no .NET under it: `var all = new int[2, 2, 2];`
// An array of three ranks: Fusion has arrays of one rank and of two.
using Coldwave;
[FusionCompile]
public static class Cubes
{
    public static int Made(int k) { var all = new int[2, 2, 2]; all[1, 1, 1] = k; return all[1, 1, 1]; }
}
