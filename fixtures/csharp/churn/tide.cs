using System.Collections.Generic;
using Coldwave;

// A second script in the same module, with a line of classes of its own: the collector
// goes over the static fields of both, and a swell is not taken for a box because the
// two scripts number their classes alike.
[FusionCompile]
public abstract class Wave
{
    public int Height;
    public abstract int Reach();
}

[FusionCompile]
public class Swell : Wave
{
    public string Name;
    public override int Reach() => Height + Name.Length;
}

[FusionCompile]
public class Breaker : Wave
{
    public Wave Under;
    public override int Reach() => Height * 3 + (Under != null ? Under.Height : 0);
}

[FusionCompile]
public static class Tide
{
    static int turns;
    static string mark = "low";
    static readonly List<Wave> waves = new List<Wave>();

    public static void Step(float dt, DriftColumns drift)
    {
        turns++;
        mark = "tide " + turns;
        // A breaker holds the swell under it, which the list may have let go of by then.
        Wave last = waves.Count > 0 ? waves[waves.Count - 1] : null;
        Wave made;
        if (turns % 3 == 0) made = new Breaker { Height = turns, Under = last is Swell ? last : null };
        else made = new Swell { Height = turns, Name = "s" + turns };
        waves.Add(made);
        if (waves.Count > 6) waves.RemoveAt(0);
        int reach = mark.Length;
        foreach (Wave wave in waves) reach += wave.Reach();
        for (int i = 0; i < drift.Rows; i++) drift.Vy[i] += ((reach + i) % 7 - 3) * 0.001f;
    }
}
