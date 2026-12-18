// Fusion refuses: line 11: passing by `ref` what is not a local, a row of a column or a static field (an element or an object's field could be reached another way while the method runs) is not in Fusion, the part of C# that runs with no .NET under it: `ref all[1]`
// An element of an array handed by `ref`: the method could reach the array another way, and Fusion hands it the value.
using Coldwave;
[FusionCompile]
public static class Refs
{
    static void Bump(ref int x) { x += 1; }
    public static void Step(float dt, BodyColumns body)
    {
        int[] all = new int[4];
        Bump(ref all[1]);
        body.X[0] = all[1];
    }
}
