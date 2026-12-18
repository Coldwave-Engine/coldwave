// Fusion refuses: line 5: `Sets` writes `Other.at`, another class's static field, as it begins (which of the two classes begins first would show): it is not in Fusion, the part of C# that runs with no .NET under it
// A beginning that writes a field of another class's static struct: a write of that static field.
using Coldwave;
public struct Spot { public int X; }
[FusionCompile] public static class Sets { static int mine = Put(); static int Put() { Other.at.X = 50; return 1; } public static void Step(float dt, BodyColumns body) { body.X[0] = mine + Other.at.X; } }
[FusionCompile] public static class Other { public static Spot at; }
