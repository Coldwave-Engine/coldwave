// Fusion refuses: line 10: a `ref` local that is not an element, an object's field or a row of a column (only those have a place a `ref` can point to) is not in Fusion, the part of C# that runs with no .NET under it: `ref int r = ref count;`
// A `ref` points into the step's arena; a local has no place there.
using Coldwave;
[FusionCompile]
public static class Refs
{
    public static void Step(float dt, BodyColumns body)
    {
        int count = 0;
        ref int r = ref count;
        r++;
    }
}
