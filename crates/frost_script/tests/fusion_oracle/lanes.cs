// What a loop four rows at a time takes beyond `wide.cs`: `if`s (each arm's writes picked
// row by row), methods folded in that return from several places, the lesser and the
// greater, rounding, sums kept between rows (whole numbers side by side, floats in the
// rows' order), loops inside loops, and a loop whose start and end are not its part's.
using Coldwave;

[State]
public struct Game
{
    public int Turns;
    public double Travelled;
    public uint Bits;
    public bool Odd;
    public float Last;
}

[FusionCompile]
public static class Lanes
{
    public static void Masks(float dt, ref Game game, BodyColumns body)
    {
        for (int i = 0; i < body.Rows; i++)
        {
            float x = body.X[i], v = body.Vx[i];
            int n = (int)v;
            bool far = x > 320f;
            if (x < 0f)
            {
                x = -x;
                v = System.MathF.Abs(v);
                n += 1;
            }
            else if (far)
            {
                x = 640f - x;
                v = -System.MathF.Abs(v);
                far = v < -3f;
            }
            if (far || n > 5)
            {
                v *= 0.5f;
                if (v != v) x = 1f;
            }
            else
            {
                double d = x;
                d += dt;
                if (d > 100.0) d -= 0.25;
                x = (float)d;
            }
            if (n < 0) body.X[i] = x + n;
            else body.X[i] = x;
            if (v > dt) body.Vx[i] = v;
        }
    }

    public static void Rounds(float dt, ref Game game, BodyColumns body)
    {
        for (int i = 0; i < body.Rows; i++)
        {
            float x = body.X[i], v = body.Vx[i];
            float a = System.MathF.Min(x, v), b = System.MathF.Max(x, dt);
            double d = System.Math.Min((double)x, (double)v * 0.5) + System.Math.Max((double)v, 1.5);
            int n = System.Math.Min((int)x, (int)v), m = System.Math.Max((int)x, 7);
            uint u = System.Math.Max((uint)x, (uint)v) - System.Math.Min((uint)v, 9u);
            body.X[i] = System.MathF.Floor(a) + System.MathF.Ceiling(b) - System.MathF.Truncate(x * 0.37f) + System.MathF.Round(v * 0.5f);
            body.Vx[i] = (float)(System.Math.Floor(d) + System.Math.Ceiling(d * 0.3) + System.Math.Truncate(d * 1.7) + System.Math.Round(d * 0.11)) + n - m + (float)u;
        }
    }

    static float Bounce(float x, float low, float high)
    {
        if (x < low) return low + (low - x);
        if (x > high)
        {
            float over = x - high;
            if (over > high) return low;
            return high - over;
        }
        return x;
    }

    static int Sign(float v)
    {
        if (v > 0f) return 1;
        if (v < 0f) return -1;
        return 0;
    }

    static bool Slow(float v, float most)
    {
        if (v != v) return false;
        if (v < 0f) return -v < most;
        return v < most;
    }

    public static void Returns(float dt, ref Game game, BodyColumns body)
    {
        for (int i = 0; i < body.Rows; i++)
        {
            float v = body.Vx[i];
            body.X[i] = Bounce(body.X[i] + v * dt, 0f, 320f);
            if (Slow(v, 40f)) v += Sign(v) * 2.5f;
            body.Vx[i] = v;
        }
    }

    public static void Sums(float dt, ref Game game, BodyColumns body)
    {
        int near = 0;
        uint bits = 7u;
        float sum = -0f, less = 0f;
        double total = game.Travelled;
        for (int i = 0; i < body.Rows; i++)
        {
            float x = body.X[i], v = body.Vx[i];
            if (x * x + v * v < 400f) near++;
            bits += (uint)(int)x;
            if (v > 0f) sum += v * dt;
            total += (double)x * v;
            less -= x;
            if (x > 1f)
            {
                near -= 2;
                if (v < 1f) total -= 0.5;
            }
        }
        game.Turns += near;
        game.Bits = bits;
        game.Last = sum + less;
        game.Travelled = total;
    }

    public static void Near(float dt, ref Game game, BodyColumns body)
    {
        int some = body.Rows < 40 ? body.Rows : 40;
        for (int i = 0; i < some; i++)
        {
            float x = body.X[i];
            int near = 0;
            for (int j = 0; j < some; j++)
            {
                float d = body.X[j] - x;
                if (d * d < 400f) near++;
            }
            body.Vx[i] = near;
        }
    }

    // The counter as a number of the row.
    public static void Counts(float dt, ref Game game, BodyColumns body)
    {
        int odd = 0;
        for (int i = 0; i < body.Rows; i++)
        {
            body.X[i] = body.X[i] + i * 0.25f;
            if ((i & 3) == 1 || (i * 7 & 2) == 2) body.Vx[i] = -body.Vx[i] + (uint)i * 3u;
            if (body.X[i] > i) odd += i;
        }
        game.Turns = odd;
    }

    public static void Some(float dt, ref Game game, BodyColumns body)
    {
        int some = body.Rows < 9 ? body.Rows : 9;
        for (int i = 1; i < some; i++) body.X[i] = body.X[i] + dt;
        // From below zero the first row stops the step; from 2 the loop runs past the
        // part's rows and stops there, having written every row before.
        int from = dt < 0f ? -1 : dt > 1f ? 2 : 0;
        game.Turns = from;
        for (int i = from; i < body.Rows + 2 * from; i++) body.Vx[i] = body.Vx[i] * 2f;
        game.Odd = true;
    }
}
