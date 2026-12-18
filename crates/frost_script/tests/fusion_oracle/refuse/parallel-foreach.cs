// Fusion refuses: line 9: `Parallel.ForEach` (write `Parallel.For(0, items.Length, i => ...)` with `items[i]`) is not in Fusion, the part of C# that runs with no .NET under it: `Parallel.ForEach(all, (ref Spark s) => s.X += dt)`
// The engine's `Parallel.ForEach` runs under .NET; Fusion writes only `Parallel.For` as the loop it is.
using Coldwave;
public struct Spark { public float X; }
[FusionCompile]
public static class Sparks
{
    static readonly Spark[] all = new Spark[8];
    public static void Step(float dt, BodyColumns body) { Parallel.ForEach(all, (ref Spark s) => s.X += dt); }
}
