// Fusion refuses: line 11: `Dictionary.TrimExcess` (a dictionary in Fusion has `new`, `d[k]`, `Add`, `TryAdd`, `TryGetValue`, `ContainsKey`, `Remove(key)`, `Clear`, `Count` and `foreach` over it, its `Keys` or its `Values`) is not in Fusion, the part of C# that runs with no .NET under it: `d.TrimExcess()`
// What Fusion's dictionary has is listed: the rest (here `TrimExcess`, which moves entries) is refused, not guessed.
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Trim
{
    public static void Step(float dt, BodyColumns body)
    {
        var d = new Dictionary<int, int> { [1] = 2 };
        d.TrimExcess();
        body.X[0] = d.Count;
    }
}
