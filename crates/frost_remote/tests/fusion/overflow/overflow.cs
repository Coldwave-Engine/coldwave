using System.Collections;
using System.Collections.Generic;
using Coldwave;

[State]
public struct Kept
{
    public int Steps;
    public Thing Last;
    public double Drawn;
}

// One step that does everything a step can do outside its module, then fills the
// persistent heap part way, then does it all again: Fusion's machine code stops that step,
// makes the heap large enough and runs it again from where it began (`frost_script`'s
// `fusion_again.rs`), and the world must be .NET's, which plays it once. Step 20 asks for a
// list of 1.5 million numbers (the heap begins at 4 MiB in a game, 64 KiB in the test);
// step 40 for an array of 16 million, more than one doubling of the heap gives at once.
// From step 50 every step throws after it printed: a step that throws keeps no count.
[FusionCompile]
public static class Overflow
{
    static List<double> held = new List<double>();
    static double[] wide = new double[0];
    static int started, resumed;

    public static void Step(float dt, ref Kept kept, MoteColumns mote, TransformColumns transform)
    {
        kept.Steps++;
        Thing hero = World.Find("hero");
        Everything(ref kept, mote, transform, hero, "before");
        // A step that throws after it printed: what it printed is shown all the same.
        if (kept.Steps == 50) throw new System.InvalidOperationException("the fiftieth step");
        if (kept.Steps == 20)
        {
            for (int i = 0; i < 1500000; i++) held.Add(i * 0.5);
        }
        if (kept.Steps == 40)
        {
            wide = new double[16000000];
            wide[kept.Steps] = held.Count;
        }
        Everything(ref kept, mote, transform, hero, "after");
        int row = mote.Row(hero);
        if (row >= 0) mote.Got[row] = (float)(held.Count + wide.Length + started + resumed);
    }

    static void Everything(ref Kept kept, MoteColumns mote, TransformColumns transform, Thing hero, string when)
    {
        int row = transform.Row(hero);
        // A column written, then read back through the world (which hands the world what
        // the step wrote first).
        if (row >= 0) transform.X[row] += 1 + Input.Get("move");
        double x = World.Get(hero, "Transform", "x");
        kept.Drawn += World.Random() + x;
        Thing made = World.Spawn("Transform", "Mote");
        World.Set(made, "Mote", "seen", kept.Steps + World.Random(7));
        World.Send("made_" + when, made, (double)kept.Steps);
        if (kept.Steps % 10 == 0 && World.Despawn(kept.Last)) World.Send("gone", kept.Last);
        kept.Last = made;
        Sound.Play("sounds/hit.wav", 0.5, vary: 0.25, player: 0);
        World.Print($"overflow.cs step {kept.Steps} {when}");
        Table? saved = Save.Get("progress");
        double count = saved == null ? 0 : saved.GetNumber("count", 0);
        Save.Set("progress", new Table().Set("count", count + 1));
        int at = mote.Row(hero);
        if (at >= 0) mote.Seen[at] = (float)count;
        Coroutine.Start(Later(kept.Steps));
        started++;
    }

    static IEnumerator Later(int steps)
    {
        yield return Wait.Steps(3);
        resumed++;
        World.Send("resumed_" + steps % 2);
    }
}
