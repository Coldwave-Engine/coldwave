// Fusion refuses: line 13: an operator of the script's own on nullables (C# calls it only when each side has a value) is not in Fusion, the part of C# that runs with no .NET under it: `a + b`
// An operator of the script's own lifted to nullables (`a + b` of two `V?`): C# calls it only when both have a value, which Fusion does not write out.
using Coldwave;
[FusionCompile]
public struct V
{
    public float x;
    public static V operator +(V a, V b) { V c; c.x = a.x + b.x; return c; }
}
[FusionCompile]
public static class Lifted
{
    public static float Sum(float k) { V? a = new V { x = k }, b = null; V? c = a + b; return c.HasValue ? c.Value.x : -1; }
}
