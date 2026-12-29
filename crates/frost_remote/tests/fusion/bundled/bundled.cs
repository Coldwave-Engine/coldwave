// Fusion's: a step's parts and values made into one `ref struct` by its constructor, and
// `Sound.Loop` with what it gives back. `README.md` says where the shapes come from.
using System;
using Coldwave;

[FusionCompile]
public struct Spot
{
    public float X, Y;
    public Spot(float x, float y) { X = x; Y = y; }
    public float Far(Spot from) => MathF.Abs(X - from.X) + MathF.Abs(Y - from.Y);
}

[State]
public struct Heard { public int Steps; public SoundLoop Wind; public double Last; public float Sum; }

// Every part of a step, public and not, a struct, a thing, a text and a number beside them.
[FusionCompile]
public readonly ref struct World_
{
    public readonly MoteColumns Mote;
    public readonly TransformColumns At;
    readonly LookColumns look;
    readonly Spot eye;
    readonly Thing board;
    readonly string name;
    public readonly float Dt;
    public int Turn { get; }

    public World_(MoteColumns mote, TransformColumns at, LookColumns look, Spot eye, Thing board, string name, float dt, int turn = 3)
    {
        Mote = mote; At = at;
        this.look = look;
        (this.eye, this.board) = (eye, board);
        this.name = name + ":" + turn;
        Dt = dt < 0f ? 0f : dt;
        if (turn > 5) Turn = turn - 5;
        else Turn = turn;
    }

    // Where a mote stands and how far that is from the eye; false when it has no place.
    public bool Anchor(int row, out Spot place, out float far)
    {
        (place, far) = (default, eye.X);
        int t = At.Row(Mote.Thing(row));
        if (t < 0) return false;
        place = new Spot(At.X[t], At.Y[t]);
        far = place.Far(eye);
        return true;
    }

    public float Size(int row) => look.Row(Mote.Thing(row)) is >= 0 and int l ? look.Size[l] : 0.5f;
    public int Letters => name.Length;
    public bool Boards(Thing who) => who == board;
}

[FusionCompile]
public static class Bundled
{
    // Handed on by `in`, to a method that hands it on again.
    static float Drift(in World_ w)
    {
        float sum = 0f;
        for (int row = 0; row < w.Mote.Rows; row++)
        {
            if (!w.Anchor(row, out Spot place, out float far)) continue;
            w.Mote.Seen[row] += far * w.Dt * w.Size(row);
            sum += Nudge(in w, row, place);
        }
        return sum;
    }

    static float Nudge(in World_ w, int row, Spot place)
    {
        int t = w.At.Row(w.Mote.Thing(row));
        w.At.X[t] = place.X + w.Turn * w.Dt;
        return w.Letters + (w.Boards(w.Mote.Thing(row)) ? 100f : place.Y);
    }

    // One made in a method that is itself handed the parts, of a part of another.
    static float Again(in World_ w, TransformColumns at, LookColumns look)
    {
        var second = new World_(w.Mote, at, look, new Spot(w.Dt, 2f), World.Find("mote_1"), "again", w.Dt * 2f, turn: 7);
        return Drift(second) + second.Turn * 1000f;
    }

    public static void Step(float dt, MoteColumns mote, TransformColumns at, LookColumns look, ref Heard kept)
    {
        int n = ++kept.Steps;
        Thing board = World.Find("board");
        var w = new World_(mote, at, look, new Spot(n * 0.25f, 1f), board, "step" + n, dt);
        kept.Sum += Drift(w);
        if (n % 3 == 0) kept.Sum = Again(w, at, look) + kept.Sum * 0.5f;
        Sounds(n, mote, ref kept);
    }

    // Loops begun in every way they are, kept as what they are and as their number.
    static void Sounds(int n, MoteColumns mote, ref Heard kept)
    {
        for (int row = 0; row < mote.Rows; row++)
        {
            if (mote.Hum[row] == 0f && (n + row) % 4 == 1) mote.Hum[row] = (float)Begin(n, row, mote.Thing(row));
            else if (mote.Hum[row] != 0f && (n + row) % 7 == 0)
            {
                SoundLoop hum = mote.Hum[row];
                hum.Set(volume: 0.5, pan: n % 2 == 0 ? -0.5 : null);
                hum.Stop();
                mote.Hum[row] = 0f;
            }
        }
        if (n == 2) kept.Wind = Sound.Loop("hum.wav");
        if (n > 2 && n % 5 == 0) kept.Wind.Set(0.25 + n * 0.001, pitch: 1.5);
        if (n % 11 == 0) kept.Wind.Set(at: mote.Thing(0), cutoff: 800);
        if (n % 40 == 0) { kept.Wind.Stop(); kept.Wind = Sound.Loop("hum.wav", 0.75, pan: 0.25, times: n == 40 ? 2 : (int?)null, player: 1); }
        kept.Last = kept.Wind + kept.Wind.Id;
    }

    static double Begin(int n, int row, Thing who)
    {
        if (row == 0) return Sound.Loop("hum.wav", 0.5, 1.0 + row * 0.1, at: who).Id;
        if (row == 1) return Sound.Loop("hum" + ".wav", times: n % 3 == 0 ? 4 : null, cutoff: 1200.5 + n);
        return Sound.Loop("hum.wav", volume: 0.1f * n % 1f).Id;
    }
}
