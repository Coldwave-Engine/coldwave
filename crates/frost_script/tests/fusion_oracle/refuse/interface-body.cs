// Fusion refuses: line 10: calling `Size` of a `Pebble`, whose body for it is not a class's (an interface's own body for a method) is not in Fusion, the part of C# that runs with no .NET under it: `one.Size()`
// An interface's own body for a method (a default) is not in Fusion: a class has every body.
using Coldwave;
public interface IHasSize { float Size() => 1f; }
[FusionCompile]
public sealed class Pebble : IHasSize { }
[FusionCompile]
public static class Pebbles
{
    public static void Step(float dt, BodyColumns body) { IHasSize one = new Pebble(); body.X[0] = one.Size(); }
}
