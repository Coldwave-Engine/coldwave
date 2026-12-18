// Fusion refuses: line 9: `Writes` writes `Other.Count`, another class's static field, as it begins (which of the two classes begins first would show): it is not in Fusion, the part of C# that runs with no .NET under it
// A static constructor that writes another class's static field: which class begins first would show.
using Coldwave;
[FusionCompile]
public static class Other { public static int Count; }
[FusionCompile]
public static class Writes
{
    static Writes() { Other.Count = 5; }
    static int own = 1;
    public static void Step(float dt, BodyColumns body) { body.X[0] = own + Other.Count; }
}
