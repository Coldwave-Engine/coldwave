// Squares that bounce in the frame. Each step sorts them by height with a lambda, names
// the highest in text, and keeps the letters and a sum of sines in the world; `more`
// spawns another at a seeded random place.
using System.Collections.Generic;
using Coldwave;

[State]
public struct Game
{
    public int Steps;
    public int Made;
    public double Drift;
    public Thing Last;
}

public static class Main
{
    static readonly List<(int Row, float Y)> order = new();

    public static void OnScene(string scene, ref Game game)
    {
        game.Last = Spawn(160, 90, scene.Length);
        game.Made = 1;
    }

    static Thing Spawn(double x, double y, int tint)
    {
        Thing made = World.Spawn("Transform", "Rect", "Drifter");
        World.Set(made, "Transform", "x", x);
        World.Set(made, "Transform", "y", y);
        World.Set(made, "Rect", "w", 6);
        World.Set(made, "Rect", "h", 6);
        World.Set(made, "Rect", "color", 0x29adff + tint);
        World.Set(made, "Drifter", "vx", 20 + World.Random() * 60);
        World.Set(made, "Drifter", "vy", -40 + World.Random() * 80);
        return made;
    }

    public static void Step(float dt, DrifterColumns drifter, TransformColumns transform, ref Game game)
    {
        float push = (float)(Input.Get("right", 0) - Input.Get("left", 0)) * 30f;
        order.Clear();
        for (int i = 0; i < drifter.Rows; i++)
        {
            int row = transform.Row(drifter.Thing(i));
            if (row < 0) continue;
            float x = transform.X[row] + (drifter.Vx[i] + push) * dt;
            float y = transform.Y[row] + drifter.Vy[i] * dt;
            if (x < 0f || x > 320f) { drifter.Vx[i] = -drifter.Vx[i]; drifter.Bounces[i]++; x = System.Math.Clamp(x, 0f, 320f); }
            if (y < 0f || y > 180f) { drifter.Vy[i] = -drifter.Vy[i]; drifter.Bounces[i]++; y = System.Math.Clamp(y, 0f, 180f); }
            transform.X[row] = x;
            transform.Y[row] = y;
            drifter.Awake[i] = drifter.Bounces[i] % 2 == 0;
            drifter.Heat[i] += Maths.Sin(x * 0.01) * Maths.Atan2(y, x + 1.0);
            order.Add((i, y));
        }
        order.Sort((a, b) => a.Y != b.Y ? a.Y.CompareTo(b.Y) : a.Row.CompareTo(b.Row));
        string name = order.Count == 0 ? "none" : $"row {order[0].Row} of {order.Count} at {order[0].Y:0.00}";
        Thing tally = World.Find("tally");
        World.Set(tally, "Tally", "name", name);
        World.Set(tally, "Tally", "letters", name.Length);
        // Asked of the engine after the columns moved it: a call reads what the step wrote so far.
        double moved = World.Get(game.Last, "Transform", "x");
        World.Set(tally, "Tally", "sum", World.Get(tally, "Tally", "sum") + moved + order.Count * Maths.Cos(game.Steps * 0.1));
        if (Input.Held("more", 0))
        {
            game.Last = Spawn(World.Random() * 320, World.Random() * 180, game.Made);
            game.Made++;
        }
        if (game.Steps % 120 == 0) World.Print($"step {game.Steps}: {name}");
        game.Drift += dt * push;
        game.Steps++;
    }
}
