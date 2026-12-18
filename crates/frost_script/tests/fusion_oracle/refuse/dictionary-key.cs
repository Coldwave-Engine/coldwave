// Fusion refuses: line 8: a `System.Collections.Generic.Dictionary<float, int>` (a dictionary in Fusion has keys of `int`, `long`, `string` or `Thing`, or a tuple of those, and values Fusion has) is not in Fusion, the part of C# that runs with no .NET under it: `new Dictionary<float, int>().Count`
// A dictionary's keys are `int`, `long` or `string`: those are the ones whose equality Fusion has as .NET does.
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Keys
{
    public static void Step(float dt, BodyColumns body) { body.X[0] = new Dictionary<float, int>().Count; }
}
