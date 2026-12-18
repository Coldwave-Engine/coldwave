// Fusion refuses: line 13: `Array.Sort` of these (Fusion has `Array.Copy`, `Clear`, `IndexOf`, `Fill`, `Reverse`, `Sort`, `BinarySearch` and `Empty` of arrays of one type) is not in Fusion, the part of C# that runs with no .NET under it: `Array.Sort(keys, items)`
// `Array.Sort` of two arrays, one by the other: not one of the forms Fusion has.
using System;
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        int[] keys = { 2, 1 };
        float[] items = { 1f, 2f };
        Array.Sort(keys, items);
        body.X[0] = items[0];
    }
}
