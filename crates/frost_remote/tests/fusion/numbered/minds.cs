using Coldwave;

// A library both scripts are compiled with: a line of classes, one kept by each script.
[FusionCompile]
public abstract class Mind
{
    public int Turns;
    public abstract int Think(int seen);
}

[FusionCompile]
public sealed class Calm : Mind
{
    public override int Think(int seen) => ++Turns + seen;
}

[FusionCompile]
public sealed class Keen : Mind
{
    public override int Think(int seen) => (Turns += 2) * seen;
}
