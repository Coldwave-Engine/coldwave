// Everything Fusion has, in one script, to hold the code generator to the oracle on more
// than three games: every operator on every type it works on, the conversions, structs as
// values (made, copied, nested, passed, returned), methods calling methods (one of them
// itself), every kind of loop with `break` and `continue`, and the two ways a step stops.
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

public struct Pair
{
    public float A;
    public int N;
}

public struct Nest
{
    public Pair P;
    public double D;
    public bool On;
}

[FusionCompile]
public static class All
{
    const int Low = 0xff;
    const float Edge = 7.5f;

    public static void Ints(float dt, ref Game game, BodyColumns body)
    {
        for (int i = 0; i < body.X.Length; i++)
        {
            int a = (int)body.X[i];
            int b = (int)(body.Vx[i] * 3f);
            int c = a + b * 7 - (a ^ b) + (a & Low) - (a | 3) + ~b + -a;
            c += a << (b & 7);
            c -= a >> 3;
            c ^= a >>> 5;
            c *= 3;
            c |= b << 40;
            c &= ~(1 << 30);
            if (b != 0)
            {
                c += a / b;
                c += a % b;
            }
            uint u = (uint)c;
            u = u * 2654435761u + (u >> 13) + (u << 7) + (u >>> 3);
            u /= 3u;
            u %= 1000u;
            u ^= ~(uint)a & 0xffu | 5u;
            game.Bits ^= u;
            game.Bits += u > 500u ? 1u : u < 20u ? 2u : u >= 400u ? 3u : u <= 30u ? 4u : 5u;
            bool odd = (c & 1) == 1;
            game.Odd = game.Odd ^ odd;
            game.Odd = (game.Odd & a < b) | (odd == game.Odd) | (odd != (u == 7u));
            game.Turns += odd && a > b || !(a <= b) ? 1 : c >= 0 ? 2 : 3;
            game.Turns--;
            body.X[i] = (float)+c * dt + (float)u;
        }
    }

    public static void Floats(float dt, ref Game game, BodyColumns body)
    {
        for (int i = 0; i < body.X.Length; i++)
        {
            float x = body.X[i], v = body.Vx[i];
            double d = x * 0.5 + v / 3.0 - (double)dt;
            float f = (float)d % Edge;
            f = -f + System.MathF.Abs(v) - System.MathF.Sqrt(System.MathF.Abs(x));
            d = System.Math.Sqrt(System.Math.Abs(d)) * 1e-3 - -d;
            bool big = x > 100f || v <= -5f;
            bool same = x == v, not = x != v, ge = d >= 1.0, lt = d < 0.25, le = d <= 0.0, gt = d > 9.0, eq = d == 0.0, ne = d != 1.0;
            if (big && !same) f += 1f;
            else if (not ^ ge) f -= 1f;
            else f *= 2f;
            f /= le | gt | eq & ne ? 3f : 1f;
            f++;
            d--;
            uint bits = (uint)(int)f;
            int t = (int)d;
            uint ut = (uint)x;
            float back = (float)t + (float)ut + (float)(double)bits + (float)(double)t;
            game.Travelled += d;
            game.Travelled *= 0.999;
            game.Last = lt ? back : f;
            body.Vx[i] = game.Last;
        }
    }

    static Pair Make(float a, int n)
    {
        Pair p = new Pair { A = a };
        p.N = n;
        return p;
    }

    static Nest Wrap(Pair p, double d) => new Nest { P = p, D = d, On = p.N > 2 };

    static float Sum(Nest n)
    {
        return n.P.A + (float)n.D + (n.On ? 1f : 0f);
    }

    static Pair Swap(Pair p)
    {
        Pair q = default;
        q.A = (float)p.N;
        q.N = (int)p.A;
        return q;
    }

    static void Count(ref Game game, int by)
    {
        game.Turns += by;
    }

    static int Fact(int n)
    {
        return n <= 1 ? 1 : n * Fact(n - 1);
    }

    static int Loops(int n)
    {
        int total = 0;
        for (int i = 0; i < n; i++)
        {
            if (i % 3 == 0) continue;
            if (i > 20) break;
            total += i;
        }
        int j = n;
        while (j > 0)
        {
            j -= 2;
            if (j == 5) break;
            if (j == 9) continue;
            total++;
        }
        for (int k = n; k > 0; k /= 2)
        {
            if ((k & 1) == 0) continue;
            total += k;
        }
        for (;;)
        {
            total--;
            if (total < 100) break;
            total /= 2;
        }
        return total;
    }

    // Columns and what the script keeps, handed on.
    static float Reach(ref Game game, BodyColumns body, int row, float by)
    {
        Count(ref game, 1);
        body.X[row] += by;
        return body.Vx[row];
    }

    public static void Structs(float dt, ref Game game, BodyColumns body)
    {
        for (int i = 0; i < body.X.Length; i++)
        {
            Pair p = Make(body.X[i], i);
            Nest n = Wrap(i % 2 == 0 ? p : Swap(p), body.Vx[i]);
            n.P.A += dt;
            n.P.N++;
            Nest copy = n;
            copy.P = Swap(copy.P);
            Count(ref game, Loops(i & 63) + Fact(i & 7));
            body.X[i] = Sum(n) - Sum(copy);
            body.Vx[body.X.Length - 1 - i] -= 1f;
            body.Vx[i] = Reach(ref game, body, body.X.Length - 1 - i, dt) * 0.5f;
        }
    }

    // An index past the end, or before the start, or a whole number divided by zero,
    // depending on `dt`; and after it, writes that must not happen.
    public static void Stops(float dt, ref Game game, BodyColumns body)
    {
        int at = (int)dt;
        game.Bits = 7u;
        game.Turns = 100 / at;
        body.X[at] = 1f;
        game.Last = 2f;
    }
}
