// Fusion refuses: line 12: `using` of a `System.Collections.Generic.List<int>.Enumerator` (Fusion has it of the script's own classes and structs, whose `Dispose` is one method the script wrote) is not in Fusion, the part of C# that runs with no .NET under it: `using (var each = new List<int>().GetEnumerator()) { body.X[0] = body.Rows; }`
// `using` of one of .NET's own: `Dispose` is called as a method of the script's own that Fusion compiled, and an enumerator's is .NET's.
using System;
using System.Collections.Generic;
using Coldwave;

[FusionCompile]
public static class Refused
{
    public static void Step(float dt, BodyColumns body)
    {
        using (var each = new List<int>().GetEnumerator()) { body.X[0] = body.Rows; }
    }
}
