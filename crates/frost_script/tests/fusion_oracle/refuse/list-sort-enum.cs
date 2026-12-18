// Fusion refuses: line 13: `List.Sort` of a `Hue` (an `enum`'s own order is not in Fusion yet: sort the numbers under them, or `Sort(Method)` by a method of the script's) is not in Fusion, the part of C# that runs with no .NET under it: `hues.Sort()`
// A list of an `enum` sorted by its own order, which .NET compares another way than a number.
using System;
using System.Collections.Generic;
using Coldwave;
public enum Hue { Red, Green }
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        var hues = new List<Hue> { Hue.Green, Hue.Red };
        hues.Sort();
        body.X[0] = (int)hues[0];
    }
}
