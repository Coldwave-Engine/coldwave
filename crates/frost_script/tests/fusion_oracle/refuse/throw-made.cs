// Fusion refuses: line 15: throwing a `Counted` this way (Fusion keeps what is thrown as its kind, its line and its words: its class may keep nothing of its own, and its constructor may only hand a message on to the class above) is not in Fusion, the part of C# that runs with no .NET under it: `throw new Counted("too many");`
// .NET runs the constructor of what is thrown. Fusion makes no object, so a constructor that does more than hand its message on would not run.
using System;
using Coldwave;
public class Counted : Exception
{
    public static int Made;
    public Counted(string message) : base(message) { Made++; }
}
[FusionCompile]
public static class Thrower
{
    public static int Thrown(int n)
    {
        if (n > 0) throw new Counted("too many");
        return n;
    }
}
