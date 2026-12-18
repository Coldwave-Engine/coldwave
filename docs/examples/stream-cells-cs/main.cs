// Walk the hero along the road; the camera follows. A cell's entry and leaving are
// events like any other, with the cell's "X,Y" as their value. The stream-cells
// example's main.luau, call for call; C#'s [State] struct keeps the last cell as numbers.
using System;
using Coldwave;

[State]
public struct Cells
{
    public int Entered, Left, LastKind, LastX, LastY;   // LastKind: 0 none, 1 in, 2 out
}

public static class Main
{
    static void Note(ref Cells c, int kind, string cell)
    {
        string[] xy = cell.Split(',');
        c.LastKind = kind;
        c.LastX = int.Parse(xy[0]);
        c.LastY = int.Parse(xy[1]);
    }

    public static void Step(float dt, ref Cells c)
    {
        Thing hero = World.Find("hero");
        double x = World.Get(hero, "Transform", "x") + Input.Get("move_x") * 120 * dt;
        World.Set(hero, "Transform", "x", x);
        World.Set(World.Find("camera"), "Transform", "x", Math.Max(160, x));

        for (int at = 0; at < Events.Count("cell.enter"); at++)
        {
            c.Entered += 1;
            Note(ref c, 1, Events.At("cell.enter", at).Text);
        }
        for (int at = 0; at < Events.Count("cell.leave"); at++)
        {
            c.Left += 1;
            Note(ref c, 2, Events.At("cell.leave", at).Text);
        }
        string last = c.LastKind == 0 ? "" : (c.LastKind == 1 ? "LAST IN " : "LAST OUT ") + c.LastX + "," + c.LastY;
        World.Set(World.Find("cells"), "Text", "text", "IN " + c.Entered + " OUT " + c.Left + " " + last);
    }
}
