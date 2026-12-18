// Fusion's: an element of an array handed by `in` (docs/fusion-native.md, "An element
// handed by `in`"), in the shape a 3D kart racer reads its step's events: a loop over an
// object's array that hands each element to a method that reads it, hands it on by `in`,
// writes another array and makes text. The element's place is found in its turn: `Next()`
// is worked out before the index that reads what it changed. A field of an element, a
// struct inside it, is handed too, and an element of an array made in the step. What the
// script keeps (`[State]`) is handed by `in` too, which is a `ref` never written, and a
// `ref` local bound to a struct in it is handed on by `ref` and by `in`.
using Coldwave;
using System.Text;

public struct Pos
{
    public double X;
    public double Z;
}

public struct Mark
{
    public int Kind;
    public int Who;
    public double Value;
    public string Text;
    public Pos At;
}

[State]
public struct Seen
{
    public int Calls;
    public double Last;
    public Pos Spot;
    public Pos Pull;
}

[FusionCompile]
public sealed class Feed
{
    public readonly Mark[] Marks = new Mark[6];
    public int Count;

    public ref Mark Emit(int kind, int who)
    {
        if (Count >= Marks.Length) Count = 0;
        ref var e = ref Marks[Count++];
        e = default; e.Kind = kind; e.Who = who;
        return ref e;
    }
}

[FusionCompile]
public static class Looked
{
    static Feed feed = new Feed();
    static double[] seen = new double[6];
    static int next;
    static string said = "";

    static int Next() { next++; return next; }

    static double Near(in Pos p) => p.X * 0.5 + p.Z;

    // What the script keeps, handed by `in`: lent as by `ref`, and read.
    static double Peek(in Seen s) => s.Last + s.Calls;

    static double Deeper(in Seen s, in Mark m) => Peek(in s) + m.Value;

    static void Spring(ref double at, ref double speed, double to)
    {
        speed += (to - at) * 0.3 - speed * 0.1;
        at += speed;
    }

    static void Again(in Mark m)
    {
        if (m.Kind == 2) said += "two ";
    }

    static void Read(int order, in Mark m)
    {
        var line = new StringBuilder();
        string head = $"{m.Kind}.{m.Who}";
        line.Append(head);
        if (m.Text != null) line.Append(m.Text);
        seen[(order + 6) % 6] += m.Value + Near(in m.At);
        said += line.ToString() + ":" + order.ToString() + " ";
        Again(in m);
    }

    public static void Step(float dt, MoteColumns mote, ref Seen kept)
    {
        int n = (int)mote.Seen[0];
        mote.Seen[0] = n + 1;
        said = "";
        for (int k = 0; k < 1 + n % 3; k++)
        {
            ref var e = ref feed.Emit(k + n % 4, n);
            e.Value = n * 0.25 + k;
            e.At.X = k;
            e.At.Z = n % 5;
            if (k == 1) e.Text = $"t{n}";
        }
        kept.Calls++;
        kept.Last = Deeper(in kept, in feed.Marks[0]) * 0.5;
        // A `ref` local bound to a struct in what is kept: handed on by `ref` and by `in`.
        ref Pos spot = ref kept.Spot;
        Spring(ref spot.X, ref kept.Pull.X, n % 7);
        Spring(ref spot.Z, ref kept.Pull.Z, Near(in spot));
        seen[4] += Near(in kept.Pull);
        var here = feed;
        for (int i = 0; i < here.Count && here == feed; i++) Read(i, in here.Marks[i]);
        // In the order written: `Next()` first, then the place its count chooses.
        Read(Next(), in feed.Marks[next % feed.Marks.Length]);
        // A field of an element: a struct inside it.
        seen[0] += Near(in feed.Marks[n % 6].At);
        // An element of an array made in the step.
        var made = new Mark[2];
        made[1].Value = n;
        made[1].Text = "m";
        Read(-1, in made[1]);
        World.Set(World.Find("board"), "Text", "text", $"{n}: {said}| {seen[0]:F2} {seen[1]:F2} {seen[2]:F2} {seen[5]:F2} {Peek(kept):F2} {kept.Spot.X:F3} {kept.Spot.Z:F3}");
        for (int row = 1; row < mote.Rows; row++) mote.Seen[row] = (float)seen[row % 6];
    }
}
