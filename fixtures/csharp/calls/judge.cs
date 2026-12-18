// .NET's: it has no mark, and does what Fusion does not yet. It reads the events the
// script before it sent in this same step, and writes a text made while the step runs.
using Coldwave;

[State]
public struct Judged
{
    public int Fired;
    public int Gone;
    public int Rings;
    public double Sum;
}

public static class Judge
{
    public static void Step(float dt, ref Judged kept, ScoreColumns score)
    {
        foreach (Event fired in Events.Read("fired"))
        {
            kept.Fired++;
            kept.Sum += fired.Number;
        }
        foreach (Event gone in Events.Read("gone")) kept.Gone += gone.Number > 0 ? 1 : 0;
        kept.Rings += Events.Count("ring");
        for (int i = 0; i < score.Rows; i++) score.Points[i] = kept.Fired * 10 - kept.Gone + kept.Rings;
        World.Set(World.Find("board"), "Text", "text", $"FIRED {kept.Fired} GONE {kept.Gone}");
    }
}
