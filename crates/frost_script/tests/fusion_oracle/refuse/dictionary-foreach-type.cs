// Fusion refuses: line 11: a `foreach` whose name is not of the keys' or the values' own type is not in Fusion, the part of C# that runs with no .NET under it: `foreach (byte key in seen.Keys) body.X[0] = key;`
// C# converts each key to the name's type (256 is 0 as a `byte`): the name here is the key itself.
using System.Collections.Generic;
using Coldwave;
[FusionCompile]
public static class Keys
{
    public static void Step(float dt, BodyColumns body)
    {
        var seen = new Dictionary<int, int> { [256] = 1 };
        foreach (byte key in seen.Keys) body.X[0] = key;
    }
}
