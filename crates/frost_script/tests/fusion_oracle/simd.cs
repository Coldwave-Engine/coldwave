// .NET's own vectors written by hand (`Vector128<float>`, `<int>`, `<uint>`, `Vector4`):
// each operation one vector instruction of the module, the same bits as .NET's on every
// route. Four rows a turn are read into vectors, worked on and written back; the rows a
// four does not cover are left as they were.
using System.Numerics;
using System.Runtime.Intrinsics;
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

// A struct that holds a vector, given to a method and given back.
public struct Spring
{
    public Vector128<float> Rest;
    public float Stiff;
}

[FusionCompile]
public static class Simd
{
    static Vector128<float> Four(BodyColumns body, int i) => Vector128.Create(body.X[i], body.X[i + 1], body.X[i + 2], body.X[i + 3]);
    static Vector128<float> FourV(BodyColumns body, int i) => Vector128.Create(body.Vx[i], body.Vx[i + 1], body.Vx[i + 2], body.Vx[i + 3]);

    static void Put(BodyColumns body, int i, Vector128<float> x, Vector128<float> v)
    {
        body.X[i] = x.GetElement(0);
        body.X[i + 1] = x.GetElement(1);
        body.X[i + 2] = x.GetElement(2);
        body.X[i + 3] = x[3];
        body.Vx[i] = v.ToScalar();
        body.Vx[i + 1] = v.GetElement(1);
        body.Vx[i + 2] = v.GetElement(2);
        body.Vx[i + 3] = v.GetElement(3);
    }

    // Arithmetic, the lesser and the greater, roots and rounding, of floats.
    public static void Floats(float dt, ref Game game, BodyColumns body)
    {
        var step = Vector128.Create(dt);
        var half = Vector128.Create(0.5f);
        for (int i = 0; i + 4 <= body.Rows; i += 4)
        {
            Vector128<float> x = Four(body, i), v = FourV(body, i);
            x += v * step;
            v = Vector128.Min(Vector128.Max(v, -Vector128<float>.One * 300f), Vector128.Create(300f, 200f, 100f, 50f));
            var r = Vector128.Sqrt(Vector128.Abs(x)) + Vector128.Floor(v) - Vector128.Ceiling(x * half) + Vector128.Round(v / 3f) - Vector128.Truncate(x / v);
            Put(body, i, x - r * 0.25f, Vector128.Negate(v) * 2f / step);
            game.Last = r.GetElement(1);
        }
    }

    // Whole numbers: conversions that stop at the ends, shifts, bits, products, sums.
    public static void Ints(float dt, ref Game game, BodyColumns body)
    {
        var mixer = Vector128.Create(0x9E3779B9u);
        for (int i = 0; i + 4 <= body.Rows; i += 4)
        {
            Vector128<float> x = Four(body, i), v = FourV(body, i);
            Vector128<int> n = Vector128.ConvertToInt32(x * 1000f);
            Vector128<uint> u = Vector128.ConvertToUInt32(v * 16f);
            Vector128<uint> bits = Vector128.ConvertToUInt32(x * 7f) ^ (u * mixer) ^ (n.AsUInt32() >> 3);
            n = Vector128.ShiftLeft(n, 5) - Vector128.ShiftRightArithmetic(n, 2) + (n >>> 7) + Vector128.Abs(n) - Vector128.Min(n, Vector128.Create(7, -7, 1000, -1000));
            u = Vector128.Max(u, bits & Vector128.Create(0xFFFFu)) | (u << 2);
            game.Bits += Vector128.Sum(bits) ^ Vector128.Sum(u);
            game.Turns += Vector128.Sum(n * Vector128.Create(3, 5, 7, 11));
            Put(body, i, Vector128.ConvertToSingle(n) * 0.001f, Vector128.ConvertToSingle(u) + Vector128.ConvertToSingle(Vector128.ShiftRightLogical(bits, 9)));
        }
    }

    // Comparisons give a lane of every bit set where they hold; picks, bits and `==`.
    public static void Masks(float dt, ref Game game, BodyColumns body)
    {
        for (int i = 0; i + 4 <= body.Rows; i += 4)
        {
            Vector128<float> x = Four(body, i), v = FourV(body, i);
            var far = Vector128.GreaterThan(x, Vector128.Create(320f)) | Vector128.LessThan(x, Vector128<float>.Zero);
            var slow = Vector128.LessThanOrEqual(Vector128.Abs(v), Vector128.Create(1f)) & ~Vector128.Equals(v, Vector128<float>.Zero);
            x = Vector128.ConditionalSelect(far, Vector128.Create(640f) - x, x);
            v = Vector128.ConditionalSelect(slow, Vector128<float>.Zero, Vector128.AndNot(v, Vector128.GreaterThanOrEqual(v, Vector128.Create(1e30f))));
            if (x == v) game.Turns += 1;
            if (x != Vector128<float>.Zero) game.Turns += 2;
            if (Vector128.EqualsAll(far, Vector128<float>.AllBitsSet)) game.Odd = !game.Odd;
            var ones = Vector128.ConditionalSelect(far, Vector128<float>.One, Vector128<float>.Zero) + (Vector128.OnesComplement(slow) & Vector128<float>.One);
            game.Bits += Vector128.Sum(Vector128.ConvertToUInt32(ones));
            Put(body, i, x, v.WithElement(2, (float)game.Bits));
        }
    }

    // `Vector4`: made, its lanes read, its operators and methods; a vector kept in a struct
    // and handed to a method.
    public static void Fours(float dt, ref Game game, BodyColumns body)
    {
        var spring = new Spring { Rest = Vector128.Create(100f, 200f, 300f, 400f), Stiff = dt };
        for (int i = 0; i + 4 <= body.Rows; i += 4)
        {
            var x = new Vector4(body.X[i], body.X[i + 1], body.X[i + 2], body.X[i + 3]);
            var v = new Vector4(body.Vx[i], body.Vx[i + 1], body.Vx[i + 2], body.Vx[i + 3]);
            v += (Pull(spring, x.AsVector128()).AsVector4() - v * 0.1f) * dt;
            x = Vector4.Max(Vector4.Min(x + v, new Vector4(640f)), Vector4.Zero) + Vector4.UnitY - Vector4.SquareRoot(Vector4.Abs(v)) / 8f;
            body.X[i] = x.X;
            body.X[i + 1] = x.Y;
            body.X[i + 2] = x.Z;
            body.X[i + 3] = x.W;
            body.Vx[i] = v.X;
            body.Vx[i + 1] = v.Y;
            body.Vx[i + 2] = v.Z;
            body.Vx[i + 3] = -v.W;
            game.Travelled += v.X + v.W;
        }
    }

    // Four rows read and written at once from columns; the last turns read past the end,
    // and the step stops there as .NET's throws. Arrays and spans: `simdheap.cs`.
    public static void Spans(float dt, ref Game game, BodyColumns body)
    {
        for (int i = 0; i + 4 <= body.Rows; i += 4)
        {
            var x = Vector128.Create(body.X.Slice(i));
            var v = Vector128.Create(body.Vx[i..]);
            (x + v * dt).CopyTo(body.X.Slice(i));
            Vector128.Min(v, x).CopyTo(body.Vx.Slice(i));
        }
        for (int i = 1; i < body.Rows; i += 3)
        {
            var a = Vector128.Create(body.X.Slice(i));
            game.Travelled += (a - Vector128.Create(body.Vx.Slice(i - 1))).GetElement(1);
            (a * 0.5f).CopyTo(body.Vx.Slice(i));
        }
    }

    // A float sum in four lanes, in the order the code says: lane k adds rows 4t + k, then
    // (0 + 1) + (2 + 3), then the rows a four does not cover. The C# page shows a game
    // maker these lines (the benchmark game's `sums.cs`), held to it by `simd.rs`.
    public static void Sums(float dt, ref Game game, BodyColumns body)
    {
        var sum = Vector128<float>.Zero;
        int i = 0;
        for (; i + 4 <= body.Rows; i += 4) sum += Vector128.Create(body.X.Slice(i)) * Vector128.Create(body.Vx.Slice(i));
        float total = (sum[0] + sum[1]) + (sum[2] + sum[3]);
        for (int j = i; j < body.Rows; j++) total += body.X[j] * body.Vx[j];
        game.Last = total * dt;
    }

    static Vector128<float> Pull(Spring spring, Vector128<float> at) => (spring.Rest - at) * spring.Stiff;
}
