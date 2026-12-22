// The eleven kernels of Coldwave's benches/fusion, ported to Unity's public containers:
// the same arithmetic in the same order as the C#, on the same rows. Each is a static
// method so that one body serves every route: a Burst job in each float mode, and plain
// managed code (IL2CPP). Clean room: Unity's public API only.
using System.Runtime.CompilerServices;
using Unity.Collections;
using Unity.Mathematics;

public struct Bag
{
    public NativeArray<int> Items;
    public int Count;
}

public static class K
{
    const MethodImplOptions Inline = MethodImplOptions.AggressiveInlining;

    [MethodImpl(Inline)]
    public static void Empty(NativeArray<int> State) { }

    [MethodImpl(Inline)]
    public static void Integrate(NativeArray<float> X, NativeArray<float> Y, NativeArray<float> Vx, NativeArray<float> Vy, float dt)
    {
        for (int i = 0; i < X.Length; i++)
        {
            X[i] += Vx[i] * dt;
            Y[i] += Vy[i] * dt;
        }
    }

    [MethodImpl(Inline)]
    static float Clamp(float v, float lo, float hi) { return v < lo ? lo : v > hi ? hi : v; }

    [MethodImpl(Inline)]
    public static void Bounds(NativeArray<float> X, NativeArray<float> Y, NativeArray<float> Vx, NativeArray<float> Vy)
    {
        for (int i = 0; i < X.Length; i++)
        {
            float x = X[i], y = Y[i], vx = Vx[i], vy = Vy[i];
            Vx[i] = x < 0f ? math.abs(vx) : x > 320f ? -math.abs(vx) : vx;
            Vy[i] = y < 0f ? math.abs(vy) : y > 240f ? -math.abs(vy) : vy;
            X[i] = Clamp(x, 0f, 320f);
            Y[i] = Clamp(y, 0f, 240f);
        }
    }

    [MethodImpl(Inline)]
    public static void Branchy(NativeArray<float> X, NativeArray<float> Heat, NativeArray<int> Hp, float dt)
    {
        double step = dt;
        for (int i = 0; i < X.Length; i++)
        {
            double heat = Heat[i] + 0.75 * step;
            int hp = Hp[i];
            if (heat > 1.0)
            {
                heat -= 1.0;
                hp -= 1;
            }
            if (hp <= 0)
            {
                hp = 100;
                heat = heat * 0.5;
            }
            else if (X[i] > 160f)
            {
                heat += 0.01;
            }
            Heat[i] = (float)heat;
            Hp[i] = hp;
        }
    }

    [MethodImpl(Inline)]
    public static void Nested(NativeArray<float> X, NativeArray<float> Y, NativeArray<int> Cell)
    {
        int some = X.Length < 768 ? X.Length : 768;
        for (int i = 0; i < some; i++)
        {
            float x = X[i], y = Y[i];
            int near = 0;
            for (int j = 0; j < some; j++)
            {
                float dx = X[j] - x, dy = Y[j] - y;
                if (dx * dx + dy * dy < 400f) near++;
            }
            Cell[i] = near;
        }
    }

    // table.cs uses Dictionary<int, int>, which Burst does not accept: NativeHashMap, made
    // anew every step from the step's temporary allocator, is the nearest public container.
    [MethodImpl(Inline)]
    public static void Table(NativeArray<float> X, NativeArray<float> Y, NativeArray<int> Crowd)
    {
        var squares = new NativeHashMap<int, int>(1, Allocator.Temp);
        int some = X.Length < 20000 ? X.Length : 20000;
        for (int i = 0; i < some; i++)
        {
            int key = (int)(X[i] * 0.125f) * 64 + (int)(Y[i] * 0.125f);
            squares.TryGetValue(key, out int had);
            squares[key] = had + 1;
        }
        int most = 0;
        for (int i = 0; i < some; i++)
        {
            int key = (int)(X[i] * 0.125f) * 64 + (int)(Y[i] * 0.125f);
            int here = squares[key];
            if (here > most) most = here;
        }
        Crowd[0] = most;
        squares.Dispose();
    }

    // text.cs builds a string with a StringBuilder, which Burst does not accept. The text
    // is built in a container of UTF-8 bytes instead (NativeText, which grows as a
    // StringBuilder does, or a FixedString of 4,096 bytes on the stack), and hashed by
    // byte: every character here is ASCII, so the bytes are the characters.
    [MethodImpl(Inline)]
    public static void Lines<T>(ref T line, NativeArray<int> Hp, NativeArray<int> Written)
        where T : unmanaged, INativeList<byte>, IUTF8Bytes
    {
        int some = Hp.Length < 64 ? Hp.Length : 64;
        FixedString32Bytes row = "row ", hp = ": hp ", hundred = "100";
        int mark = 17;
        for (int i = 0; i < some; i++)
        {
            line.Append(row);
            line.Append(i);
            line.Append(hp);
            line.Append(Hp[i]);
            line.Append('/');
            line.Append(hundred);
            line.Append('\n');
        }
        int length = line.Length;
        for (int i = 0; i < length; i++) mark = mark * 31 + line[i];
        Written[0] = length;
        Written[1] = mark;
    }

    [MethodImpl(Inline)]
    public static void TextGrowing(NativeArray<int> Hp, NativeArray<int> Written)
    {
        var line = new NativeText(Allocator.Temp);
        Lines(ref line, Hp, Written);
        line.Dispose();
    }

    [MethodImpl(Inline)]
    public static void TextFixed(NativeArray<int> Hp, NativeArray<int> Written)
    {
        var line = new FixedString4096Bytes();
        Lines(ref line, Hp, Written);
    }

    [MethodImpl(Inline)]
    public static void Maths(NativeArray<float> X, NativeArray<float> Heat, NativeArray<double> Swing)
    {
        int some = X.Length < 20000 ? X.Length : 20000;
        double sum = 0.0;
        for (int i = 0; i < some; i++)
        {
            double a = X[i] * 0.01;
            double s = math.sin(a), c = math.cos(a);
            sum += math.sqrt(s * s + c * c * (double)Heat[i]);
        }
        Swing[0] = sum;
    }

    [MethodImpl(Inline)]
    static void FillInlined(ref Bag bag, int value)
    {
        for (int i = 0; i < bag.Count; i++) bag.Items[i] = value;
    }

    [MethodImpl(MethodImplOptions.NoInlining)]
    static void FillKept(ref Bag bag, int value)
    {
        for (int i = 0; i < bag.Count; i++) bag.Items[i] = value;
    }

    // fill.cs: sixteen fills of one array a step. As written, fifteen of them are dead (the
    // next fill overwrites them), and a compiler that sees all sixteen may drop them.
    [MethodImpl(Inline)]
    public static void Fill(ref Bag bag, NativeArray<int> Filled)
    {
        int turn = Filled[0] + 1;
        Filled[0] = turn;
        for (int round = 0; round < 16; round++) FillInlined(ref bag, turn + round);
        Filled[1] = bag.Items[turn & 32767];
    }

    // The same, with each fill a call the compiler may not fold in: what the C ceiling's
    // barrier between fills asks of clang.
    [MethodImpl(Inline)]
    public static void FillKeep(ref Bag bag, NativeArray<int> Filled)
    {
        int turn = Filled[0] + 1;
        Filled[0] = turn;
        for (int round = 0; round < 16; round++) FillKept(ref bag, turn + round);
        Filled[1] = bag.Items[turn & 32767];
    }

    [MethodImpl(Inline)]
    static void Add(NativeArray<float> to, NativeArray<float> a, NativeArray<float> b)
    {
        for (int i = 0; i < to.Length; i++) to[i] = a[i] + b[i];
    }

    [MethodImpl(Inline)]
    static void Scale(NativeList<float> list, float by)
    {
        for (int i = 0; i < list.Length; i++) list[i] = list[i] * by;
    }

    [MethodImpl(Inline)]
    public static void Arrays(NativeArray<float> left, NativeArray<float> right, NativeArray<float> sum, NativeList<float> scaled, NativeArray<float> Added, float dt)
    {
        if (scaled.Length == 0)
            for (int i = 0; i < 8192; i++) scaled.Add(1f + i * 0.001f);
        for (int i = 0; i < left.Length; i++)
        {
            left[i] = i * 0.5f + dt;
            right[i] = 100f - i * 0.25f;
        }
        for (int round = 0; round < 4; round++)
        {
            Add(sum, left, right);
            Add(left, sum, right);
            Scale(scaled, round % 2 == 0 ? 1.5f : 1f / 1.5f);
        }
        Added[0] = sum[777] + left[4096] + scaled[100];
    }

    // vectors.cs: bounds.cs by hand, four rows a turn. Vector128<float> is float4 here (the
    // public type Burst maps to one register), a comparison a bool4, ConditionalSelect
    // math.select. The columns are read four floats at a time through Reinterpret, which
    // asks that the rows be a multiple of four (100,000 is); the rest go one at a time.
    [MethodImpl(Inline)]
    public static void Vectors(NativeArray<float> X, NativeArray<float> Y, NativeArray<float> Vx, NativeArray<float> Vy)
    {
        var zero = new float4(0f);
        float4 wide = new float4(320f), high = new float4(240f);
        int fours = X.Length / 4;
        var X4 = X.GetSubArray(0, fours * 4).Reinterpret<float4>(4);
        var Y4 = Y.GetSubArray(0, fours * 4).Reinterpret<float4>(4);
        var Vx4 = Vx.GetSubArray(0, fours * 4).Reinterpret<float4>(4);
        var Vy4 = Vy.GetSubArray(0, fours * 4).Reinterpret<float4>(4);
        for (int t = 0; t < fours; t++)
        {
            float4 x = X4[t], y = Y4[t], vx = Vx4[t], vy = Vy4[t];
            bool4 left = x < zero, right = x > wide, low = y < zero, top = y > high;
            Vx4[t] = math.select(math.select(vx, -math.abs(vx), right), math.abs(vx), left);
            Vy4[t] = math.select(math.select(vy, -math.abs(vy), top), math.abs(vy), low);
            X4[t] = math.select(math.select(x, wide, right), zero, left);
            Y4[t] = math.select(math.select(y, high, top), zero, low);
        }
        for (int j = fours * 4; j < X.Length; j++)
        {
            float x = X[j], y = Y[j], vx = Vx[j], vy = Vy[j];
            Vx[j] = x < 0f ? math.abs(vx) : x > 320f ? -math.abs(vx) : vx;
            Vy[j] = y < 0f ? math.abs(vy) : y > 240f ? -math.abs(vy) : vy;
            X[j] = Clamp(x, 0f, 320f);
            Y[j] = Clamp(y, 0f, 240f);
        }
    }

    // sums.cs: four lanes by hand, lane k adding rows 4t + k, then (0 + 1) + (2 + 3).
    [MethodImpl(Inline)]
    public static void Sums(NativeArray<float> X, NativeArray<float> Vx, NativeArray<float> Total, float dt)
    {
        var sum = new float4(0f);
        int fours = X.Length / 4;
        var X4 = X.GetSubArray(0, fours * 4).Reinterpret<float4>(4);
        var Vx4 = Vx.GetSubArray(0, fours * 4).Reinterpret<float4>(4);
        for (int t = 0; t < fours; t++) sum += X4[t] * Vx4[t];
        float total = (sum.x + sum.y) + (sum.z + sum.w);
        for (int j = fours * 4; j < X.Length; j++) total += X[j] * Vx[j];
        Total[0] = total * dt;
    }
}
