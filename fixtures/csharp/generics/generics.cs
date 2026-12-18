using System;
using System.Collections.Generic;
using System.Numerics;
using Coldwave;

// Every step makes generics of its own and dictionaries: under Fusion each generic is
// written once for each type it is used with, and every dictionary comes from the step's
// arena (docs/fusion-native.md, "The step's arena": Generics, Dictionaries).
[State] public struct Kept
{
    public int Steps;
    public int Cells;
    public int Hash;
    public float Spread;
    public int Named;
}

// The least and the greatest of any number: a generic struct whose method changes it.
[FusionCompile] public struct Extreme<T> where T : struct, INumber<T>
{
    public T Low, High;
    public int Seen;
    public void Add(T value)
    {
        if (Seen == 0 || value < Low) Low = value;
        if (Seen == 0 || value > High) High = value;
        Seen++;
    }
    public readonly T Spread() => High - Low;
}

// The last few of anything: a generic class whose objects the step makes.
[FusionCompile] public sealed class Ring<T>
{
    readonly T[] items;
    int next, count;
    public Ring(int size) { items = new T[size]; }
    public int Count => count;
    public void Put(T item)
    {
        items[next] = item;
        next = (next + 1) % items.Length;
        if (count < items.Length) count++;
    }
    public T Back(int steps) => items[((next - 1 - steps) % items.Length + items.Length) % items.Length];
}

[FusionCompile] public static class Main
{
    static T Larger<T>(T a, T b) where T : IComparable<T> => a.CompareTo(b) >= 0 ? a : b;

    static T Total<T>(List<T> all) where T : INumber<T>
    {
        T sum = T.Zero;
        foreach (T one in all) sum += one;
        return sum;
    }

    static int Cell(float x, float y) => Maths.Clamp((int)(x / 5f), 0, 3) * 4 + Maths.Clamp((int)(y / 5f), 0, 3);

    public static void Step(float dt, ref Kept kept, SwarmColumns swarm, TransformColumns transform)
    {
        kept.Steps++;
        int n = swarm.Rows;
        // How many fish are in each cell of a grid, and the first row seen in each.
        var crowd = new Dictionary<int, int>();
        var first = new Dictionary<int, int>();
        var named = new Dictionary<string, long>();
        var ranks = new Ring<int>(3);
        var speeds = new List<float>();
        Extreme<float> speed = default;
        for (int i = 0; i < n; i++)
        {
            int row = transform.Row(swarm.Thing(i));
            int cell = Cell(transform.X[row], transform.Y[row]);
            crowd.TryGetValue(cell, out int had);
            crowd[cell] = had + 1;
            first.TryAdd(cell, i);
            float fast = swarm.Vx[i] * swarm.Vx[i] + swarm.Vy[i] * swarm.Vy[i];
            speed.Add(fast);
            speeds.Add(fast);
            ranks.Put(swarm.Rank[i]);
            string name = "rank" + swarm.Rank[i];
            named[name] = named.TryGetValue(name, out long sum) ? sum + i : i;
        }
        // The busiest cell is emptied, and a new key takes the slot it left: .NET's order.
        int busiest = -1, most = 0;
        foreach (var (cell, count) in crowd)
            if (count > most) (busiest, most) = (cell, count);
        crowd.Remove(busiest);
        crowd[100 + kept.Steps % 3] = 0;
        int hash = 0;
        foreach (var pair in crowd) hash = hash * 31 + pair.Key * 7 + pair.Value;
        foreach (long sum in named.Values) hash = hash * 17 + (int)sum;
        foreach (string name in named.Keys) hash = hash * 5 + name.Length;
        for (int i = 0; i < n; i++)
        {
            int row = transform.Row(swarm.Thing(i));
            float x = transform.X[row] + swarm.Vx[i] * dt, y = transform.Y[row] + swarm.Vy[i] * dt;
            if (x < 0f || x > 20f) swarm.Vx[i] = -swarm.Vx[i];
            if (y < 0f || y > 20f) swarm.Vy[i] = -swarm.Vy[i];
            transform.X[row] = x;
            transform.Y[row] = y;
            int seen = first.TryGetValue(Cell(x, y), out int at) ? at : 0;
            swarm.Rank[i] = Larger(seen, ranks.Back(i % ranks.Count)) % 5 + (crowd.ContainsKey(Cell(x, y)) ? 0 : 1);
        }
        kept.Cells = crowd.Count;
        kept.Hash = hash;
        kept.Spread = speed.Spread() + Total(speeds) * 0.001f;
        kept.Named = named.Count;
    }
}
