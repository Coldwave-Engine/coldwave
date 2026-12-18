// Fusion refuses: line 7: a struct's method that changes the struct, called on a static field or an object's field (it would change a copy of it: take it into a local, call the method there, and put it back) is not in Fusion, the part of C# that runs with no .NET under it: `bag.Add(2)`
// A struct's method that changes the struct, called on a static field: .NET changes the field where it is.
using Coldwave;
[FusionCompile] public struct Bag { public int N; public void Add(int n) { N += n + Bags.Seen(); } }
[FusionCompile] public static class Bags {
    static Bag bag;
    public static void Step(float dt, BodyColumns body) { bag.Add(2); body.X[0] = bag.N; }
    public static int Seen() => bag.N;
}
