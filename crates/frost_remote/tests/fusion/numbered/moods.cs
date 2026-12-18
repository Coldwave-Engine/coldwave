using Coldwave;

// The game's first library, before `minds.cs` in the project file though after it by
// name: its classes are numbered first, as the project lists the libraries.
[FusionCompile]
public abstract class Mood
{
    public int Depth;
    public abstract int Feel(int seen);
}

[FusionCompile]
public sealed class Low : Mood
{
    public override int Feel(int seen) => seen - ++Depth;
}

[FusionCompile]
public sealed class High : Mood
{
    public override int Feel(int seen) => seen + (Depth += 3);
}
