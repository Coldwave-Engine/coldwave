// Fusion refuses: line 15: handing by `in` a field of the struct the method is called on, to a method that changes the struct (the method would see the field change as it writes it, and Fusion hands it a copy) is not in Fusion, the part of C# that runs with no .NET under it: `in c.X`
// A struct's method that changes the struct, handed a field of that struct by `in`: under .NET it reads through the parameter what it wrote to the field. Fusion hands it a copy.
using Coldwave;
[FusionCompile] public struct Cell
{
    public int X;
    public int Read(in int n) { X = 7; return n; }
}
[FusionCompile]
public static class Owns
{
    public static int Own(int x)
    {
        Cell c = default;
        return c.Read(in c.X);
    }
}
