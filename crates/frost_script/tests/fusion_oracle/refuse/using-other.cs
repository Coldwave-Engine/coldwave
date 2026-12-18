// Fusion refuses: line 10: `using` of a `System.IO.MemoryStream` (Fusion has it of the script's own classes and structs, whose `Dispose` is one method the script wrote) is not in Fusion, the part of C# that runs with no .NET under it: `using (var held = new System.IO.MemoryStream()) return n;`
// `Dispose` is called as a method of the script's own that Fusion compiled; .NET's own classes are not Fusion's.
using System;
using Coldwave;
[FusionCompile]
public static class User
{
    public static long Used(int n)
    {
        using (var held = new System.IO.MemoryStream()) return n;
    }
}
