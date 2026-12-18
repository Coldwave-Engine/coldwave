// The motes example's main.luau in C#. A C# script walks a component's columns: the
// world's own memory, lent for the step. What it makes, removes and sends is done when
// Step returns, so this step's new mote is in the columns from the next step, and the
// "faded" events it sends are read by count.cs, the script after it.
using Coldwave;

[State]
public struct Motes
{
    public int Steps;
    public int Made;
}

public static class Main
{
    public static void Step(float dt, MoteColumns mote, TransformColumns transform, ref Motes motes)
    {
        motes.Steps++;
        if (motes.Steps % 10 == 0)
        {
            Thing at = World.Find("spawner");
            Thing made = World.Spawn("Mote", "Transform", "Rect");
            World.Set(made, "Transform", "x", World.Get(at, "Transform", "x") + World.Random(121) - 61);
            World.Set(made, "Transform", "y", World.Get(at, "Transform", "y"));
            World.Set(made, "Rect", "w", 3);
            World.Set(made, "Rect", "h", 3);
            World.Set(made, "Rect", "color", 0x88c0d0);
            motes.Made++;
        }

        for (int row = 0; row < mote.Rows; row++)
        {
            Thing thing = mote.Thing(row);
            int at = transform.Row(thing);
            if (at < 0) continue;
            transform.Y[at] -= 40 * dt;
            mote.Life[row] -= 1;
            if (mote.Life[row] <= 0)
            {
                World.Send("faded", thing);
                World.Despawn(thing);
            }
        }
    }
}
