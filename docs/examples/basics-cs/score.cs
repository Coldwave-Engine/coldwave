// Reads the coins main.cs sent this step and keeps the score.
using Coldwave;

[State]
public struct Score
{
    public int Points;
}

public static class Scoring
{
    public static void Step(float dt, ref Score score)
    {
        int picked = Events.Count("picked");
        for (int at = 0; at < picked; at++)
        {
            score.Points += (int)Events.At("picked", at).Number;
            World.Set(World.Find("score"), "Text", "text", "SCORE " + score.Points);
        }
    }
}
