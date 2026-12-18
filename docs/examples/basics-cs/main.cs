// Moves the hero with the move_x action, spins every Spinner, and turns a touched coin
// into an event: score.cs reads it. The basics example's main.luau, call for call, in two
// scripts: what a C# script sends is done when its step returns, so the script after it
// reads it in the same step.
using System;
using Coldwave;

public static class Main
{
    const double SPEED = 90;

    public static void Step(float dt, SpinnerColumns spinner)
    {
        Thing hero = World.Find("hero");
        World.Set(hero, "Transform", "x", World.Get(hero, "Transform", "x") + Input.Get("move_x") * SPEED * dt);

        for (int row = 0; row < spinner.Rows; row++)
        {
            Thing thing = spinner.Thing(row);
            if (!World.Has(thing, "Rotation")) continue;
            double angle = World.Get(thing, "Rotation", "angle") + spinner.Speed[row] * dt;
            World.Set(thing, "Rotation", "angle", angle - Math.Floor(angle / 360) * 360);
        }

        Thing coin = World.Find("coin");
        if (!coin.Is(Thing.None) && Math.Abs(World.Get(coin, "Transform", "x") - World.Get(hero, "Transform", "x")) < 10)
        {
            World.Send("picked", coin, World.Get(coin, "Coin", "value"));
            World.Despawn(coin);
        }
    }
}
