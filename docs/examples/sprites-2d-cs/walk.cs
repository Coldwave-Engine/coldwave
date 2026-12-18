// Walks the hero with move_x, flips it to face the way it goes, keeps the camera on it
// (on whole units, so pixel art stays sharp), turns the windmill and makes the coin pulse.
// The sprites-2d example's walk.luau, call for call.
using System;
using Coldwave;

[State]
public struct Clock
{
    public double T;
}

public static class Walk
{
    const double SPEED = 60;

    public static void Step(float dt, ref Clock c)
    {
        c.T += dt;
        Thing hero = World.Find("hero");
        double move = Input.Get("move_x");
        World.Set(hero, "Transform", "x", World.Get(hero, "Transform", "x") + move * SPEED * dt);
        if (move != 0)
        {
            World.Set(hero, "Sprite", "flip_x", move < 0);
        }

        Thing camera = World.Find("camera");
        World.Set(camera, "Transform", "x", Math.Max(160, Math.Floor(World.Get(hero, "Transform", "x") + 0.5)));

        Thing windmill = World.Find("windmill");
        double angle = World.Get(windmill, "Rotation", "angle") + 90 * dt;
        World.Set(windmill, "Rotation", "angle", angle - Math.Floor(angle / 360) * 360);

        double pulse = 1 + 0.25 * Maths.Sin(c.T * 4);
        Thing coin = World.Find("coin");
        World.Set(coin, "Scale", "x", pulse);
        World.Set(coin, "Scale", "y", pulse);
    }
}
