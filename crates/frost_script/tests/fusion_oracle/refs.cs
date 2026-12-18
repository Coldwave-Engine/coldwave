// `ref` beyond a local, against .NET (docs/fusion-native.md, "A `ref` to a place"): a
// method that gives back a `ref` to a row of a column it chooses, read, written and kept
// in a `ref` local; a row of a column and a static field handed by `ref` to a method that
// cannot reach them another way; and a virtual method handed the bundle. One turn of
// eight each step, so every step of a run does another thing, and the turns that take a
// `ref` to a row a part has not stop where .NET throws. `RunRefs.cs` is .NET's side and
// `refs.mjs` node's: one hash of every column and of what is kept after each step.
using Coldwave;
[State]
public struct Kept { public int Steps; public float Sum; }

[FusionCompile]
public ref struct Tick
{
    public float Dt;
    public BodyColumns Body;
    public RectColumns Rect;
    public int Turn;
}

public struct Mood { public int Beats; public float Heat; }

public sealed class Much : System.Exception { public Much(string message) : base(message) { } }

[FusionCompile]
public abstract class Rule
{
    public abstract int Apply(ref Tick f, int row);
    public virtual float Weigh(ref Tick f, int row, float by) => f.Body.X[row] * by;
}

[FusionCompile]
public sealed class Push : Rule
{
    public override int Apply(ref Tick f, int row) { f.Body.Vx[row] += f.Dt * 10f; return 1; }
}

[FusionCompile]
public sealed class Tint : Rule
{
    public int Shade;
    public override int Apply(ref Tick f, int row) { if (row < f.Rect.Rows) f.Rect.Color[row] ^= Shade + f.Turn; return 2; }
    public override float Weigh(ref Tick f, int row, float by) => row < f.Rect.Rows ? f.Rect.W[row] + by : by;
}

[FusionCompile]
public static class Bundle
{
    static Mood mood;
    static int count;

    // A place chosen by numbers alone: one of three columns, of two parts.
    static ref float Side(ref Tick f, int row, int which)
    {
        if (which == 0) return ref f.Body.X[row];
        if (which == 1) return ref f.Body.Vx[row];
        return ref f.Rect.W[row * 2 - row];
    }

    static ref int Mark(RectColumns rect, int row) => ref rect.Layer[row];

    static void Cool(ref float heat, float dt) { if (heat > 0) heat = System.MathF.Max(0, heat - dt * 100f); }

    static void Trail(ref float ghost, ref float hold, double part, float dt)
    {
        if (part >= ghost) { ghost = (float)part; hold = 2f; }
        else if ((hold -= dt) <= 0) ghost = (float)System.Math.Max(part, ghost - 3 * dt);
    }

    static bool Beat(ref Mood m, bool on, float dt)
    {
        if (on) { m.Beats++; m.Heat += dt; }
        else m.Heat *= 0.5f;
        return m.Beats % 3 == 0;
    }

    static int Next(ref int counter) => counter++;

    // Writes through the `ref`, then throws.
    static void Risky(ref int tint, int by)
    {
        tint += by;
        if (by > 6) throw new Much("too much");
        tint ^= 1;
    }

    static int Halved(ref int tint, int by)
    {
        tint += 3;
        return tint / (by - 4); // stop: halved
    }

    // What a written value costs to work out shows in a column.
    static float Stamp(ref Tick f, float value)
    {
        if (f.Rect.Rows > 0) f.Rect.Color[0] += 1;
        return value;
    }

    public static void Step(float dt, ref Kept kept, BodyColumns body, RectColumns rect)
    {
        var f = new Tick { Dt = dt, Body = body, Rect = rect };
        int turn = kept.Steps++ % 8;
        f.Turn = turn;
        float sum = 0;
        switch (turn)
        {
            case 0:
                // Read, written and kept in a `ref` local: the place found once.
                for (int row = 0; row < body.Rows; row++)
                {
                    int which = row % 2;
                    ref float side = ref Side(ref f, row, which);
                    which = 1 - which;
                    if (side > 100f) side = side - 100f;
                    else side = side + f.Dt * (row + 1);
                    sum += side + Side(ref f, row, which);
                    Side(ref f, row, 1) = Side(ref f, row, 1) * 0.5f + row;
                }
                break;
            case 1:
                // A `ref` to a row the other part has not, never used: .NET throws where it is taken.
                for (int row = 0; row < body.Rows; row++)
                {
                    body.Vx[row] += 1f;
                    ref float side = ref Side(ref f, row, 2); // stop: bound
                    if (row % 5 == 0) side = side + 1f;
                }
                break;
            case 2:
                // The place is found before the value is worked out.
                for (int row = 0; row < body.Rows; row++)
                    Side(ref f, row, 2 - row % 2) = Stamp(ref f, row * 0.25f); // stop: put
                for (int row = 0; row < rect.Rows; row++) Mark(rect, row) = Mark(rect, row) * 3 + row;
                break;
            case 3:
                // Rows of columns handed by `ref`.
                for (int row = 0; row < body.Rows; row++)
                {
                    Cool(ref f.Body.Vx[row], f.Dt);
                    Trail(ref body.X[row], ref body.Vx[row], row * 0.5, f.Dt);
                    Cool(ref f.Rect.H[row + rect.Rows - body.Rows], f.Dt); // stop: handed
                }
                break;
            case 4:
                // Static fields handed by `ref`: a struct and a number.
                for (int row = 0; row < body.Rows && row < 40; row++)
                {
                    bool third = Beat(ref mood, row % 2 == 0, f.Dt);
                    body.X[row] += third ? mood.Heat : -mood.Beats;
                    sum += Next(ref count);
                }
                sum += count + mood.Beats;
                // A field of what is kept handed by `ref`, and what is kept given a whole new
                // value whose fields read it as it was (eight steps on: the same turn next).
                kept.Sum = sum;
                Cool(ref kept.Sum, f.Dt * 50f);
                kept = new Kept { Steps = kept.Steps + 8, Sum = kept.Steps * 0.5f + kept.Sum };
                sum = kept.Sum;
                break;
            case 5:
                // What a method wrote through the `ref` before it threw is in the column.
                for (int row = 0; row < rect.Rows && row < 20; row++)
                {
                    try { Risky(ref rect.Color[row], row); }
                    catch (Much) { sum += 1; }
                }
                break;
            case 6:
                // A virtual method handed the bundle.
                Rule[] rules = { new Push(), new Tint { Shade = 5 }, new Push() };
                for (int row = 0; row < body.Rows; row++)
                {
                    Rule rule = rules[row % 3];
                    sum += rule.Apply(ref f, row) + rule.Weigh(ref f, row, 0.5f);
                }
                break;
            default:
                // And before one of .NET's own stopped the step.
                for (int row = 0; row < rect.Rows; row++) sum += Halved(ref rect.Layer[row], row);
                break;
        }
        kept.Sum = sum;
    }
}
