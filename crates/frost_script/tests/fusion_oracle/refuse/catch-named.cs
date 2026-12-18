// Fusion refuses: line 12: reading the exception a `catch` names (Fusion keeps what is thrown as its kind, its line and its words, not as an object) is not in Fusion, the part of C# that runs with no .NET under it: `catch (Oops oops) { return oops.Message.Length; }`
// There is no exception object to read: its message is words the player is told, not a string of the step's.
using System;
using Coldwave;
public class Oops : Exception { public Oops(string message) : base(message) { } }
[FusionCompile]
public static class Catcher
{
    public static int Caught(int n)
    {
        try { if (n > 0) throw new Oops("above"); return n; }
        catch (Oops oops) { return oops.Message.Length; }
    }
}
