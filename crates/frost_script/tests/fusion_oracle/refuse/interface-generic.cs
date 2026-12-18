// Fusion refuses: line 10: calling `IMaker<float>.Make` (a `[FusionCompile]` class calls only methods of `[FusionCompile]` classes) is not in Fusion, the part of C# that runs with no .NET under it: `maker.Make()`
// An interface with type parameters is not one of the script's interfaces Fusion has yet.
using Coldwave;
public interface IMaker<T> { T Make(); }
[FusionCompile]
public sealed class Ones : IMaker<float> { public float Make() => 1f; }
[FusionCompile]
public static class Makers
{
    public static void Step(float dt, BodyColumns body) { IMaker<float> maker = new Ones(); body.X[0] = maker.Make(); }
}
