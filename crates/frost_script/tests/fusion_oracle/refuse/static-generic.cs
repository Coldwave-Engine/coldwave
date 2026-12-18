// Fusion refuses: line 7: the static field `Made` of a class with type parameters (each list of types would have fields of its own) is not in Fusion, the part of C# that runs with no .NET under it: `Box<int>.Made`
// A static field of a class with type parameters: each list of types would have fields of its own.
using Coldwave;
[FusionCompile]
public static class Uses
{
    public static void Step(float dt, BodyColumns body) { body.X[0] = Box<int>.Made; }
}
public static class Box<T> { public static int Made; }
