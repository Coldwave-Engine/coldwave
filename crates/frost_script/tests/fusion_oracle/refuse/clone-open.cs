// Fusion refuses: line 10: turning a `object` into a `Crate` is not in Fusion, the part of C# that runs with no .NET under it: `(Crate)MemberwiseClone()`
// `MemberwiseClone` makes an object of the class the object is, which for a class that others may stand below is chosen while the step runs; a sealed class's copy is compiled.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public class Crate
{
    public int Weight = 3;
    public Crate Again() => (Crate)MemberwiseClone();
}
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        body.X[0] = new Crate().Again().Weight;
    }
}
