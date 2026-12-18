// Fusion refuses: line 15: reading and writing at once (`+=`, `++`) what a method gives back by `ref` (take it in a `ref` local first) is not in Fusion, the part of C# that runs with no .NET under it: `Next().W`
// `+=` on a field of what a method gives back as an address: the method would be called twice.
using Coldwave;
public struct Cell { public float W; }
[FusionCompile]
public static class Refs
{
    static Cell[] cells = new Cell[4];
    static int count;
    static ref Cell Next() => ref cells[count++ % 4];
    public static void Step(float dt, BodyColumns body)
    {
        ref Cell one = ref Next();
        one.W = dt;
        Next().W += dt;
    }
}
