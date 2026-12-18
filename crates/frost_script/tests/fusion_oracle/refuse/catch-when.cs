// Fusion refuses: line 12: a `catch` with `when` (.NET asks it before the `finally`s between the throw and the `catch` have run) is not in Fusion, the part of C# that runs with no .NET under it: `n > 5`
// .NET asks a `when` in its first pass, before any `finally` between the throw and the clause has run; Fusion runs each `finally` on the way.
using System;
using Coldwave;
public class Oops : Exception { public Oops(string message) : base(message) { } }
[FusionCompile]
public static class Catcher
{
    public static int Caught(int n)
    {
        try { if (n > 0) throw new Oops("above"); return n; }
        catch (Oops) when (n > 5) { return -1; }
    }
}
