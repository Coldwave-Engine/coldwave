// Fusion refuses: line 6: the class above `Marked`, `Plain`, is not marked `[FusionCompile]`: it is not in Fusion, the part of C# that runs with no .NET under it
// What a class above gives a marked class is compiled with it, so it must be marked too.
using Coldwave;
public class Plain { public int N; }
[FusionCompile]
public sealed class Marked : Plain { public int M; }
[FusionCompile]
public static class Marks
{
    public static void Step(float dt, BodyColumns body) { body.X[0] = new Marked().M; }
}
