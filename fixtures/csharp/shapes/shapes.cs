using System.Collections.Generic;
using Coldwave;

// Every step makes one mover for each mote, of the class its kind says, and moves it by
// the class's own method: abstract, virtual and override methods, an interface, `base.`,
// constructors that hand on, and `is`, `as`, a cast and a `switch` on the class. Under
// Fusion each call is chosen by the object's class (docs/fusion-native.md, "Classes above
// classes"); under .NET by .NET.
[State] public struct Kept
{
    public int Steps;
    public int Bounced;
    public int Glowing;
    public float Pull;
    public int Shapes;
}

public interface IGlows
{
    float Glow(float dt);
    int Level { get; }
}

[FusionCompile] public abstract class Mover
{
    public float X, Y, Vx, Vy;
    public int Hits;
    protected Mover(float x, float y, float vx, float vy) { X = x; Y = y; Vx = vx; Vy = vy; Hits = Start(); }
    protected virtual int Start() => 0;
    public abstract void Move(float dt);
    public virtual float Weight => 1f;
    public int Score() => Hits * 10 + Kind();
    public abstract int Kind();
}

[FusionCompile] public class Drifter : Mover
{
    public Drifter(float x, float y, float vx, float vy) : base(x, y, vx, vy) { }
    public override void Move(float dt) { X += Vx * dt; Y += Vy * dt; }
    public override int Kind() => 1;
}

[FusionCompile] public class Bouncer : Mover
{
    public float Bounce = 0.9f;
    public Bouncer(float x, float y, float vx, float vy) : base(x, y, vx, vy) { }
    public override void Move(float dt)
    {
        X += Vx * dt;
        Y += Vy * dt;
        if (X < 0f || X > 20f) { Vx = -Vx * Bounce; Hits++; }
        if (Y < 0f || Y > 20f) { Vy = -Vy * Bounce; Hits++; }
    }
    public override float Weight => 2f;
    public override int Kind() => 2;
}

[FusionCompile] public sealed class Spinner : Bouncer, IGlows
{
    public float Turn;
    public Spinner(float x, float y, float vx, float vy, float turn) : base(x, y, vx, vy) { Turn = turn; Bounce = 1f; }
    protected override int Start() => 1;
    public override void Move(float dt)
    {
        float vx = Vx;
        Vx = Vx - Vy * Turn * dt;
        Vy = Vy + vx * Turn * dt;
        base.Move(dt);
    }
    public float Glow(float dt) => (Hits + 1) * dt * Turn;
    public int Level => Hits > 2 ? 2 : 1;
    public override int Kind() => 3;
}

[FusionCompile] public sealed class Sinker : Drifter, IGlows
{
    public Sinker(float x, float y, float vx, float vy) : base(x, y, vx, vy) { }
    public override void Move(float dt)
    {
        Vy -= 9.8f * dt;
        base.Move(dt);
        if (Y < 0f) { Y = 0f; Vy = -Vy * 0.5f; Hits++; }
    }
    public override float Weight => 3f;
    public float Glow(float dt) => Y * dt;
    public int Level { get; } = 3;
}

[FusionCompile] public static class Main
{
    static Mover Make(int kind, float x, float y, float vx, float vy) => kind switch
    {
        0 => new Drifter(x, y, vx, vy),
        1 => new Bouncer(x, y, vx, vy),
        2 => new Spinner(x, y, vx, vy, 0.5f),
        3 => new Sinker(x, y, vx, vy),
        _ => new Spinner(x, y, vx, vy, -1.25f),
    };

    public static void Step(float dt, ref Kept kept, MoteColumns mote, TransformColumns transform)
    {
        kept.Steps++;
        int n = mote.Rows;
        var movers = new List<Mover>();
        var glowing = new List<IGlows>();
        for (int i = 0; i < n; i++)
        {
            int row = transform.Row(mote.Thing(i));
            Mover m = Make(mote.Kind[i], transform.X[row], transform.Y[row], mote.Vx[i], mote.Vy[i]);
            m.Hits += mote.Score[i] / 10;
            movers.Add(m);
            if (m is IGlows glows) glowing.Add(glows);
        }
        float pull = 0f;
        int bounced = 0;
        for (int i = 0; i < n; i++)
        {
            Mover m = movers[i];
            m.Move(dt);
            pull += m.Weight * m.Vy;
            Bouncer? b = m as Bouncer;
            if (b != null && b.Hits > 0) bounced++;
            int row = transform.Row(mote.Thing(i));
            transform.X[row] = m.X;
            transform.Y[row] = m.Y;
            mote.Vx[i] = m.Vx;
            mote.Vy[i] = m.Vy;
            mote.Score[i] = m.Score();
        }
        float glow = 0f;
        int levels = 0;
        foreach (IGlows one in glowing)
        {
            glow += one.Glow(dt);
            levels += one.Level;
        }
        int shapes = 0;
        foreach (Mover m in movers)
            shapes = shapes * 3 + m switch
            {
                Spinner => 3,
                Bouncer bouncer => bouncer.Hits > 1 ? 2 : 1,
                Sinker => 4,
                _ => 0,
            };
        if (n > 0 && movers[0] is Drifter) shapes += ((Drifter)movers[0]).Kind();
        kept.Bounced = bounced;
        kept.Glowing = levels;
        kept.Pull = pull + glow;
        kept.Shapes = shapes;
    }
}
