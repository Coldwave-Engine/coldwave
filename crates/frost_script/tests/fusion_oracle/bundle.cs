using Coldwave;
[State]
public struct Kept { public int Steps; public float Sum; }

// What a step lends its systems: two parts' columns and two numbers.
[FusionCompile]
public ref struct Tick
{
    public float Dt;
    public BodyColumns Body;
    public RectColumns Rect;
    public int Turn;

    // A bundle's own method takes the bundle as a method handed it does.
    public float Total()
    {
        float sum = Turn;
        for (int i = 0; i < Body.Rows; i++) sum += Body.X[i];
        return sum;
    }
}

[FusionCompile]
public static class Bundle
{
    static readonly float Edge = 320f;

    public static void Step(float dt, ref Kept kept, BodyColumns body, RectColumns rect)
    {
        var f = new Tick { Dt = dt, Body = body, Rect = rect };
        f.Turn = kept.Steps;
        Move(ref f);
        Twice(ref f, body);
        Paint(ref f, body.Rows / 2);
        kept.Steps++;
        kept.Sum = f.Total() + Widest(f.Rect);
    }

    // Handed the bundle, it writes through a `ref` into a column and hands the bundle on.
    static void Move(ref Tick f)
    {
        for (int i = 0; i < f.Body.Rows; i++)
        {
            ref float x = ref f.Body.X[i];
            x += f.Body.Vx[i] * f.Dt;
            if (x > Edge)
            {
                x -= Edge;
                Turn(ref f, i);
            }
        }
    }

    // One part under two names, in the bundle and alone, as a game hands it: what is written
    // through one is read through the other, in the same row and in the row before, in loops
    // four rows at a time (each over one name) and one at a time (over both).
    static void Twice(ref Tick f, BodyColumns body)
    {
        for (int i = 0; i < body.Rows; i++) body.X[i] = body.X[i] * 0.5f + 1f;
        for (int i = 0; i < f.Body.Rows; i++) f.Body.Vx[i] -= f.Body.X[i] * 0.125f;
        for (int i = 1; i < body.Rows; i++) body.X[i] += f.Body.X[i - 1] * 0.25f;
        // A third name: a local given the bundle's part.
        var b = f.Body;
        for (int i = 0; i < b.Rows; i++) b.Vx[i] += body.X[i] - b.X[i] * 0.5f;
        for (int i = b.Rows - 2; i >= 0; i--) f.Body.X[i] -= b.X[i + 1] * 0.125f;
    }

    static void Turn(ref Tick f, int row)
    {
        f.Body.Vx[row] = -f.Body.Vx[row];
        if (row < f.Rect.Rows) f.Rect.Color[row] += f.Turn + 1;
    }

    // A `ref` to a row there is not stops the step where it is taken, as .NET throws there.
    static void Paint(ref Tick f, int row)
    {
        ref int layer = ref f.Rect.Layer[row];
        layer = layer * 31 + f.Turn;
    }

    // A part of a bundle handed on by itself.
    static float Widest(RectColumns rect)
    {
        float most = 0f;
        for (int i = 0; i < rect.Rows; i++) most = System.MathF.Max(most, rect.W[i] + rect.H[i]);
        return most;
    }
}
