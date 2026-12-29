using System;
using Coldwave;

[State]
public struct Asks
{
    public int N, Answered, Path;
    public double Sum;
}

// A place written by code of its own: the struct's own number, the world's, and one that is
// read first (`+=`).
public struct Mark
{
    public Thing Thing;
    public double Held;
    public double X { readonly get => World.Get(Thing, "Transform", "x"); set => World.Set(Thing, "Transform", "x", value); }
    public double Twice { readonly get => Held * 2; set { Held = value / 2; } }
}

public sealed class Dial
{
    double turned;
    public static double Most;
    public double Turned { get => turned; set => turned = value > 1 ? 1 : value; }
    public static double Top { get => Most; set { if (value > Most) Most = value; } }
}

public readonly record struct Pair(double Left, double Right);

public static class Asker
{
    public static void OnRestore() => Dial.Most = 0;

    static double Step(ref int calls) => ++calls * 0.25;

    public static void Step(float dt, ref Asks asks)
    {
        Thing hero = World.Find("hero"), crate = World.Find("crate"), ball = World.Find("ball"), floor = World.Find("floor");
        int n = ++asks.N, answered = asks.Answered;
        double sum = asks.Sum;
        void Add(int question, bool answers, double value)
        {
            if (answers) answered |= 1 << question;
            sum = sum * 0.97 + value;
        }
        Hit? ray = Physics.Raycast(-100, 100, 3, -4, 400);
        Add(0, ray is Hit struck && !struck.Thing.IsNone, ray?.Fraction ?? -1);
        Hit? past = Physics.Raycast(0, 100, 0, -1, 400, Physics.All, crate);
        Add(1, past is Hit met && met.Thing.Equals(floor), past?.Y ?? -1);
        Hit? cast = Physics.Cast(-150, 20, 10, 10, 300, 0, 0xffff, hero);
        Add(2, cast != null, cast?.X ?? -1);
        Thing[] touching = Physics.Overlap(0, 0, 200, 60);
        foreach (Thing one in touching) Add(3, !one.IsNone, one == floor ? 1 : one.Equals(hero) ? 2 : 3);
        Add(4, Physics.Ground(hero).Is(floor), Physics.Ground(crate).IsNone ? 1 : 0);
        Add(5, Physics.Mass(crate) is double mass && mass > 0 && Physics.Mass(floor) == null, Physics.Mass(crate) ?? -1);
        if (n % 30 == 0) Add(6, Physics.Impulse(crate, new Vec2(40, 120), new Vec2(Y: 45, X: 25)), n);
        if (n % 45 == 0) Add(7, Physics.Impulse(ball, new Vec2(-20, 60)) && !Physics.Impulse(floor, new Vec2(1, 1)), n);
        Add(8, Physics.Force(ball, new Vec2(10, 300)) && Physics.Force(crate, new Vec2(1, 2), new Vec2(20, 40)), n);
        if (n == 100) Physics.Pause(true);
        if (n == 130) Physics.Pause(false);
        Add(9, Physics.Paused(), Physics.Paused() ? 1 : 0);
        Thing[] team = World.Tagged("team");
        Add(10, team.Length == 2 && World.Tagged("nobody").Length == 0, team[n % 2] == hero ? 1 : 2);
        var (width, height) = Ui.Measure("hello " + n);
        Add(11, width > 0 && height > 0, width + height);
        // Asked of the frame: what a machine may answer in its own way is not in the sum.
        int fps = Frame.Fps(60);
        float scale = Frame.Scale(1);
        Add(12, Frame.Fps() == fps && Frame.Scale() == scale && Frame.Tier() == null, 1);
        if (n == 200) Add(13, Frame.Tier("low") == "low", 1);
        else if (World.Checksum().Length == 16) Add(13, false, 1);
        // Paths: one asked every 40 steps, one forgotten.
        if (asks.Path != 0 && Nav.Path(asks.Path) is NavPath found)
        {
            asks.Path = 0;
            Add(14, found.Points.Length > 1 && found.Z.Length == 0, found.Partial ? 1 : 2);
            foreach (var (x, y) in found.Points) sum = sum * 0.97 + x * 3 + y;
        }
        if (n % 40 == 1)
        {
            asks.Path = Nav.Request(-100, 40, n % 80 == 1 ? 300 : 100, 20 + n);
            int dropped = Nav.Request(0, 60, 10, 60);
            if (!Nav.Cancel(dropped) || Nav.Cancel(dropped)) asks.Path = -1;
        }
        // Properties written by code of their own, each value worked out before the write.
        int calls = 0;
        var mark = new Mark { Thing = World.Find("tally") };
        var marks = new[] { mark, new Mark { Thing = ball } };
        var dial = new Dial();
        mark.Twice = Step(ref calls) + 3;
        mark.Twice += Step(ref calls);
        marks[calls - 1].X = marks[1].X + (n % 7 == 0 ? Step(ref calls) : 0);
        dial.Turned = Step(ref calls);
        dial.Turned += 0.125;
        Dial.Top = n % 50;
        Dial.Top += 0.5;
        var pair = new Pair(Right: Step(ref calls), Left: Step(ref calls));
        Add(15, mark.Held == 1.875 && pair.Left > pair.Right, mark.Held + marks[0].Held + dial.Turned + Dial.Top + pair.Left * 100 + pair.Right);
        World.Set(World.Find("tally"), "Tally", "sum", sum);
        World.Set(hero, "Mover", "vx", 20);
        (asks.Sum, asks.Answered) = (sum, answered);
    }
}
