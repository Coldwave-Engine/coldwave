// Reads actions, never a device: a key, a stick, a finger and a recording are the same.
// The controls example's controls.luau, call for call.
using System;
using Coldwave;

[State]
public struct Jumper
{
    public double Vy;
}

public static class Controls
{
    const double SPEED = 90, JUMP = 220, GRAVITY = 600, FLOOR = 32;

    public static void Step(float dt, ref Jumper j)
    {
        Thing hero = World.Find("hero");
        double x = World.Get(hero, "Transform", "x") + Input.Get("move_x") * SPEED * dt;
        double y = World.Get(hero, "Transform", "y");
        if (y <= FLOOR && Input.Held("jump"))
        {
            j.Vy = JUMP;
        }
        j.Vy -= GRAVITY * dt;
        y = Math.Max(FLOOR, y + j.Vy * dt);
        if (y == FLOOR)
        {
            j.Vy = 0;
        }
        World.Set(hero, "Transform", "x", Math.Clamp(x, 8, 312));
        World.Set(hero, "Transform", "y", y);

        // The pointer's place in frame units: (value + 1) / 2 times the frame's side.
        var (width, height) = Frame.Size();
        Thing aim = World.Find("aim");
        World.Set(aim, "Transform", "x", (Input.Get("aim_x") + 1) / 2 * width);
        World.Set(aim, "Transform", "y", (Input.Get("aim_y") + 1) / 2 * height);

        // The names of the keys that jump on the device used last: SPACE, or the pad's A.
        string[] keys = Input.Keys("jump");
        World.Set(World.Find("hint"), "Text", "text", "JUMP: " + (keys.Length > 0 ? keys[0] : "?").ToUpperInvariant());
    }
}
