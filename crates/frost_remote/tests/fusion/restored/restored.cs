// A script's `OnRestore`, which the engine calls after the game was put back, before the
// script next steps, as under .NET. Its class is not marked: Fusion compiles it whole all the
// same, and its static fields are its own, which the world does not keep. A cache there is
// emptied by `OnRestore`, and a count of the calls is written into the world, so a put back
// that does not call it leaves another world than .NET's.
using Coldwave;

[State]
public struct Counted
{
    public int Steps;
}

public static class Restored
{
    static int cache;
    static int restored;

    public static void Step(float dt, MoteColumns mote, ref Counted kept)
    {
        kept.Steps++;
        cache += kept.Steps;
        for (int row = 0; row < mote.Rows; row++)
        {
            mote.Steps[row] = kept.Steps;
            mote.Cache[row] = cache;
            mote.Restored[row] = restored;
        }
    }

    public static void OnRestore()
    {
        cache = 0;
        restored++;
    }
}
