// Fusion's: operators a script writes for its own structs (docs/fusion-native.md,
// "Operators a script writes"), in the shapes a 3D kart racer's vectors and rotations use
// them: `a - b`, `v * f`, `f * v`, `-v`, `q * v`, `a == b`, `v += w`, chained and inside
// calls, with sides whose working out changes what the other reads; and a `V?` compared with
// none, which calls no operator (an open world's `g == null` of what the ground gave).
using Coldwave;

#pragma warning disable CS0660, CS0661 // `==` of its own, and no `Equals(object)`, which Fusion has not

[FusionCompile]
public struct V
{
    public float x, y, z;
    public V(float x, float y, float z) { this.x = x; this.y = y; this.z = z; }
    public static V operator +(V a, V b) => new V(a.x + b.x, a.y + b.y, a.z + b.z);
    public static V operator -(V a, V b) => new V(a.x - b.x, a.y - b.y, a.z - b.z);
    public static V operator -(V a) => new V(-a.x, -a.y, -a.z);
    public static V operator *(V a, float d) => new V(a.x * d, a.y * d, a.z * d);
    public static V operator *(float d, V a) => new V(a.x * d, a.y * d, a.z * d);
    public static V operator /(V a, float d) => new V(a.x / d, a.y / d, a.z / d);
    public static bool operator ==(V a, V b) => a.x == b.x && a.y == b.y && a.z == b.z;
    public static bool operator !=(V a, V b) => !(a == b);
}

[FusionCompile]
public struct Q
{
    public float w, z;
    public Q(float w, float z) { this.w = w; this.z = z; }
    // A turn about the z axis, as a rotation's product with a vector is.
    public static V operator *(Q q, V v) => new V(q.w * v.x - q.z * v.y, q.z * v.x + q.w * v.y, v.z);
    public static Q operator *(Q a, Q b) => new Q(a.w * b.w - a.z * b.z, a.w * b.z + a.z * b.w);
}

[FusionCompile]
public static class Operators
{
    static V at = new V(1, 2, 3);
    static int asked;

    static V Next() { asked++; at = at * 0.5f + new V(asked, 0, 1); return at; }

    static float Len(V v) => v.x * v.x + v.y * v.y + v.z * v.z;

    public static void Step(float dt, MoteColumns mote)
    {
        int n = (int)mote.Seen[0];
        mote.Seen[0] = n + 1;
        var up = new V(0, 1, 0);
        V d = at - Next();
        V e = 2f * d + up * (n % 3) - -up / 4f;
        var q = new Q(0.8f, 0.6f) * new Q(0.6f, 0.8f);
        V turned = q * e;
        at += turned * 0.01f;
        bool same = turned == q * e, moved = d != e;
        V? found = null;
        if (n % 3 != 1) found = turned;
        bool none = found == null, some = found != null;
        World.Set(World.Find("board"), "Text", "text", $"{n}: {d.x:F3} {e.y:F3} {turned.x:F3} {at.z:F3} {Len(e):F3} {same} {moved} {asked} {none} {some} {(found == null ? 0f : found.Value.y):F3}");
        for (int row = 1; row < mote.Rows; row++) mote.Seen[row] = Len(at - new V(row, 0, 0));
    }
}
