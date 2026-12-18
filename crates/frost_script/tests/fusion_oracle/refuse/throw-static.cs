// Fusion refuses: line 11: throwing a `Loud`, whose class has a static constructor (.NET runs it before the first `Loud` is made, and throws another exception if it throws; Fusion makes no object of what is thrown, and would not run it: give the class no static constructor) is not in Fusion, the part of C# that runs with no .NET under it: `throw new Loud();`
// .NET runs a class's static constructor before the first object of the class is made, and throws its own exception if that throws: Fusion makes no object of what is thrown, and would run nothing.
using System;
using Coldwave;
public class Loud : Exception { static Loud() { throw new Exception(); } }
[FusionCompile]
public static class Thrower
{
    public static int Thrown(int n)
    {
        try { throw new Loud(); }
        catch (Loud) { return 1; }
    }
}
