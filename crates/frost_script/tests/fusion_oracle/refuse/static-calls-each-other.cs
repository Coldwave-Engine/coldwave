// Fusion refuses: line 5: `Bb` and `Aa` read each other's static fields as they begin (neither can begin first): it is not in Fusion, the part of C# that runs with no .NET under it
// A class whose beginning calls a method of a class whose own beginning reads the first's static field: under .NET the second begins in the middle of the first.
using Coldwave;
[FusionCompile] public static class Aa { public static int x = Bb.Poke(); public static int y = 5; public static void Step(float dt, BodyColumns body) { body.X[0] = x + y + Bb.Seen(); } }
[FusionCompile] public static class Bb { static int seen = Aa.y; public static int Poke() => 0; public static int Seen() => seen; }
