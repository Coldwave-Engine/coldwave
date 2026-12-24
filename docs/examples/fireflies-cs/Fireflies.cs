// Fireflies round three lanterns: one file, and Fusion compiles all of it.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Numerics;
using System.Runtime.Intrinsics;
using Coldwave;

// What the game remembers lives in the world, so a rewind puts it back.
[State] public struct Night { public int Steps, Lit, Walk; public float Light; }

public enum Mood { Lost, Drawn, Dazzled }

// Anything that moves a firefly.
public interface IPull { (float X, float Y) On(float x, float y); }

[FusionCompile] public sealed class Lantern : IPull
{
    readonly float x, y, power;
    public Lantern(float x, float y, float power) { this.x = x; this.y = y; this.power = power; }
    public (float X, float Y) On(float fx, float fy)
    {
        float dx = x - fx, dy = y - fy, far = MathF.Sqrt(dx * dx + dy * dy) + 8f;
        float pull = MoodAt(far) switch { Mood.Dazzled => -power, Mood.Drawn => power, _ => 0f };
        return (dx / far * pull, dy / far * pull);
    }
    public static Mood MoodAt(float far) => far switch { < 24f => Mood.Dazzled, < 180f => Mood.Drawn, _ => Mood.Lost };
}

[FusionCompile] public sealed class Wind : IPull
{
    readonly float gust;
    public Wind(int step) => gust = 9f * (float)Maths.Sin(step * 0.013);
    public (float X, float Y) On(float x, float y) => (gust, 0.25f * gust);
}

// The least and the greatest of any number: written once, compiled for each type it meets.
[FusionCompile] public struct Span2<T> where T : struct, INumber<T>
{
    public T Low, High;
    public void Take(T value) { if (value < Low) Low = value; if (value > High) High = value; }
    public readonly T Wide => High - Low;
}

[FusionCompile] public static class Fireflies
{
    static readonly float[] lampX = { 96f, 240f, 384f }, lampY = { 150f, 96f, 160f };

    public static void Step(float dt, FlyColumns fly, TransformColumns place, ref Night night)
    {
        if (night.Steps++ == 0) { Release(2000); night.Walk = Coroutine.Start(Wander(1)); return; }

        // Objects behind an interface, made this step and gone after it: no garbage collector.
        var pulls = new List<IPull> { new Wind(night.Steps) };
        for (int i = 0; i < lampX.Length; i++) pulls.Add(new Lantern(lampX[i], lampY[i], 60f));
        for (int i = 0; i < fly.Rows; i++)
            foreach (IPull pull in pulls)
            {
                var (ax, ay) = pull.On(fly.X[i], fly.Y[i]);
                fly.Vx[i] += ax * dt;
                fly.Vy[i] += ay * dt;
            }

        // Plain C#, and Fusion runs it four fireflies at a time.
        for (int i = 0; i < fly.Rows; i++)
        {
            fly.X[i] += fly.Vx[i] * dt;
            fly.Y[i] += fly.Vy[i] * dt;
            if (fly.X[i] < 0f || fly.X[i] > 480f) fly.Vx[i] = -fly.Vx[i];
            if (fly.Y[i] < 0f || fly.Y[i] > 270f) fly.Vy[i] = -fly.Vy[i];
            float speed = MathF.Sqrt(fly.Vx[i] * fly.Vx[i] + fly.Vy[i] * fly.Vy[i]);
            fly.Glow[i] = MathF.Min(1f, 0.25f + speed * 0.02f);
        }

        // Where they crowd: a dictionary keyed by a tuple, then a sort by a lambda.
        var crowd = new Dictionary<(int, int), int>();
        Span2<float> glow = default;
        for (int i = 0; i < fly.Rows; i++)
        {
            var cell = ((int)(fly.X[i] / 48f), (int)(fly.Y[i] / 54f));
            crowd[cell] = crowd.TryGetValue(cell, out int had) ? had + 1 : 1;
            glow.Take(fly.Glow[i]);
            int row = place.Row(fly.Thing(i));
            place.X[row] = fly.X[i];
            place.Y[row] = fly.Y[i];
        }
        var cells = new List<(int Many, int X, int Y)>();
        foreach (var (cell, many) in crowd) cells.Add((many, cell.Item1, cell.Item2));
        cells.Sort((a, b) => b.Many != a.Many ? b.Many.CompareTo(a.Many) : (a.X * 8 + a.Y).CompareTo(b.X * 8 + b.Y));

        night.Light = Sum(fly);
        try { night.Lit = Percent(cells[0].Many, fly.Rows); }
        catch (Dark) { night.Lit = 0; }
        World.Set(World.Find("count"), "Text", "text", $"{fly.Rows} fireflies, {night.Lit}% in one place, light {night.Light:0.0}, spread {glow.Wide:0.00}");
    }

    // Four lanes by hand, added in an order you can read: the same bits on every machine.
    static float Sum(FlyColumns fly)
    {
        var four = Vector128<float>.Zero;
        int i = 0;
        for (; i + 4 <= fly.Rows; i += 4) four += Vector128.Create(fly.Glow.Slice(i));
        float total = (four[0] + four[1]) + (four[2] + four[3]);
        for (; i < fly.Rows; i++) total += fly.Glow[i];
        return total;
    }

    // One lantern carried back and forth, written as a story: it waits on the game's clock.
    static IEnumerator Wander(int lamp)
    {
        while (true)
            for (int turn = 0; turn < 2; turn++)
            {
                for (int i = 0; i < 90; i++) { lampX[lamp] += turn == 0 ? 1f : -1f; yield return null; }
                yield return Wait.Seconds(0.5f);
            }
    }

    static int Percent(int part, int whole) => whole > 0 ? part * 100 / whole : throw new Dark();

    static void Release(int count)
    {
        for (int i = 0; i < count; i++)
        {
            Thing made = World.Spawn("Fly", "Transform", "Rect");
            World.Set(made, "Fly", "x", World.Random(480));
            World.Set(made, "Fly", "y", World.Random(270));
            World.Set(made, "Rect", "w", 2);
            World.Set(made, "Rect", "h", 2);
            World.Set(made, "Rect", "color", 0xffc46b);
        }
    }
}

public sealed class Dark : Exception { }
