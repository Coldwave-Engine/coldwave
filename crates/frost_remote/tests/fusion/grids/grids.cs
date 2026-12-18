// Fusion's: arrays of two ranks (docs/fusion-native.md, "Arrays of two ranks"), in the
// shapes a 3D kart racer writes them: a static table of rows of values, read by a row the
// step works out; and an object's `int[races, karts]` made in its constructor, filled in
// loops, written and compared. Also a compound write, a `ref` to an element, one handed by
// `in`, an element
// whose index is worked out by a call that changes what is read next, the sizes read back,
// and the array in a static field replaced by a new one of another shape.
using Coldwave;

public sealed class Run
{
    public const int Races = 4;
    public readonly int[,] Place = new int[Races, 3];
    public int Race;

    public Run()
    {
        for (int r = 0; r < Races; r++) for (int i = 0; i < 3; i++) Place[r, i] = -1;
    }
}

[FusionCompile]
public static class Grids
{
    static readonly float[,] DEPTH = { { .40f, .24f }, { .38f, .18f }, { .34f, .03f } };
    static Run run = new Run();
    static double[,] heat = new double[2, 2];
    static int turn;

    static int Turn() { turn++; return turn % 2; }

    static double Twice(in double v) => v * 2;

    public static void Step(float dt, MoteColumns mote)
    {
        int n = (int)mote.Seen[0];
        mote.Seen[0] = n + 1;
        int f = 1 + n % 3;
        float lv0 = DEPTH[f - 1, 0], lv1 = DEPTH[f - 1, 1];
        run.Place[run.Race, n % 3] = n;
        if (n % 5 == 4) { run.Race = (run.Race + 1) % Run.Races; }
        if (n % 17 == 16) run = new Run();
        int a = n % 3, b = (n + 1) % 3, last = run.Race;
        int order = run.Place[last, a] != run.Place[last, b] ? run.Place[last, a] - run.Place[last, b] : 0;
        heat[Turn(), turn % 2] += n * 0.5;
        heat[0, 1]++;
        var h = heat;
        ref double c = ref h[1, 0];
        c = c * 0.5 + 1;
        h[1, 1] = Twice(in h[1, 1]) * 0.25 + lv1;
        if (n % 9 == 8) heat = new double[heat.GetLength(0) + 1, 2];
        double sum = 0;
        for (int i = 0; i < heat.GetLength(0); i++) for (int j = 0; j < heat.GetLength(1); j++) sum += heat[i, j];
        string places = "";
        for (int r = 0; r < Run.Races; r++) places += $"{run.Place[r, 0]},{run.Place[r, 1]},{run.Place[r, 2]};";
        World.Set(World.Find("board"), "Text", "text", $"{n}: {lv0:F2} {lv1:F2} {order} {places} {sum:F2} {heat.Length} {DEPTH.Length}");
        for (int row = 1; row < mote.Rows; row++) mote.Seen[row] = (float)heat[row % heat.GetLength(0), row % 2] + DEPTH[row % 3, row % 2];
    }
}
