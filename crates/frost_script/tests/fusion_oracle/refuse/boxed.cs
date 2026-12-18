// Fusion refuses: line 10: turning a `Stone` into a `IWeighs` is not in Fusion, the part of C# that runs with no .NET under it: `new Stone { Mass = 2f }`
// A struct as an interface is a copy in a box: no object of a Fusion class, so the world is not closed.
using Coldwave;
public interface IWeighs { float Weight(); }
[FusionCompile]
public struct Stone : IWeighs { public float Mass; public float Weight() => Mass; }
[FusionCompile]
public static class Stones
{
    public static void Step(float dt, BodyColumns body) { IWeighs one = new Stone { Mass = 2f }; body.X[0] = one.Weight(); }
}
