// A game's rules as games write them, with no mark on any class: enums, `switch`, tuples,
// nullables, structs with methods of their own, `out`, values left out or given by name,
// properties, patterns. Every method here is tried by the walk (`--auto`), and `Plan.Check`
// is one number of everything: the module's is held to .NET's (`RunRules.cs`, `rules.mjs`).
using System;

namespace Rules
{
    public enum Way { North, East, South, West }

    public enum Kind { None, Boat, Rock }

    public struct Spot
    {
        public Kind Kind;
        public Way Way;
        public int Tint;
    }

    public struct Board
    {
        public int W, H;
        public double Size, Left, Low;

        public double MidX(int x) => Left + (x + 0.5) * Size;
        public double MidY(int y) => Low + (y + 0.5) * Size;
        public double Area => W * Size * (H * Size);

        public bool SpotAt(double fx, double fy, out int x, out int y)
        {
            x = (int)Math.Floor((fx - Left) / Size);
            y = (int)Math.Floor((fy - Low) / Size);
            return x >= 0 && y >= 0 && x < W && y < H;
        }
    }

    public static class Plan
    {
        public const int Tints = 4;
        public const double Top = 230, Bottom = 300;

        public static (int dx, int dy) Stride(Way way) => way switch
        {
            Way.North => (0, 1),
            Way.East => (1, 0),
            Way.South => (0, -1),
            _ => (-1, 0),
        };

        public static double Turn(Way way) => way switch { Way.North => 0, Way.East => -90, Way.South => 180, _ => 90 };

        public static bool Hard(int level) => level >= 8 && level % 7 == 0;

        public static int Wide(int level) => level switch { <= 2 => 3, <= 5 => 4, <= 12 => 5, > 60 and < 70 => 9, _ => 8 };

        public static float Fill(int level, int wide = 5, float cap = 0.75f)
        {
            float fill = 0.58f + level * 0.003f;
            if (Hard(level)) fill += 0.08f;
            else if (level > 8 && level % 7 == 1) fill -= 0.08f;
            return Math.Min(cap, fill) + Math.Max(0, wide - 5) * 0.01f;
        }

        public static int Boats(int level)
            => Math.Max(2, (int)Math.Round(Wide(level) * (Wide(level) + 2) * Fill(level, cap: 0.7f, wide: Wide(level))) - Math.Min(1 + level / 25, 5));

        public static Board Fit(int w, int h, double frameW, double frameH)
        {
            double side = frameW * 0.06;
            double areaW = frameW - side * 2, low = Bottom, high = frameH - Top, areaH = high - low;
            const double rim = 1.1;
            double size = Math.Min(Math.Min(areaW / (w + rim), areaH / (h + rim)), areaW / 5.2);
            return new Board { W = w, H = h, Size = size, Left = frameW / 2 - size * w / 2, Low = (low + high) / 2 - size * h / 2 };
        }

        public static (double px, double py) Pointer(double fx, double fy, double frameW, double frameH)
            => (fx / frameW * 2 - 1, fy / frameH * 2 - 1);

        /// The spot `reach` steps on, or none when that is off a board of ten by ten.
        public static (int x, int y)? Ahead(int x, int y, Way way, int reach = 1)
        {
            var (dx, dy) = Stride(way);
            int nx = x + dx * reach, ny = y + dy * reach;
            if (nx < 0 || ny < 0 || nx > 9 || ny > 9) return null;
            return (nx, ny);
        }

        public static Spot Made(int seed)
        {
            uint u = unchecked((uint)seed * 2654435761u);
            var kind = (Kind)(int)(u % 3);
            return new Spot { Kind = kind, Way = (Way)(int)((u >> 8) & 3), Tint = kind == Kind.Boat ? (byte)(u >> 16) % Tints : 0 };
        }

        static int Mix(int h, int v)
        {
            unchecked { return (h ^ v) * 16777619; }
        }

        static int Mix(int h, double v) => Mix(Mix(h, (int)Math.Floor(v)), (int)((v - Math.Truncate(v)) * 1000000.0));

        // A `long` and a `ulong`: 64 bits that wrap, shifted by the low six bits of the count.
        static ulong Next(ulong x)
        {
            x += 0x9E3779B97F4A7C15UL;
            x = (x ^ (x >> 30)) * 0xBF58476D1CE4E5B9UL;
            x = (x ^ (x >> 27)) * 0x94D049BB133111EBUL;
            return x ^ (x >> 31);
        }

        public static int Long(int seed)
        {
            ulong x = Next((ulong)seed);
            long s = (long)x;
            long q = s / (seed * 3L + 7), r = s % ((uint)seed + 5u);
            int count = seed + 70;
            s = (s << count) ^ (s >> (count & 7)) ^ (long)(x >>> 3) ^ ~q ^ -r;
            s++;
            s <<= 1;
            double d = (double)s * 1.5 + (double)x;
            long back = (long)d + (long)(seed * 1e17f);
            ulong up = (ulong)(d * 0.25) + (ulong)(float)(double)x + x / 3UL + x % 1000UL;
            int h = Mix(Mix(unchecked((int)2166136261), (int)s), (int)(s >> 32));
            h = Mix(Mix(h, (int)back), (int)(back >> 32));
            h = Mix(Mix(h, (int)up), (int)(up >> 32));
            h = Mix(h, (s < q ? 1 : 0) + (x < up ? 2 : 0) + (x >= (ulong)s ? 4 : 0) + (q == r ? 8 : 0));
            return Mix(h, (uint)x > 7u ? (int)(uint)(x >> 33) : seed);
        }

        public static int Check(int seed)
        {
            int h = unchecked((int)2166136261);
            for (int level = seed; level < seed + 40; level++)
            {
                h = Mix(h, Wide(level));
                h = Mix(h, Boats(level));
                h = Mix(h, Hard(level) ? 1 : 0);
                h = Mix(h, Long(level));
                h = Mix(h, (double)Fill(level));
                h = Mix(h, (double)Fill(level, 7));
                Board frame = Fit(Wide(level), Wide(level) + 2, 1170 + seed % 13, 2532 - level);
                h = Mix(h, frame.Size);
                h = Mix(h, frame.MidX(level % 3) - frame.MidY(seed % 4));
                h = Mix(h, frame.Area);
                if (frame.SpotAt(400.5 + level * 3, 900.25 - seed, out int sx, out int sy)) h = Mix(h, sx * 16 + sy);
                else h = Mix(h, -1);
                bool inside = frame.SpotAt(-seed, level, out _, out int only);
                h = Mix(h, inside ? only : ~only);
                var (px, py) = Pointer(frame.MidX(1), frame.MidY(2), 1170, 2532);
                h = Mix(h, px * 1000);
                h = Mix(h, py * 1000);
                Spot spot = Made(seed * 31 + level);
                h = Mix(h, (int)spot.Kind * 64 + (int)spot.Way * 8 + spot.Tint);
                h = Mix(h, Turn(spot.Way));
                var ahead = Ahead(level % 10, seed % 10, spot.Way, 1 + level % 3);
                if (ahead is { } a) h = Mix(h, a.x * 10 + a.y);
                if (ahead is not { } b) h = Mix(h, 77);
                else h = Mix(h, b.y);
                h = Mix(h, ahead == null ? 5 : ahead.Value.x);
                (int x, int y) or = ahead ?? (level, seed);
                h = Mix(h, or.x - or.y);
                int steps = 0;
                (int x, int y)? walk = (level % 10, seed % 10);
                while (walk != null && steps < 20)
                {
                    walk = Ahead(walk.Value.x, walk.Value.y, (Way)((int)spot.Way + steps & 3));
                    steps++;
                }
                h = Mix(h, steps);
            }
            return h;
        }
    }
}
