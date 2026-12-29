using Coldwave;

public class Link
{
    public int Number;
    public Link Next;
}

// Static fields that come to hold more than there is room to write down: the first of a chain
// of objects, 150 more in every step until the sixth (600 deep after the fourth, and written down
// as ever), and from the fifth on 1,200,000 of `bool`, a number each. The test lets the machine
// code's room come to 8 MiB and no further, so what the script keeps can then not be written
// down, and the player says which step it is of. .NET, and a game that ships, have no such limit.
[FusionCompile]
public static class Chained
{
    static Link first;
    static bool[] load;

    public static void Step(float dt, MoteColumns mote)
    {
        int steps = (int)mote.Seen[0] + 1;
        mote.Seen[0] = steps;
        if (steps > 6) return;
        for (int i = 0; i < 150; i++) first = new Link { Number = steps * 1000 + i, Next = first };
        if (steps == 5) load = new bool[1200000];
        mote.Sum[0] = first.Number;
    }
}
