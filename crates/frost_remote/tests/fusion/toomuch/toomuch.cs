using Coldwave;

// A static field given an array of 200 million numbers at its second step: 1.6 GB, past
// the 1 GiB Fusion's persistent heap grows to. Fusion's machine code refuses the step in
// words that name the limit and the fix.
[FusionCompile]
public static class TooMuch
{
    static double[] all = new double[1];
    static int steps;

    public static void Step(float dt, MoteColumns mote)
    {
        steps++;
        if (steps == 2) all = new double[200000000];
        mote.Seen[0] = steps + all.Length;
    }
}
