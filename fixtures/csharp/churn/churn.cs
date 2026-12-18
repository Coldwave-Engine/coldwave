using System.Collections.Generic;
using Coldwave;

[State] public struct Tally { public int Turns; public double Sum; }

// A crate in the yard is a box or a barrel: a static field holds one as the class above
// both, and a step puts a new one of either in a bay where another was.
[FusionCompile]
public abstract class Crate
{
    public int Weight;
    public string Tag;
    public abstract int Worth();
}

[FusionCompile]
public class Box : Crate
{
    public int[] Slats;
    public override int Worth() => Weight + Slats.Length;
}

[FusionCompile]
public class Barrel : Crate
{
    public Crate Inside;
    public override int Worth() => Weight * 2 + (Inside != null ? Inside.Weight : 0);
}

// A stamp says nothing but that it is there: an object of no fields.
[FusionCompile]
public class Stamp { }

// What was written down at a step, and the note before it.
[FusionCompile]
public class Note
{
    public int At;
    public string Words;
    public Note Before;
}

// A yard whose static fields let go of nearly everything they are given: strings made
// anew every step, lists that grow and are cut back, dictionaries whose keys come and go,
// boxes and barrels put where others were, a chain of notes cut short, an array made
// again in another length. What is let go of is the persistent heap's to collect
// (docs/fusion-native.md, "The collector"); under .NET it is the runtime's.
[FusionCompile]
public static class Yard
{
    static int steps;
    static uint dice = 88172645u;
    static string banner = "yard";
    static string pad = "";
    static readonly List<string> log = new List<string>();
    static readonly List<int> counts = new List<int>();
    static readonly Dictionary<int, string> names = new Dictionary<int, string>();
    static readonly Dictionary<string, Crate> byTag = new Dictionary<string, Crate>();
    static Crate[] bays = new Crate[8];
    // A stamp made right before a note, every step: the two may not be taken for one.
    static Stamp stamp;
    static Note latest;
    static int[] marks = new int[16];
    static int[] scratch = new int[4];
    static long worth;

    public static void Step(float dt, ref Tally kept, DriftColumns drift, TransformColumns transform)
    {
        steps++;
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        // Strings replaced every step: the old ones are nobody's.
        banner = "yard " + steps + ":" + (dice & 255u);
        pad = (steps & 15) == 0 ? banner : pad + "/" + banner;
        // A list of strings and one of numbers that grow for 48 steps and are cut back for 16.
        log.Add("s" + steps);
        counts.Add((int)(dice >> 20));
        if ((steps & 63) >= 48)
        {
            for (int cut = 0; cut < 4 && log.Count > 1; cut++) log.RemoveAt(0);
            while (counts.Count > 3) counts.RemoveAt(counts.Count - 1);
        }
        // Keys that come and go: a key taken out leaves its slot to the next one put in.
        int key = (int)(dice % 37u);
        if (names.ContainsKey(key)) names.Remove(key);
        else names.Add(key, "n" + key + "@" + steps);
        if (steps % 301 == 0) names.Clear();
        // A box or a barrel where another was; a barrel holds the crate of the next bay.
        int bay = (int)((dice >> 8) % 8u);
        Crate made;
        if ((dice & 1024u) == 0u) made = new Box { Weight = steps, Tag = "b" + steps, Slats = new int[(int)((dice >> 12) & 15u)] };
        else made = new Barrel { Weight = steps, Tag = "r" + steps, Inside = bays[(bay + 1) % 8] };
        if (bays[bay] != null) byTag.Remove(bays[bay].Tag);
        bays[bay] = made;
        byTag.Add(made.Tag, made);
        // A barrel may not hold what is no longer in a bay for long: every 40 steps none does.
        if (steps % 40 == 0)
            foreach (Crate one in bays)
                if (one is Barrel barrel) barrel.Inside = null;
        // A note a step, and the chain cut to twenty every fifty steps.
        stamp = (steps & 7) == 7 ? null : new Stamp();
        latest = new Note { At = steps, Words = banner, Before = latest };
        if (steps % 50 == 0)
        {
            Note at = latest;
            for (int i = 1; i < 20 && at != null; i++) at = at.Before;
            if (at != null) at.Before = null;
        }
        // An array made again in another length, with what the old one held.
        if (steps % 7 == 0)
        {
            int[] wider = new int[16 + (int)(dice % 200u)];
            for (int i = 0; i < wider.Length && i < marks.Length; i++) wider[i] = marks[i];
            marks = wider;
        }
        marks[steps % marks.Length] += 1;
        // And one made anew every step, which nothing else holds.
        scratch = new int[128 + (int)(dice % 256u)];
        scratch[steps % scratch.Length] = steps;

        // Everything the fields hold goes into what the world keeps, in the order each is
        // gone over.
        double sum = banner.Length + pad.Length * 3 + pad[pad.Length - 1];
        int place = 1;
        foreach (string line in log)
        {
            sum += line.Length * place + line[line.Length - 1];
            place++;
        }
        foreach (int count in counts) sum += count % 1000;
        foreach (var pair in names)
        {
            sum += pair.Key * place + pair.Value.Length + pair.Value[pair.Value.Length - 1];
            place++;
        }
        foreach (var pair in byTag)
        {
            sum += pair.Value.Worth() * 0.001 * place + pair.Key.Length;
            place++;
        }
        int held = 0;
        foreach (Crate one in bays)
        {
            if (one == null) continue;
            held += one.Worth() + one.Tag.Length;
            if (one is Box box) held += box.Slats.Length * 3;
            else if (one is Barrel barrel && barrel.Inside != null) held += barrel.Inside.Tag[0];
        }
        int noted = stamp != null ? 5 : 0, notes = 0;
        for (Note at = latest; at != null; at = at.Before)
        {
            noted += at.At + at.Words.Length;
            notes++;
        }
        int marked = 0;
        for (int i = 0; i < marks.Length; i++) marked += marks[i] * (i + 1);
        worth += held;
        kept.Turns = steps;
        kept.Sum = sum + held + noted * 0.5 + notes + marked + (worth & 4095) + marks.Length + scratch.Length;
        float push = (float)(kept.Sum % 16.0) * 0.125f;
        for (int i = 0; i < drift.Rows; i++)
        {
            int row = transform.Row(drift.Thing(i));
            transform.X[row] += (drift.Vx[i] + push) * dt;
            transform.Y[row] += (drift.Vy[i] - push * 0.5f) * dt;
            drift.Load[i] = (log.Count + names.Count * 3 + i) & 31;
        }
    }
}
