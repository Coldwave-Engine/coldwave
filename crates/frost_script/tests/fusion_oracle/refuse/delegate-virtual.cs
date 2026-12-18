// Fusion refuses: line 13: a method of a struct, or one chosen while the step runs (`virtual`, `abstract`, `override`, an interface's), given as a delegate is not in Fusion, the part of C# that runs with no .NET under it: `shape.Sides`
// A delegate is the number of one function; which method a virtual call runs is chosen by the object while the step runs.
using System;
using Coldwave;
[FusionCompile] public class Shape { public virtual int Sides() => 0; }
[FusionCompile] public class Square : Shape { public override int Sides() => 4; }
[FusionCompile]
public static class Asks
{
    public static int Asked(int n)
    {
        Shape shape = new Square();
        Func<int> sides = shape.Sides;
        return sides() + n;
    }
}
