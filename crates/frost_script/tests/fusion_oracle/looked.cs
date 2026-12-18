using System;
using Coldwave;

// Loops that look up another part's row for each of their own (docs/fusion-native.md,
// "Lanes that look up their row"): by a slot, by a thing, into the loop's own part under
// another name, with clamps, picks, folded methods and whole numbers divided by numbers
// written. `RunLooked.cs`, `looked.mjs` and `looked.c` run them on the same worlds.
[FusionCompile]
public static class Looked
{
    static double Abs(double v) => v < 0.0 ? -v : v;

    // The sprite scene's step (`demos/sprites/motion.cs`), with its four clamps.
    public static void Slots(float delta, CritterColumns critter, TransformColumns transform)
    {
        double dt = delta;
        for (int i = 0; i < critter.Rows; i++)
        {
            int row = transform.Row(critter.Slot(i));
            double vx = critter.Vx[i], vy = critter.Vy[i] - 980.0 * dt;
            double x = transform.X[row] + vx * dt;
            double y = transform.Y[row] + vy * dt;
            if (x < 16.0) { x = 16.0; vx = Abs(vx); }
            if (x > 944.0) { x = 944.0; vx = -Abs(vx); }
            if (y < 16.0)
            {
                y = 16.0;
                vy = Abs(vy) * 0.85;
                int kick = (i * 7919 + (int)(x * 8.0)) % 1000;
                if (kick >= 500) vy += kick * 0.36;
            }
            if (y > 524.0) { y = 524.0; vy = -Abs(vy); }
            transform.X[row] = (float)x;
            transform.Y[row] = (float)y;
            critter.Vx[i] = (float)vx;
            critter.Vy[i] = (float)vy;
        }
    }

    // By a thing; the row as a number too; a column of whole numbers there, written under
    // an `if`; floats picked; whole numbers divided by numbers written.
    public static void Things(float delta, CritterColumns critter, TransformColumns transform)
    {
        for (int i = 0; i < critter.Rows; i++)
        {
            int row = transform.Row(critter.Thing(i));
            float x = transform.X[row];
            critter.Seen[i] = row * 3 + (int)x % 7 - (int)x / -3 + (int)((uint)row % 10u) + transform.Hits[row] / 4;
            if (x > critter.Vx[i]) transform.Hits[row] += 1;
            else transform.Y[row] = MathF.Max(transform.Y[row], x) * delta;
            transform.X[row] = x < 0f ? -x : x + critter.Vy[i];
        }
    }

    // The loop's own part, looked up under another name: each row finds its own.
    public static void Same(float delta, CritterColumns critter)
    {
        Again(delta, critter, critter);
    }

    static void Again(float delta, CritterColumns critter, CritterColumns again)
    {
        for (int i = 0; i < critter.Rows; i++)
        {
            int row = again.Row(critter.Slot(i));
            again.Vx[row] = again.Vx[row] * 0.5f + critter.Vy[i] + critter.Vx[i] * 0.25f;
            critter.Vy[i] = again.Vx[row] - delta;
        }
    }

    // Numbers written in a loop, which machine code holds in registers for the loop
    // (`csharp/constants.rs`): either side of the largest and the least that arm64's `fmov`
    // writes from its immediate, -0, the least double and float, the greatest float, and
    // not-a-numbers with payloads met by each (`looked.c` holds every bit of them, raw, the
    // same with the hold and without).
    public static void Held(float delta, CritterColumns critter)
    {
        for (int i = 0; i < critter.Rows; i++)
        {
            double x = critter.Vx[i];
            float y = critter.Vy[i];
            if (i % 4 == 1) x = BitConverter.Int64BitsToDouble(0x7ff4000000000000L + i);
            if (i % 4 == 2) y = BitConverter.Int32BitsToSingle(unchecked((int)0xffc00000u) + i);
            int bits = 0, k = 0;
            while (k < 3)
            {
                if (x > 31.0) bits |= 1;
                if (x > 32.0) bits |= 2;
                if (x < -0.12) bits |= 4;
                if (x < -0.125) bits |= 8;
                if (x == -0.0) bits |= 16;
                if (y >= 1.96875f) bits |= 32;
                if (y <= -1.9375f) bits |= 64;
                x = x * 1.0000001 + 480.0;
                x -= 4.9406564584124654e-324;
                y = y * 3.4028235e38f - 1e-45f;
                y += 0.1f;
                bits = bits * 3 + (x < 960.0 ? 1 : 0);
                k++;
            }
            critter.Vx[i] = (float)x;
            critter.Vy[i] = y * -0.0f;
            critter.Seen[i] = bits;
        }
    }

    // Boids' step (`demos/boids/main.cs`, its positions the critters' Vx and Vy): lists of
    // rows by cell kept in two arrays and walked by `while (j != -1)`, where `j` is proved
    // below the rows (`emit/ranged.rs`), and the walk's numbers held in registers
    // (`csharp/constants.rs`; `looked.rs` reads its machine code for that).
    public static void Boids(float delta, CritterColumns critter)
    {
        int n = critter.Rows;
        var xs = new double[n]; var ys = new double[n];
        var heads = new int[288]; var nexts = new int[n];
        Array.Fill(heads, -1);
        for (int i = 0; i < n; i++)
        {
            double x = Math.Abs(critter.Vx[i]) % 960, y = Math.Abs(critter.Vy[i]) % 480;
            xs[i] = x; ys[i] = y;
            int cell = (int)Math.Floor(y / 40) * 24 + (int)Math.Floor(x / 40);
            nexts[i] = heads[cell]; heads[cell] = i;
        }
        for (int i = 0; i < n; i++)
        {
            double x = xs[i], y = ys[i], ax = 0, ay = 0, sx = 0, sy = 0;
            int count = 0;
            for (int dy = -1; dy <= 1; dy++)
            {
                for (int cell = (i * 7 + dy * 24 + 288) % 288; cell < 288; cell += 97)
                {
                    int j = heads[cell];
                    while (j != -1)
                    {
                        if (j != i)
                        {
                            double rx = xs[j] - x, ry = ys[j] - y;
                            if (rx > 480) rx -= 960; else if (rx < -480) rx += 960;
                            if (ry > 240) ry -= 480; else if (ry < -240) ry += 480;
                            double d2 = rx * rx + ry * ry;
                            if (d2 < 1600 && d2 > 0)
                            {
                                count++; ax += rx; ay += ry;
                                if (d2 < 144) { sx -= rx / d2; sy -= ry / d2; }
                            }
                        }
                        j = nexts[j];
                    }
                }
            }
            critter.Seen[i] = count;
            critter.Vx[i] = (float)(x + ax * 0.001 + sx * 600);
            critter.Vy[i] = (float)(y + ay * 0.001 + sy * 600);
        }
    }

    // As `Boids`, with one head written past the rows by another path in some worlds: the
    // proof does not hold, and the walk stops at `xs[j]` where .NET does.
    public static void Spoilt(float delta, CritterColumns critter)
    {
        int n = critter.Rows;
        var xs = new double[n];
        var heads = new int[288]; var nexts = new int[n];
        Array.Fill(heads, -1);
        for (int i = 0; i < n; i++)
        {
            xs[i] = critter.Vx[i];
            int cell = i % 288;
            nexts[i] = heads[cell]; heads[cell] = i;
        }
        if (n % 3 == 1) heads[7] = n - 1 + (n & 1) * 2 + critter.Seen[0] * 0;
        for (int cell = 0; cell < 288; cell++)
        {
            int j = heads[cell];
            double sum = 0;
            while (j != -1)
            {
                sum += xs[j] * 0.5;
                j = nexts[j];
            }
            if (cell < n) critter.Vy[cell] = (float)sum;
        }
    }
}
