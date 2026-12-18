// Fusion refuses: line 12: handing by `in` a local that a function inside the method writes, or keeps to read later (the method would see what the function writes while it runs, and Fusion hands it a copy: hand it by value, or a copy of it in another local) is not in Fusion, the part of C# that runs with no .NET under it: `in n`
// Under .NET an `in` parameter is the caller's own local: a lambda that writes the local while the method runs is seen through it. Fusion hands the method a copy.
using System;
using Coldwave;
[FusionCompile]
public static class Shares
{
    static int Read(in int n, Action change) { change(); return n; }
    public static int Shared(int x)
    {
        int n = 1;
        return Read(in n, () => { n = 7; });
    }
}
