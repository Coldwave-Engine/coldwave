// Fusion refuses: line 8: a `ref` to an element of an array of two ranks named where it could become another array, or with an index that changes something (name the array in a local first) is not in Fusion, the part of C# that runs with no .NET under it: `ref int c = ref all[1, k];`
// A `ref` to an element of an array of two ranks held by a static field that may be given another array: its address is taken only where the array is named so that nothing can change it (a local, `this`, a `readonly` field), with indices that change nothing.
using Coldwave;
[FusionCompile]
public static class Cells
{
    static int[,] all = new int[2, 2];
    public static int Made(int k) { ref int c = ref all[1, k]; c = 5; return all[1, 1]; }
}
