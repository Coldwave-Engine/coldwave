using Coldwave;

// A class not marked `[FusionCompile]`: its static field is not kept with the world on
// either route. Every fifth step throws after the field was counted.
public static class Main
{
    static int count;

    public static void Step(float dt, MoteColumns mote)
    {
        count++;
        mote.Seen[0] = count;
        if (count % 5 == 0) throw new System.InvalidOperationException("the fifth step");
    }
}
