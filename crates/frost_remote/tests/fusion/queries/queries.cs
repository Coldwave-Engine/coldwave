// Fusion's: queries (`System.Linq`; `Fusion.Linq.cs`) in the shapes a game's step asks them:
// over a list of objects in a static field that loses some and gains some as it goes,
// is empty at times, and is asked again after it changed; over an array of structs; over a
// text; and answers kept from step to step as a list and an array.
using System.Collections.Generic;
using System.Linq;
using Coldwave;

[State]
public struct Tally { public int Steps; public float Nearest; public double Mean; public int Fallen; }

public struct Shot { public int From; public float Speed; }

[FusionCompile]
public sealed class Foe
{
    public int Id;
    public string Name = "";
    public float X;
    public float Hp;
    public bool Shoots;
}

[FusionCompile]
public static class Asked
{
    static readonly List<Foe> foes = new List<Foe>();
    static List<int> near = new List<int>();
    static float[] speeds = new float[0];
    static int next;

    static void Come(int n)
    {
        for (int i = 0; i < n; i++)
        {
            int id = next++;
            foes.Add(new Foe { Id = id, Name = "f" + id, X = id * 37 % 101 - 50, Hp = 3 + id % 4, Shoots = id % 3 == 0 });
        }
    }

    public static void Step(float dt, MoteColumns mote, ref Tally tally)
    {
        int step = tally.Steps++;
        // None at the start of every thirtieth step.
        if (step % 30 == 29) foes.Clear();
        else if (step % 4 == 0) Come(1 + step % 5);

        float reach = 20 + step % 7;
        foreach (Foe one in foes.Where(f => f.X > -reach && f.X < reach)) one.Hp -= 0.75f;
        foreach (Foe one in foes.Where(f => !f.Shoots)) one.X += (step % 2 == 0 ? 1 : -1) * 1.5f;
        tally.Fallen += foes.Count(f => f.Hp <= 0f);
        foes.RemoveAll(f => f.Hp <= 0f);

        tally.Nearest = foes.Any() ? foes.Min(f => f.X < 0f ? -f.X : f.X) : -1f;
        tally.Mean = foes.Count > 0 ? foes.Average(f => f.Hp) : 0.0;
        Foe? first = foes.FirstOrDefault(f => f.Shoots);
        string said = "";
        foreach (string name in foes.Where(f => f.Shoots).Select(f => f.Name)) said += name + " ";

        // What was near a step ago, asked against who is near now.
        List<int> now = foes.Where(f => f.X > -reach && f.X < reach).Select(f => f.Id).ToList();
        int stayed = near.Count(id => now.Any(other => other == id));
        near = now;

        var shots = new Shot[step % 6];
        for (int i = 0; i < shots.Length; i++) shots[i] = new Shot { From = i, Speed = i * 1.25f + step };
        speeds = shots.Where(s => s.From != 2).Select(s => s.Speed * dt).ToArray();
        float fastest = speeds.Length == 0 ? 0f : speeds.Max();

        World.Set(World.Find("board"), "Text", "text", $"{step}: {said}| {(first == null ? "none" : first.Name)} {stayed} {near.Sum()} {fastest:F3} {said.Count(c => c == ' ')}");
        int rows = mote.Rows; // a lambda cannot hold the part itself
        for (int row = 0; row < rows; row++) mote.Seen[row] = foes.Where((f, at) => at % rows == row).Sum(f => f.Hp) + speeds.Sum();
    }
}
