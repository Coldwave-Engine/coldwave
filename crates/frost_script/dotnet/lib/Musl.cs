// musl's maths in C#: the sine, cosine, tangent, arc tangent (of one number and of two),
// exponential, natural logarithm and power of a `double`, each the routine the engine gives
// Luau's `math` (`src/math.rs`: the `libm` crate, which is musl's, which is FreeBSD's msun),
// operation for operation, so each answer is that routine's to the last bit: held on a grid
// of numbers by `tests/fusion_oracle/musl.rs`. Written in what Fusion compiles, so a sine in
// a `[FusionCompile]` class is code of the game's own module and not a call out of it, and
// .NET runs the same lines: one routine on every route. `Maths.Sin` and its kin are these,
// and `Math.Sin` and `MathF.Sin` at every call of a game's are pointed here (`Handles.cs`,
// `Redirects`). Of a `float` each is the `double`'s, rounded once.
//
// What each does not do that the C does: raise the processor's flags (inexact, underflow),
// which nothing in a game reads.
//
// From musl (https://musl.libc.org), MIT, Copyright (c) 2005-2020 Rich Felker, et al.,
// through the `libm` crate (MIT); the routines are FreeBSD's, under this notice:
//
//   Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
//   Developed at SunSoft, a Sun Microsystems, Inc. business.
//   Permission to use, copy, modify, and distribute this
//   software is freely granted, provided that this notice
//   is preserved.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// musl's maths, the same bits on every machine and every route.
    [FusionCompile]
    public static class Musl
    {
        // A double's high word, its low word, and a double of two words.
        static int High(double x) => (int)(System.BitConverter.DoubleToInt64Bits(x) >> 32);
        static uint Low(double x) => (uint)System.BitConverter.DoubleToInt64Bits(x);
        static double Made(int high, uint low) => System.BitConverter.Int64BitsToDouble(((long)high << 32) | (long)low);
        static double LowZero(double x) => System.BitConverter.Int64BitsToDouble(System.BitConverter.DoubleToInt64Bits(x) & -4294967296L);
        // A not-a-number is the one number that is not itself (compared with itself on purpose).
#pragma warning disable CS1718
        static bool Nan(double x) => x != x;
#pragma warning restore CS1718

        const double X1p24 = 16777216.0;
        const double X1p_24 = 5.9604644775390625e-8;

        public static float Sin(float x) => (float)Sin((double)x);
        public static float Cos(float x) => (float)Cos((double)x);
        public static float Tan(float x) => (float)Tan((double)x);
        public static float Atan(float x) => (float)Atan((double)x);
        public static float Atan2(float y, float x) => (float)Atan2((double)y, (double)x);
        public static float Exp(float x) => (float)Exp((double)x);
        public static float Log(float x) => (float)Log((double)x);
        public static float Pow(float x, float y) => (float)Pow((double)x, (double)y);

        public static double Sin(double x)
        {
            int ix = High(x) & 0x7fffffff;
            if (ix <= 0x3fe921fb) return ix < 0x3e500000 ? x : KSin(x, 0.0, 0);
            if (ix >= 0x7ff00000) return x - x;
            int n = RemPio2(x, out double y0, out double y1) & 3;
            return n == 0 ? KSin(y0, y1, 1) : n == 1 ? KCos(y0, y1) : n == 2 ? -KSin(y0, y1, 1) : -KCos(y0, y1);
        }

        public static double Cos(double x)
        {
            int ix = High(x) & 0x7fffffff;
            if (ix <= 0x3fe921fb) return ix < 0x3e46a09e ? 1.0 : KCos(x, 0.0);
            if (ix >= 0x7ff00000) return x - x;
            int n = RemPio2(x, out double y0, out double y1) & 3;
            return n == 0 ? KCos(y0, y1) : n == 1 ? -KSin(y0, y1, 1) : n == 2 ? -KCos(y0, y1) : KSin(y0, y1, 1);
        }

        public static double Tan(double x)
        {
            int ix = High(x) & 0x7fffffff;
            if (ix <= 0x3fe921fb) return ix < 0x3e400000 ? x : KTan(x, 0.0, 0);
            if (ix >= 0x7ff00000) return x - x;
            int n = RemPio2(x, out double y0, out double y1);
            return KTan(y0, y1, n & 1);
        }

        // The sine of `x + y` for `x` within a quarter of pi of 0, `y` its tail (`iy` 0 for no tail).
        static double KSin(double x, double y, int iy)
        {
            const double S1 = -1.66666666666666324348e-01, S2 = 8.33333333332248946124e-03, S3 = -1.98412698298579493134e-04,
                S4 = 2.75573137070700676789e-06, S5 = -2.50507602534068634195e-08, S6 = 1.58969099521155010221e-10;
            double z = x * x;
            double w = z * z;
            double r = S2 + z * (S3 + z * S4) + z * w * (S5 + z * S6);
            double v = z * x;
            return iy == 0 ? x + v * (S1 + z * r) : x - ((z * (0.5 * y - v * r) - y) - v * S1);
        }

        // The cosine of `x + y` for `x` within a quarter of pi of 0, `y` its tail.
        static double KCos(double x, double y)
        {
            const double C1 = 4.16666666666666019037e-02, C2 = -1.38888888888741095749e-03, C3 = 2.48015872894767294178e-05,
                C4 = -2.75573143513906633035e-07, C5 = 2.08757232129817482790e-09, C6 = -1.13596475577881948265e-11;
            double z = x * x;
            double w = z * z;
            double r = z * (C1 + z * (C2 + z * C3)) + w * w * (C4 + z * (C5 + z * C6));
            double hz = 0.5 * z;
            w = 1.0 - hz;
            return w + (((1.0 - w) - hz) + (z * r - x * y));
        }

        // The tangent of `x + y` for `x` within a quarter of pi of 0, or with `odd` -1 over it.
        static double KTan(double x, double y, int odd)
        {
            const double T0 = 3.33333333333334091986e-01, T1 = 1.33333333333201242699e-01, T2 = 5.39682539762260521377e-02,
                T3 = 2.18694882948595424599e-02, T4 = 8.86323982359930005737e-03, T5 = 3.59207910759131235356e-03,
                T6 = 1.45620945432529025516e-03, T7 = 5.88041240820264096874e-04, T8 = 2.46463134818469906812e-04,
                T9 = 7.81794442939557092300e-05, T10 = 7.14072491382608190305e-05, T11 = -1.85586374855275456654e-05,
                T12 = 2.59073051863633712884e-05, Pio4 = 7.85398163397448278999e-01, Pio4Lo = 3.06161699786838301793e-17;
            int hx = High(x);
            bool big = (hx & 0x7fffffff) >= 0x3FE59428;
            if (big)
            {
                if (hx < 0)
                {
                    x = -x;
                    y = -y;
                }
                x = (Pio4 - x) + (Pio4Lo - y);
                y = 0.0;
            }
            double z = x * x;
            double w = z * z;
            double r = T1 + w * (T3 + w * (T5 + w * (T7 + w * (T9 + w * T11))));
            double v = z * (T2 + w * (T4 + w * (T6 + w * (T8 + w * (T10 + w * T12)))));
            double s = z * x;
            r = y + z * (s * (r + v) + y) + s * T0;
            w = x + r;
            if (big)
            {
                s = 1.0 - 2.0 * (double)odd;
                v = s - 2.0 * (x + (r - w * w / (w + s)));
                return hx < 0 ? -v : v;
            }
            if (odd == 0) return w;
            double w0 = LowZero(w);
            v = r - (w0 - x);
            double a = -1.0 / w;
            double a0 = LowZero(a);
            return a0 + a * (1.0 + a0 * w0 + a0 * v);
        }

        const double Pio2_1 = 1.57079632673412561417e+00, Pio2_1t = 6.07710050650619224932e-11;

        // `x` less the nearest multiple of half of pi, as two numbers whose sum it is, and
        // which multiple (its low bits). For a finite `x` over a quarter of pi.
        static int RemPio2(double x, out double y0, out double y1)
        {
            int hx = High(x);
            int ix = hx & 0x7fffffff;
            if (ix <= 0x400f6a7a)
            {
                if ((ix & 0xfffff) == 0x921fb) return Medium(x, ix, out y0, out y1);
                if (ix <= 0x4002d97c) return Near(x, hx < 0 ? -1 : 1, out y0, out y1);
                return Near(x, hx < 0 ? -2 : 2, out y0, out y1);
            }
            if (ix <= 0x401c463b)
            {
                if (ix <= 0x4015fdbc)
                {
                    if (ix == 0x4012d97c) return Medium(x, ix, out y0, out y1);
                    return Near(x, hx < 0 ? -3 : 3, out y0, out y1);
                }
                if (ix == 0x401921fb) return Medium(x, ix, out y0, out y1);
                return Near(x, hx < 0 ? -4 : 4, out y0, out y1);
            }
            if (ix < 0x413921fb) return Medium(x, ix, out y0, out y1);
            // The rest are large: `z` is `|x|` scaled to 24 bits above its point, in three parts.
            long ui = System.BitConverter.DoubleToInt64Bits(x);
            ui &= 0x000fffffffffffffL;
            ui |= (long)(0x3ff + 23) << 52;
            double z = System.BitConverter.Int64BitsToDouble(ui);
            double[] tx = new double[3];
            for (int i = 0; i < 2; i++)
            {
                tx[i] = (double)(int)z;
                z = (z - tx[i]) * X1p24;
            }
            tx[2] = z;
            int last = 2;
            while (last != 0 && tx[last] == 0.0) last--;
            int n = Large(tx, last + 1, (ix >> 20) - (0x3ff + 23), out double t0, out double t1);
            if (hx < 0)
            {
                y0 = -t0;
                y1 = -t1;
                return -n;
            }
            y0 = t0;
            y1 = t1;
            return n;
        }

        // `x` within `n` halves of pi of 0, `n` from -4 to 4 and not 0: one round, good to 85 bits.
        static int Near(double x, int n, out double y0, out double y1)
        {
            double many = (double)n;
            double z = x - many * Pio2_1;
            y0 = z - many * Pio2_1t;
            y1 = (z - y0) - many * Pio2_1t;
            return n;
        }

        // `x` under 2^20 halves of pi.
        static int Medium(double x, int ix, out double y0, out double y1)
        {
            const double ToInt = 6755399441055744.0, InvPio2 = 6.36619772367581382433e-01,
                Pio2_2 = 6.07710050630396597660e-11, Pio2_2t = 2.02226624879595063154e-21,
                Pio2_3 = 2.02226624871116645580e-21, Pio2_3t = 8.47842766036889956997e-32;
            double fn = (x * InvPio2 + ToInt) - ToInt;
            int n = (int)fn;
            double r = x - fn * Pio2_1;
            double w = fn * Pio2_1t;
            y0 = r - w;
            int ex = ix >> 20;
            if (ex - (High(y0) >> 20 & 0x7ff) > 16)
            {
                double t = r;
                w = fn * Pio2_2;
                r = t - w;
                w = fn * Pio2_2t - ((t - r) - w);
                y0 = r - w;
                if (ex - (High(y0) >> 20 & 0x7ff) > 49)
                {
                    t = r;
                    w = fn * Pio2_3;
                    r = t - w;
                    w = fn * Pio2_3t - ((t - r) - w);
                    y0 = r - w;
                }
            }
            y1 = (r - y0) - w;
            return n;
        }

        // The digits of 2 over pi after its point, 24 bits at a time.
        static int Ipio2(int at) => at switch
        {
                0 => 0xA2F983, 1 => 0x6E4E44, 2 => 0x1529FC, 3 => 0x2757D1, 4 => 0xF534DD, 5 => 0xC0DB62,
                6 => 0x95993C, 7 => 0x439041, 8 => 0xFE5163, 9 => 0xABDEBB, 10 => 0xC561B7, 11 => 0x246E3A,
                12 => 0x424DD2, 13 => 0xE00649, 14 => 0x2EEA09, 15 => 0xD1921C, 16 => 0xFE1DEB, 17 => 0x1CB129,
                18 => 0xA73EE8, 19 => 0x8235F5, 20 => 0x2EBB44, 21 => 0x84E99C, 22 => 0x7026B4, 23 => 0x5F7E41,
                24 => 0x3991D6, 25 => 0x398353, 26 => 0x39F49C, 27 => 0x845F8B, 28 => 0xBDF928, 29 => 0x3B1FF8,
                30 => 0x97FFDE, 31 => 0x05980F, 32 => 0xEF2F11, 33 => 0x8B5A0A, 34 => 0x6D1F6D, 35 => 0x367ECF,
                36 => 0x27CB09, 37 => 0xB74F46, 38 => 0x3F669E, 39 => 0x5FEA2D, 40 => 0x7527BA, 41 => 0xC7EBE5,
                42 => 0xF17B3D, 43 => 0x0739F7, 44 => 0x8A5292, 45 => 0xEA6BFB, 46 => 0x5FB11F, 47 => 0x8D5D08,
                48 => 0x560330, 49 => 0x46FC7B, 50 => 0x6BABF0, 51 => 0xCFBC20, 52 => 0x9AF436, 53 => 0x1DA9E3,
                54 => 0x91615E, 55 => 0xE61B08, 56 => 0x659985, 57 => 0x5F14A0, 58 => 0x68408D, 59 => 0xFFD880,
                60 => 0x4D7327, 61 => 0x310606, 62 => 0x1556CA, 63 => 0x73A8C9, 64 => 0x60E27B, 65 => 0xC08C6B,
                _ => 0,
        };

        // Half of pi, 24 bits at a time.
        static double Pio2(int at) => at switch
        {
            0 => 1.57079625129699707031e+00, 1 => 7.54978941586159635335e-08, 2 => 5.39030252995776476554e-15,
            3 => 3.28200341580791294123e-22, 4 => 1.27065575308067607349e-29, 5 => 1.22933308981111328932e-36,
            6 => 2.73370053816464559624e-44, _ => 2.16741683877804819444e-51,
        };

        // `x[0..nx]`, 24 bits each and the first `e0` above the point, less the nearest multiple
        // of half of pi, as two numbers; the multiple's low three bits. FreeBSD's
        // `__kernel_rem_pio2` for a `double` (its `prec` 1).
        static int Large(double[] x, int nx, int e0, out double y0, out double y1)
        {
            const int jk = 4;
            double[] f = new double[20];
            double[] fq = new double[20];
            double[] q = new double[20];
            int[] iq = new int[20];
            int jx = nx - 1;
            int jv = (e0 - 3) / 24;
            if (jv < 0) jv = 0;
            int q0 = e0 - 24 * (jv + 1);
            int j = jv - jx;
            for (int i = 0; i <= jx + jk; i++)
            {
                f[i] = j < 0 ? 0.0 : (double)Ipio2(j);
                j++;
            }
            double fw;
            for (int i = 0; i <= jk; i++)
            {
                fw = 0.0;
                for (j = 0; j <= jx; j++) fw += x[j] * f[jx + i - j];
                q[i] = fw;
            }
            int jz = jk;
            int n;
            int ih;
            double z;
            while (true)
            {
                // Distil `q` into `iq`, from its end.
                int i = 0;
                z = q[jz];
                for (j = jz; j >= 1; j--)
                {
                    fw = (double)(int)(X1p_24 * z);
                    iq[i] = (int)(z - X1p24 * fw);
                    z = q[j - 1] + fw;
                    i++;
                }
                z = Scalbn(z, q0);
                z -= 8.0 * System.Math.Floor(z * 0.125);
                n = (int)z;
                z -= (double)n;
                ih = 0;
                if (q0 > 0)
                {
                    i = iq[jz - 1] >> (24 - q0);
                    n += i;
                    iq[jz - 1] = iq[jz - 1] - (i << (24 - q0));
                    ih = iq[jz - 1] >> (23 - q0);
                }
                else if (q0 == 0) ih = iq[jz - 1] >> 23;
                else if (z >= 0.5) ih = 2;
                if (ih > 0)
                {
                    n += 1;
                    int carry = 0;
                    for (i = 0; i < jz; i++)
                    {
                        j = iq[i];
                        if (carry == 0)
                        {
                            if (j != 0)
                            {
                                carry = 1;
                                iq[i] = 0x1000000 - j;
                            }
                        }
                        else iq[i] = 0xffffff - j;
                    }
                    if (q0 == 1) iq[jz - 1] = iq[jz - 1] & 0x7fffff;
                    else if (q0 == 2) iq[jz - 1] = iq[jz - 1] & 0x3fffff;
                    if (ih == 2)
                    {
                        z = 1.0 - z;
                        if (carry != 0) z -= Scalbn(1.0, q0);
                    }
                }
                if (z != 0.0) break;
                j = 0;
                for (i = jz - 1; i >= jk; i--) j |= iq[i];
                if (j != 0) break;
                // More terms are needed: as many as `iq` has zeros below `jk`.
                int k = 1;
                while (iq[jk - k] == 0) k++;
                for (i = jz + 1; i <= jz + k; i++)
                {
                    f[jx + i] = (double)Ipio2(jv + i);
                    fw = 0.0;
                    for (j = 0; j <= jx; j++) fw += x[j] * f[jx + i - j];
                    q[i] = fw;
                }
                jz += k;
            }
            if (z == 0.0)
            {
                jz--;
                q0 -= 24;
                while (iq[jz] == 0)
                {
                    jz--;
                    q0 -= 24;
                }
            }
            else
            {
                z = Scalbn(z, -q0);
                if (z >= X1p24)
                {
                    fw = (double)(int)(X1p_24 * z);
                    iq[jz] = (int)(z - X1p24 * fw);
                    jz++;
                    q0 += 24;
                    iq[jz] = (int)fw;
                }
                else iq[jz] = (int)z;
            }
            fw = Scalbn(1.0, q0);
            for (int i = jz; i >= 0; i--)
            {
                q[i] = fw * (double)iq[i];
                fw *= X1p_24;
            }
            for (int i = jz; i >= 0; i--)
            {
                fw = 0.0;
                for (int k = 0; k <= jk && k <= jz - i; k++) fw += Pio2(k) * q[i + k];
                fq[jz - i] = fw;
            }
            fw = 0.0;
            for (int i = jz; i >= 0; i--) fw += fq[i];
            y0 = ih == 0 ? fw : -fw;
            fw = fq[0] - fw;
            for (int i = 1; i <= jz; i++) fw += fq[i];
            y1 = ih == 0 ? fw : -fw;
            return n & 7;
        }

        // `x` times 2 to the `n`.
        static double Scalbn(double x, int n)
        {
            const double X1p1023 = 8.98846567431157953865e+307, X1p_969 = 2.00416836000897277800e-292;
            if (n > 1023)
            {
                x *= X1p1023;
                n -= 1023;
                if (n > 1023)
                {
                    x *= X1p1023;
                    n -= 1023;
                    if (n > 1023) n = 1023;
                }
            }
            else if (n < -1022)
            {
                x *= X1p_969;
                n += 969;
                if (n < -1022)
                {
                    x *= X1p_969;
                    n += 969;
                    if (n < -1022) n = -1022;
                }
            }
            return x * Made((0x3ff + n) << 20, 0);
        }

        public static double Atan(double x)
        {
            const double A0 = 3.33333333333329318027e-01, A1 = -1.99999999998764832476e-01, A2 = 1.42857142725034663711e-01,
                A3 = -1.11111104054623557880e-01, A4 = 9.09088713343650656196e-02, A5 = -7.69187620504482999495e-02,
                A6 = 6.66107313738753120669e-02, A7 = -5.83357013379057348645e-02, A8 = 4.97687799461593236017e-02,
                A9 = -3.65315727442169155270e-02, A10 = 1.62858201153657823623e-02;
            int hx = High(x);
            int ix = hx & 0x7fffffff;
            if (ix >= 0x44100000)
            {
                if (Nan(x)) return x;
                // Half of pi (the C adds 2 to the -120, which is lost in it, to raise a flag).
                return hx < 0 ? -1.57079632679489655800e+00 : 1.57079632679489655800e+00;
            }
            int id;
            if (ix < 0x3fdc0000)
            {
                if (ix < 0x3e400000) return x;
                id = -1;
            }
            else
            {
                x = System.Math.Abs(x);
                if (ix < 0x3ff30000)
                {
                    if (ix < 0x3fe60000)
                    {
                        x = (2.0 * x - 1.0) / (2.0 + x);
                        id = 0;
                    }
                    else
                    {
                        x = (x - 1.0) / (x + 1.0);
                        id = 1;
                    }
                }
                else if (ix < 0x40038000)
                {
                    x = (x - 1.5) / (1.0 + 1.5 * x);
                    id = 2;
                }
                else
                {
                    x = -1.0 / x;
                    id = 3;
                }
            }
            double z = x * x;
            double w = z * z;
            double s1 = z * (A0 + w * (A2 + w * (A4 + w * (A6 + w * (A8 + w * A10)))));
            double s2 = w * (A1 + w * (A3 + w * (A5 + w * (A7 + w * A9))));
            if (id < 0) return x - x * (s1 + s2);
            double high = id == 0 ? 4.63647609000806093515e-01 : id == 1 ? 7.85398163397448278999e-01 : id == 2 ? 9.82793723247329054082e-01 : 1.57079632679489655800e+00;
            double low = id == 0 ? 2.26987774529616870924e-17 : id == 1 ? 3.06161699786838301793e-17 : id == 2 ? 1.39033110312309984516e-17 : 6.12323399573676603587e-17;
            z = high - (x * (s1 + s2) - low - x);
            return hx < 0 ? -z : z;
        }

        public static double Atan2(double y, double x)
        {
            const double Pi = 3.1415926535897931160E+00, PiLo = 1.2246467991473531772E-16;
            if (Nan(x) || Nan(y)) return x + y;
            int hx = High(x);
            uint lx = Low(x);
            int hy = High(y);
            uint ly = Low(y);
            if (hx == 0x3ff00000 && lx == 0) return Atan(y);
            // Twice the sign of `x` and the sign of `y`.
            int m = ((hy >> 31) & 1) | ((hx >> 30) & 2);
            int ix = hx & 0x7fffffff;
            int iy = hy & 0x7fffffff;
            if (iy == 0 && ly == 0) return m < 2 ? y : m == 2 ? Pi : -Pi;
            if (ix == 0 && lx == 0) return (m & 1) != 0 ? -Pi / 2.0 : Pi / 2.0;
            if (ix == 0x7ff00000)
            {
                if (iy == 0x7ff00000) return m == 0 ? Pi / 4.0 : m == 1 ? -Pi / 4.0 : m == 2 ? 3.0 * Pi / 4.0 : -3.0 * Pi / 4.0;
                return m == 0 ? 0.0 : m == 1 ? -0.0 : m == 2 ? Pi : -Pi;
            }
            if ((uint)ix + (64u << 20) < (uint)iy || iy == 0x7ff00000) return (m & 1) != 0 ? -Pi / 2.0 : Pi / 2.0;
            double z = (m & 2) != 0 && (uint)iy + (64u << 20) < (uint)ix ? 0.0 : Atan(System.Math.Abs(y / x));
            return m == 0 ? z : m == 1 ? -z : m == 2 ? Pi - (z - PiLo) : (z - PiLo) - Pi;
        }

        public static double Exp(double x)
        {
            const double Ln2Hi = 6.93147180369123816490e-01, Ln2Lo = 1.90821492927058770002e-10, InvLn2 = 1.44269504088896338700e+00,
                P1 = 1.66666666666666019037e-01, P2 = -2.77777777770155933842e-03, P3 = 6.61375632143793436117e-05,
                P4 = -1.65339022054652515390e-06, P5 = 4.13813679705723846039e-08;
            int hx = High(x);
            int sign = (hx >> 31) & 1;
            hx &= 0x7fffffff;
            if (hx >= 0x4086232b)
            {
                if (Nan(x)) return x;
                if (x > 709.782712893383973096) return x * 8.98846567431157953865e+307;
                if (x < -745.13321910194110842) return 0.0;
            }
            double hi;
            double lo;
            int k;
            if (hx > 0x3fd62e42)
            {
                k = hx >= 0x3ff0a2b2 ? (int)(InvLn2 * x + (sign != 0 ? -0.5 : 0.5)) : 1 - sign - sign;
                hi = x - (double)k * Ln2Hi;
                lo = (double)k * Ln2Lo;
                x = hi - lo;
            }
            else if (hx > 0x3e300000)
            {
                k = 0;
                hi = x;
                lo = 0.0;
            }
            else return 1.0 + x;
            double xx = x * x;
            double c = x - xx * (P1 + xx * (P2 + xx * (P3 + xx * (P4 + xx * P5))));
            double y = 1.0 + (x * c / (2.0 - c) - lo + hi);
            return k == 0 ? y : Scalbn(y, k);
        }

        public static double Log(double x)
        {
            const double Ln2Hi = 6.93147180369123816490e-01, Ln2Lo = 1.90821492927058770002e-10,
                Lg1 = 6.666666666666735130e-01, Lg2 = 3.999999999940941908e-01, Lg3 = 2.857142874366239149e-01,
                Lg4 = 2.222219843214978396e-01, Lg5 = 1.818357216161805012e-01, Lg6 = 1.531383769920937332e-01,
                Lg7 = 1.479819860511658591e-01;
            long ui = System.BitConverter.DoubleToInt64Bits(x);
            uint hx = (uint)(ui >> 32);
            int k = 0;
            if (hx < 0x00100000 || (hx >> 31) != 0)
            {
                if ((ui << 1) == 0) return -1.0 / (x * x);
                if ((hx >> 31) != 0) return (x - x) / 0.0;
                // A subnormal: scaled up.
                k -= 54;
                x *= 18014398509481984.0;
                ui = System.BitConverter.DoubleToInt64Bits(x);
                hx = (uint)(ui >> 32);
            }
            else if (hx >= 0x7ff00000) return x;
            else if (hx == 0x3ff00000 && (ui << 32) == 0) return 0.0;
            // `x` brought into the square root of a half up to the square root of 2.
            hx += 0x3ff00000 - 0x3fe6a09e;
            k += (int)(hx >> 20) - 0x3ff;
            hx = (hx & 0x000fffff) + 0x3fe6a09e;
            x = Made((int)hx, (uint)ui);
            double f = x - 1.0;
            double hfsq = 0.5 * f * f;
            double s = f / (2.0 + f);
            double z = s * s;
            double w = z * z;
            double t1 = w * (Lg2 + w * (Lg4 + w * Lg6));
            double t2 = z * (Lg1 + w * (Lg3 + w * (Lg5 + w * Lg7)));
            double r = t2 + t1;
            double dk = (double)k;
            return s * (hfsq + r) + dk * Ln2Lo - hfsq + f + dk * Ln2Hi;
        }

        public static double Pow(double x, double y)
        {
            const double Two53 = 9007199254740992.0, Huge = 1.0e300, Tiny = 1.0e-300,
                L1 = 5.99999999999994648725e-01, L2 = 4.28571428578550184252e-01, L3 = 3.33333329818377432918e-01,
                L4 = 2.72728123808534006489e-01, L5 = 2.30660745775561754067e-01, L6 = 2.06975017800338417784e-01,
                P1 = 1.66666666666666019037e-01, P2 = -2.77777777770155933842e-03, P3 = 6.61375632143793436117e-05,
                P4 = -1.65339022054652515390e-06, P5 = 4.13813679705723846039e-08,
                Lg2 = 6.93147180559945286227e-01, Lg2H = 6.93147182464599609375e-01, Lg2L = -1.90465429995776804525e-09,
                Ovt = 8.0085662595372944372e-017, Cp = 9.61796693925975554329e-01, CpH = 9.61796700954437255859e-01,
                CpL = -7.02846165095275826516e-09, IvLn2 = 1.44269504088896338700e+00, IvLn2H = 1.44269502162933349609e+00,
                IvLn2L = 1.92596299112661746887e-08;
            int hx = High(x);
            uint lx = Low(x);
            int hy = High(y);
            uint ly = Low(y);
            int ix = hx & 0x7fffffff;
            int iy = hy & 0x7fffffff;
            if (iy == 0 && ly == 0) return 1.0;
            if (hx == 0x3ff00000 && lx == 0) return 1.0;
            if (ix > 0x7ff00000 || (ix == 0x7ff00000 && lx != 0) || iy > 0x7ff00000 || (iy == 0x7ff00000 && ly != 0)) return x + y;
            // Whether `y` is a whole number when `x` is under 0: 0 not one, 1 an odd one, 2 an even one.
            int yisint = 0;
            int k;
            int j;
            if (hx < 0)
            {
                if (iy >= 0x43400000) yisint = 2;
                else if (iy >= 0x3ff00000)
                {
                    k = (iy >> 20) - 0x3ff;
                    if (k > 20)
                    {
                        j = (int)(ly >> (52 - k));
                        if ((j << (52 - k)) == (int)ly) yisint = 2 - (j & 1);
                    }
                    else if (ly == 0)
                    {
                        j = iy >> (20 - k);
                        if ((j << (20 - k)) == iy) yisint = 2 - (j & 1);
                    }
                }
            }
            if (ly == 0)
            {
                if (iy == 0x7ff00000)
                    return ix == 0x3ff00000 && lx == 0 ? 1.0 : ix >= 0x3ff00000 ? (hy >= 0 ? y : 0.0) : (hy >= 0 ? 0.0 : -y);
                if (iy == 0x3ff00000) return hy >= 0 ? x : 1.0 / x;
                if (hy == 0x40000000) return x * x;
                if (hy == 0x3fe00000 && hx >= 0) return System.Math.Sqrt(x);
            }
            double ax = System.Math.Abs(x);
            if (lx == 0 && (ix == 0x7ff00000 || ix == 0 || ix == 0x3ff00000))
            {
                double near = ax;
                if (hy < 0) near = 1.0 / near;
                if (hx < 0)
                {
                    if (ix == 0x3ff00000 && yisint == 0) near = (near - near) / (near - near);
                    else if (yisint == 1) near = -near;
                }
                return near;
            }
            double s = 1.0;
            if (hx < 0)
            {
                if (yisint == 0) return (x - x) / (x - x);
                if (yisint == 1) s = -1.0;
            }
            double t1;
            double t2;
            if (iy > 0x41e00000)
            {
                if (iy > 0x43f00000)
                {
                    if (ix <= 0x3fefffff) return hy < 0 ? Huge * Huge : Tiny * Tiny;
                    if (ix >= 0x3ff00000) return hy > 0 ? Huge * Huge : Tiny * Tiny;
                }
                if (ix < 0x3fefffff) return hy < 0 ? s * Huge * Huge : s * Tiny * Tiny;
                if (ix > 0x3ff00000) return hy > 0 ? s * Huge * Huge : s * Tiny * Tiny;
                // `x` is within 2 to the -20 of 1: its logarithm by a few terms.
                double t = ax - 1.0;
                double w = (t * t) * (0.5 - t * (0.3333333333333333333333 - t * 0.25));
                double u = IvLn2H * t;
                double v = t * IvLn2L - w * IvLn2;
                t1 = LowZero(u + v);
                t2 = v - (t1 - u);
            }
            else
            {
                int n = 0;
                if (ix < 0x00100000)
                {
                    ax *= Two53;
                    n -= 53;
                    ix = High(ax);
                }
                n += (ix >> 20) - 0x3ff;
                j = ix & 0x000fffff;
                ix = j | 0x3ff00000;
                if (j <= 0x3988E) k = 0;
                else if (j < 0xBB67A) k = 1;
                else
                {
                    k = 0;
                    n += 1;
                    ix -= 0x00100000;
                }
                ax = Made(ix, Low(ax));
                double bp = k == 0 ? 1.0 : 1.5;
                double u = ax - bp;
                double v = 1.0 / (ax + bp);
                double ss = u * v;
                double sH = LowZero(ss);
                double tH = Made(((ix >> 1) | 0x20000000) + 0x00080000 + (k << 18), 0);
                double tL = ax - (tH - bp);
                double sL = v * ((u - sH * tH) - sH * tL);
                double s2 = ss * ss;
                double r = s2 * s2 * (L1 + s2 * (L2 + s2 * (L3 + s2 * (L4 + s2 * (L5 + s2 * L6)))));
                r += sL * (sH + ss);
                s2 = sH * sH;
                tH = LowZero(3.0 + s2 + r);
                tL = r - ((tH - 3.0) - s2);
                u = sH * tH;
                v = sL * tH + tL * ss;
                double pH = LowZero(u + v);
                double pL = v - (pH - u);
                double zH = CpH * pH;
                double zL = CpL * pH + pL * Cp + (k == 0 ? 0.0 : 1.35003920212974897128e-08);
                double dpH = k == 0 ? 0.0 : 5.84962487220764160156e-01;
                double t = (double)n;
                t1 = LowZero(((zH + zL) + dpH) + t);
                t2 = zL - (((t1 - t) - dpH) - zH);
            }
            // `y` times the logarithm, in two parts, and 2 to that.
            double y1 = LowZero(y);
            double lower = (y - y1) * t1 + y * t2;
            double upper = y1 * t1;
            double z = lower + upper;
            j = High(z);
            int i = (int)Low(z);
            if (j >= 0x40900000)
            {
                if (((j - 0x40900000) | i) != 0) return s * Huge * Huge;
                if (lower + Ovt > z - upper) return s * Huge * Huge;
            }
            else if ((j & 0x7fffffff) >= 0x4090cc00)
            {
                if ((((uint)j - 0xc090cc00) | (uint)i) != 0) return s * Tiny * Tiny;
                if (lower <= z - upper) return s * Tiny * Tiny;
            }
            i = j & 0x7fffffff;
            k = (i >> 20) - 0x3ff;
            int scale = 0;
            if (i > 0x3fe00000)
            {
                scale = j + (0x00100000 >> (k + 1));
                k = ((scale & 0x7fffffff) >> 20) - 0x3ff;
                double whole = Made(scale & ~(0x000fffff >> k), 0);
                scale = ((scale & 0x000fffff) | 0x00100000) >> (20 - k);
                if (j < 0) scale = -scale;
                upper -= whole;
            }
            double high = LowZero(lower + upper);
            double a = high * Lg2H;
            double b = (lower - (high - upper)) * Lg2 + high * Lg2L;
            z = a + b;
            double tail = b - (z - a);
            double zz = z * z;
            double c = z - zz * (P1 + zz * (P2 + zz * (P3 + zz * (P4 + zz * P5))));
            double left = (z * c) / (c - 2.0) - (tail + z * tail);
            z = 1.0 - (left - z);
            j = High(z);
            j += scale << 20;
            z = (j >> 20) <= 0 ? Scalbn(z, scale) : Made(j, Low(z));
            return s * z;
        }
    }
}
