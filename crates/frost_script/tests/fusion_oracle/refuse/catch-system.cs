// Fusion refuses: line 11: catching `System.Exception` (Fusion catches the script's own exception classes and the engine's `EngineError`; what .NET throws itself, as for an index past the end, no object or a division by zero, stops the step, and a `catch` that could take one of those is not one Fusion can keep) is not in Fusion, the part of C# that runs with no .NET under it: `catch (Exception) { return -1; }`
// Under .NET this clause takes the index past the end. Fusion does not keep which of .NET's exceptions a stop of its own checks is, so it cannot take it or leave it as .NET would.
using System;
using Coldwave;
[FusionCompile]
public static class Catcher
{
    public static int Caught(int[] few, int n)
    {
        try { return few[n]; }
        catch (Exception) { return -1; }
    }
}
