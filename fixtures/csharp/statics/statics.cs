using System.Collections.Generic;
using Coldwave;

[State] public struct Kept { public int Turns; public double Heat; }

public struct Wind { public float X, Y; }

public enum Sky { Clear, Cloud, Storm }

// A gust the weather remembers: an object a step makes and a static field keeps.
[FusionCompile]
public class Gust
{
    public int At;
    public float Strength;
    public Gust Before;
}

// A cloud is thin or heavy: a static field holds one as the class above both, and the
// world keeps which it is.
[FusionCompile]
public abstract class Cloud
{
    public float Size;
    public abstract float Rain();
}

[FusionCompile]
public class Thin : Cloud
{
    public override float Rain() => Size * 0.25f;
}

[FusionCompile]
public class Heavy : Cloud
{
    public int Drops;
    public override float Rain() => Size + Drops;
}

// What was read of the wind at a step: its level is its own.
[FusionCompile]
public struct Reading
{
    public int At;
    float level;
    public Reading(int at, float level)
    {
        At = at;
        this.level = level;
    }
    public float Level => level;
}

[FusionCompile]
public class Jot
{
    public int At { get; set; }
    public Jot Before;
}

// A shelf of anything, which keeps what it holds in fields of its own.
[FusionCompile]
public class Shelf<T>
{
    T top;
    int count;
    readonly List<T> all = new List<T>();
    public void Put(T one)
    {
        top = one;
        count++;
        all.Add(one);
    }
    public T First => all[0];
    public T Top => top;
    public int Count => count;
}

// What a class keeps in static fields from one step to the next: under Fusion in the
// module's statics area, under .NET in the class itself.
[FusionCompile]
public static class Weather
{
    static int steps;
    static uint dice = 2463534242u;
    static bool gust;
    static double warmth = 0.25;
    static Wind wind = new Wind { X = 1.5f, Y = -0.5f };
    // What static fields hold lasts with them: a list the steps add to, an array made as
    // the class begins, and a chain of objects a step makes now and then.
    static readonly List<int> trail = new List<int>();
    static float[] gains = { 0.5f, 1f, 2f };
    static Gust last;
    // Another class's static field, read as this class begins.
    static readonly float Calm = Start.Calm * 2f;
    // What the world keeps of each kind: a `long`, a `char`, an `enum`, a string, a
    // nullable, a tuple, and objects that two fields hold at once (the list and the array
    // hold the gusts the chain holds: put back, they are still the same objects).
    static long ticks = 1L << 40;
    static char mark = 'a';
    static Sky sky;
    static string said = "calm";
    static Wind? strongest;
    static (int At, float Strength) first;
    static readonly List<Gust> gusts = new List<Gust>();
    static Gust[] latest = new Gust[2];
    // Objects of classes below another, held as the class above; and two dictionaries,
    // whose keys are removed and added again, so that the order each is gone over depends
    // on the slots the removed keys left: the world keeps those too.
    static Cloud overhead;
    static readonly List<Cloud> clouds = new List<Cloud>();
    static readonly Dictionary<int, float> seen = new Dictionary<int, float>();
    static Dictionary<string, Gust> named = new Dictionary<string, Gust>();
    // A struct and a class with fields of their own, and a class with type parameters:
    // what the engine's own code for .NET reaches by an accessor or as it runs.
    static readonly List<Reading> readings = new List<Reading>();
    static Jot jotted;
    static Shelf<Gust> shelf = new Shelf<Gust>();
    // Six keys at step 10; 2 and 4 taken out at step 15; 7 and 8 put in at steps 50 and 55,
    // which take the slots 4 and 2 left: it is gone over as 1 8 3 7 5 6 from then on. A
    // world put back to step 20 or 40 has the two slots free, and must come to that order.
    static readonly Dictionary<int, int> holes = new Dictionary<int, int>();

    static Weather() { wind.Y += Calm; }

    public static void Step(float dt, ref Kept kept, SwarmColumns swarm, TransformColumns transform)
    {
        steps++;
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        gust = (dice & 7u) == 0u;
        // The wind turns a little every step.
        float turned = wind.X * 0.98f - wind.Y * 0.2f;
        wind.Y = wind.X * 0.2f + wind.Y * 0.98f;
        wind.X = turned;
        warmth += gust ? 0.5 : -0.01;
        trail.Add((int)(dice >> 24));
        if (trail.Count > 12) trail.RemoveAt(0);
        int heat = 0;
        foreach (int one in trail) heat += one;
        if (gust)
        {
            last = new Gust { At = steps, Strength = wind.X, Before = last };
            gusts.Add(last);
            latest[1] = latest[0];
            latest[0] = last;
            if (first.At == 0) first = (steps, wind.X);
            if (!strongest.HasValue || wind.X > strongest.Value.X) strongest = wind;
            said = said.Length > 9 ? "calm" : said + "!";
            sky = sky == Sky.Storm ? Sky.Clear : sky + 1;
            mark = (char)(mark + 1);
            if (gusts.Count % 2 == 0) overhead = new Heavy { Size = wind.X, Drops = steps };
            else overhead = new Thin { Size = wind.Y };
            clouds.Add(overhead);
            named.Add("g" + steps, last);
            if (named.Count > 3) named.Remove("g" + gusts[gusts.Count - 4].At);
        }
        // A key taken out leaves its slot to the next one put in.
        int key = (int)(dice % 11u);
        if (seen.ContainsKey(key)) seen.Remove(key);
        else seen.Add(key, wind.X);
        if (steps % 5 == 0) seen[100 + steps] = wind.Y;
        if (steps % 45 == 0) seen.Clear();
        if (steps == 10) for (int i = 1; i <= 6; i++) holes.Add(i, i * i);
        if (steps == 15)
        {
            holes.Remove(2);
            holes.Remove(4);
        }
        if (steps == 50) holes.Add(7, 49);
        if (steps == 55) holes.Add(8, 64);
        Start.Tally++;
        float order = steps >= 30 ? Late.Seen() : 0f;
        int place = 1;
        foreach (var pair in holes)
        {
            order += pair.Key * place * 10 + pair.Value;
            place++;
        }
        foreach (var pair in seen)
        {
            order += pair.Key * place + pair.Value;
            place++;
        }
        foreach (var pair in named)
        {
            order += pair.Value.Strength * place + pair.Key.Length;
            place++;
        }
        if (steps % 9 == 0)
        {
            readings.Add(new Reading(steps, wind.X));
            if (readings.Count > 5) readings.RemoveAt(0);
            if (last != null) shelf.Put(last);
            jotted = new Jot { At = steps, Before = jotted };
        }
        foreach (Reading one in readings) order += one.Level + one.At;
        if (shelf.Count > 0) order += shelf.Top.Strength * shelf.Count + shelf.First.At;
        for (Jot at = jotted; at != null; at = at.Before) order += at.At * 0.5f;
        float rain = overhead != null ? overhead.Rain() : 0f;
        foreach (Cloud cloud in clouds) rain += cloud.Rain() * 0.5f;
        ticks += ticks >> 20;
        // Through the list: the chain's own objects change, and the array's.
        if (gusts.Count > 0) gusts[steps % gusts.Count].Strength += 0.25f;
        float push = (gust ? 2f : 1f) * gains[steps % 3];
        for (int i = 0; i < swarm.Rows; i++)
        {
            int row = transform.Row(swarm.Thing(i));
            transform.X[row] += (swarm.Vx[i] + wind.X * push) * dt;
            transform.Y[row] += (swarm.Vy[i] + wind.Y * push) * dt;
            swarm.Rank[i] = trail[i % trail.Count] & 7;
        }
        kept.Turns = steps;
        int blown = 0;
        float strength = 0f;
        for (Gust at = last; at != null; at = at.Before)
        {
            blown += at.At;
            strength += at.Strength;
        }
        if (latest[1] != null) strength += latest[1].Strength * 2f;
        if (strongest.HasValue) strength += strongest.Value.Y;
        kept.Heat = warmth + heat * 0.001 + blown + strength + said.Length + (int)sky + mark + first.Strength + (ticks & 1023) + order + rain;
    }
}

[FusionCompile]
public static class Start
{
    public static float Calm = 0.125f;
    // Written by every step, and read by `Late` as it begins.
    public static int Tally;
}

// A class no step uses before step 30, whose beginning reads what the steps have written.
// Every class begins before the first step, under .NET as under Fusion, so it reads 0:
// begun when first used, as C# alone would, it would read 30.
[FusionCompile]
public static class Late
{
    static int seen = Start.Tally + 1;
    public static int Seen() => seen;
}
