// Fusion refuses: line 10: this mix of a vector of floats with bits (`&` and `|` take a mask on one side, `AndNot` and `ConditionalSelect` a mask where it chooses, `^` and `~` masks only: a mask is what a compare gives, so a not-a-number's own bits never decide a lane) is not in Fusion, the part of C# that runs with no .NET under it: `v ^ w`
// The sign of a not-a-number differs from one processor to the next; `^` of two floats would show it.
using System.Runtime.Intrinsics;
using Coldwave;
[FusionCompile]
public static class Bits
{
    public static void Step(float dt, BodyColumns body)
    {
        var (v, w) = (Vector128.Create(dt), Vector128.Create(body.X[0])); body.X[1] = (v ^ w).GetElement(0);
    }
}
