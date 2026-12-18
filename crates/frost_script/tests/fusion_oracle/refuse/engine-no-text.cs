// Fusion refuses: line 7: giving `World.Print` no text (`null`) for `line`, which .NET's library reads and throws for is not in Fusion, the part of C# that runs with no .NET under it: `null`
// Under .NET the library reads the text's length and throws: an empty line printed would be another game.
using Coldwave;
[FusionCompile]
public static class Lines
{
    public static void Step(float dt, BodyColumns body) { World.Print(null!); }
}
