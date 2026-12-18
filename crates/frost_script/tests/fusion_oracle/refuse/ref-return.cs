// Fusion refuses: line 8: giving back by `ref` what is not an element, an object's field, a static field, a field of a struct in one or what such a method gives (a local or a parameter is gone when the method returns, a list's element moves when the list grows) is not in Fusion, the part of C# that runs with no .NET under it: `x`
// A method that gives back a `ref` to its parameter: the place could be the caller's local,
// which has no address in Fusion (its locals are the function's own).
using Coldwave;
[FusionCompile]
public static class Refs
{
    static ref int Same(ref int x) => ref x;
    public static void Step(float dt, BodyColumns body) { int a = 1; body.X[0] = Same(ref a); }
}
