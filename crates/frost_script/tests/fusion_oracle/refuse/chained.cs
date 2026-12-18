// Fusion refuses: line 8: a constructor that calls another constructor is not in Fusion, the part of C# that runs with no .NET under it: `Pair`
// A struct's constructor that hands on to another (a class's calls it on the object).
using Coldwave;
[FusionCompile]
public struct Pair
{
    public int A, B;
    public Pair(int a) : this(a, a) { }
    public Pair(int a, int b) { A = a; B = b; }
}
[FusionCompile]
public static class Pairs
{
    public static void Step(float dt, BodyColumns body) { body.X[0] = new Pair(2).B; }
}
