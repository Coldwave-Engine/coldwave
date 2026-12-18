// Fusion refuses: line 10: an `enum` as text (it is written by its name) is not in Fusion, the part of C# that runs with no .NET under it: `Kind.Stone`
// An `enum` as text is written by its name, which Fusion has not.
using Coldwave;
public enum Kind { Koi, Stone }
[FusionCompile]
public static class Words
{
    public static void Step(float dt, BodyColumns body)
    {
        string said = $"{Kind.Stone}";
        body.X[0] = said.Length;
    }
}
