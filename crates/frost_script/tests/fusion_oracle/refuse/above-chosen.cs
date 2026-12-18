// Fusion refuses: line 7: `Crate` is made by a constructor of `Carton` that C# chooses and gives values it left out (write a constructor for `Crate` that says `: base(...)`): it is not in Fusion, the part of C# that runs with no .NET under it
// With no constructor of its own, a class is made by the one above it that takes nothing: here C# makes an empty array for it.
using Coldwave;
[FusionCompile]
public class Carton { public int Sum; public Carton(params int[] more) { foreach (int one in more) Sum += one; } }
[FusionCompile]
public class Crate : Carton { }
[FusionCompile]
public static class Dock
{
    public static void Step(float dt, BodyColumns body) { body.X[0] = new Crate().Sum; }
}
