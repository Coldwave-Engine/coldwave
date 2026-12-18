// Fusion refuses: line 12: `throw` of what is not made where it is thrown (Fusion keeps what is thrown as its kind, its line and its words, not as an object: write `throw new ...`) is not in Fusion, the part of C# that runs with no .NET under it: `throw made;`
// What is thrown is kept as its kind, its line and its words, never as an object: an exception made in one place and thrown in another has nowhere to be.
using System;
using Coldwave;
[FusionCompile]
public static class Kept
{
    static Exception Made(int n) => new InvalidOperationException("no");
    public static int Thrown(int n)
    {
        Exception made = Made(n);
        if (n > 0) throw made;
        return n;
    }
}
