// Fusion refuses: line 7: `Two` and `One` read each other's static fields as they begin (neither can begin first): it is not in Fusion, the part of C# that runs with no .NET under it
// Two classes whose static fields are each given a value read from the other's: neither can begin first.
using Coldwave;
[FusionCompile]
public static class One { public static int A = Two.B + 1; }
[FusionCompile]
public static class Two
{
    public static int B = One.A + 1;
    public static void Step(float dt, BodyColumns body) { body.X[0] = One.A + B; }
}
