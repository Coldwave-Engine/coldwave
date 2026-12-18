// Fusion refuses: line 5: `Early` reads `Y` as it begins, before `Y` is given its value (C# gives a class's static fields their values in the order written, so .NET reads 0 there, and Fusion has a `static readonly` number given a constant as that constant everywhere: declare `Y` first, or make it `const`): it is not in Fusion, the part of C# that runs with no .NET under it
// A static field given the value of a `static readonly` number declared after it: .NET reads 0 there, where Fusion would read the constant.
using Coldwave;
[FusionCompile]
public static class Early
{
    static int x = Y;
    static readonly int Y = 7;
    public static void Step(float dt, BodyColumns body) { body.X[0] = x; }
}
