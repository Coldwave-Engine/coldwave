// Counts the motes main.cs let go this step, and shows how many there are. It runs after
// main.cs, so main.cs's spawns, removals and events are done by then.
using Coldwave;

[State]
public struct Count
{
    public int Gone;
}

public static class Counting
{
    public static void Step(float dt, MoteColumns mote, ref Count count)
    {
        count.Gone += Events.Count("faded");
        World.Set(World.Find("count"), "Text", "text", mote.Rows + " MOTES");
    }
}
