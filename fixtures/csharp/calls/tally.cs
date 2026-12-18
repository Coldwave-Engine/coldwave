// Fusion's again: it reads through the engine what the script before it, .NET's, wrote
// into a column in this same step, keeps the best, and asks where things are.
using Coldwave;

[State]
public struct Tallied
{
    public double Best;
    public int Turns;
    public Thing Seen;
    public bool Wide;
}

[FusionCompile]
public static class Tally
{
    public static void Step(float dt, ref Tallied kept, ScoreColumns score, ShotColumns shot)
    {
        kept.Turns++;
        Thing board = World.Find("board");
        double points = World.Get(board, "Score", "points");
        if (points > kept.Best)
        {
            kept.Best = points;
            World.Set(board, "Score", "best", points);
        }
        World.Set(board, "Score", "full", shot.Rows > 2);
        var (width, height) = Frame.Size();
        Thing hero = World.Find("hero");
        Placement at = World.Placed(hero);
        kept.Wide = width > height;
        if (at.X > width - 8 || at.X < 8) World.Set(hero, "Transform", "x", width / 2);
        if (World.Has(board, "Text") && World.GetBool(board, "Score", "full") && Input.Held("fire")) kept.Seen = board;
        if (kept.Turns == 90) Music.Volume(0.5, 0.25);
    }
}
