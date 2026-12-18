// Every member of the kit for code from another engine (`dotnet/kit/`), held to a value
// worked out by hand or to .NET's own `System.Numerics` where its convention is the same.
// A test's own script (`tests/csharp_kit.rs`), never shipped: it counts what it checked
// and keeps the number of the first check that failed, with what it got.
using System;
using Coldwave;
using Coldwave.Kit;
using N = System.Numerics;
using Chance = Coldwave.Kit.Random;

[State]
public struct Game
{
    public int Checks, Failed, First;
    public double Got, Want;
    public float Drawn;
    public Vector3 Place;
    public Sequence Intro;
    public Clock Clock;
    public Color Tint;
}

public static class Checks
{
    static void Fail(ref Game g, int id, double got, double want)
    {
        if (g.Failed++ == 0) (g.First, g.Got, g.Want) = (id, got, want);
    }
    static void Near(ref Game g, int id, float got, float want, float within = 1e-5f)
    {
        g.Checks++;
        if (!(MathF.Abs(got - want) <= within)) Fail(ref g, id, got, want);
    }
    static void Same(ref Game g, int id, float got, float want)
    {
        g.Checks++;
        if (BitConverter.SingleToInt32Bits(got) != BitConverter.SingleToInt32Bits(want)) Fail(ref g, id, got, want);
    }
    static void True(ref Game g, int id, bool held)
    {
        g.Checks++;
        if (!held) Fail(ref g, id, 0, 1);
    }
    static void Near(ref Game g, int id, Vector3 got, N.Vector3 want, float within = 1e-5f)
    {
        Near(ref g, id, got.x, want.X, within); Near(ref g, id, got.y, want.Y, within); Near(ref g, id, got.z, want.Z, within);
    }
    static void Near(ref Game g, int id, Vector3 got, Vector3 want, float within = 1e-5f) => Near(ref g, id, got, new N.Vector3(want.x, want.y, want.z), within);
    static void Near(ref Game g, int id, Vector2 got, N.Vector2 want, float within = 1e-5f)
    {
        Near(ref g, id, got.x, want.X, within); Near(ref g, id, got.y, want.Y, within);
    }
    static void Near(ref Game g, int id, Vector4 got, N.Vector4 want, float within = 1e-5f)
    {
        Near(ref g, id, got.x, want.X, within); Near(ref g, id, got.y, want.Y, within); Near(ref g, id, got.z, want.Z, within); Near(ref g, id, got.w, want.W, within);
    }
    // The same turn: a quaternion and its negative are one.
    static void Turn(ref Game g, int id, Quaternion got, N.Quaternion want, float within = 1e-5f)
    {
        float side = got.x * want.X + got.y * want.Y + got.z * want.Z + got.w * want.W < 0f ? -1f : 1f;
        Near(ref g, id, got.x, want.X * side, within); Near(ref g, id, got.y, want.Y * side, within);
        Near(ref g, id, got.z, want.Z * side, within); Near(ref g, id, got.w, want.W * side, within);
    }
    static void Bits(ref Game g, int id, Quaternion got, (double X, double Y, double Z, double W) want)
    {
        Same(ref g, id, got.x, (float)want.X); Same(ref g, id, got.y, (float)want.Y); Same(ref g, id, got.z, (float)want.Z); Same(ref g, id, got.w, (float)want.W);
    }
    static void Colour(ref Game g, int id, Color got, float r, float gr, float b, float a, float within = 1e-5f)
    {
        Near(ref g, id, got.r, r, within); Near(ref g, id, got.g, gr, within); Near(ref g, id, got.b, b, within); Near(ref g, id, got.a, a, within);
    }
    static N.Vector3 S(Vector3 v) => new N.Vector3(v.x, v.y, v.z);
    static N.Quaternion S(Quaternion q) => new N.Quaternion(q.x, q.y, q.z, q.w);

    static void Floats(ref Game g)
    {
        Same(ref g, 100, Mathf.PI, 3.14159274f); Same(ref g, 101, Mathf.Deg2Rad, 0.0174532924f); Same(ref g, 102, Mathf.Rad2Deg, 57.29578f);
        True(ref g, 103, float.IsPositiveInfinity(Mathf.Infinity) && float.IsNegativeInfinity(Mathf.NegativeInfinity) && Mathf.Epsilon > 0f && Mathf.Epsilon / 2f == 0f);
        Same(ref g, 110, Mathf.Sin(0f), 0f); Same(ref g, 111, Mathf.Sin(Mathf.PI / 2f), 1f); Same(ref g, 112, Mathf.Cos(0f), 1f);
        Near(ref g, 113, Mathf.Tan(Mathf.PI / 4f), 1f); Near(ref g, 114, Mathf.Asin(1f), 1.5707964f); Same(ref g, 115, Mathf.Acos(1f), 0f);
        Near(ref g, 116, Mathf.Atan(1f), 0.7853982f); Near(ref g, 117, Mathf.Atan2(1f, 1f), 0.7853982f); Near(ref g, 118, Mathf.Atan2(1f, -1f), 2.3561945f);
        Near(ref g, 119, Mathf.Sin(1f), 0.84147098f, 1e-7f); Near(ref g, 119, Mathf.Cos(1f), 0.54030231f, 1e-7f);
        Same(ref g, 120, Mathf.Sqrt(9f), 3f); Same(ref g, 121, Mathf.Pow(2f, 10f), 1024f); Near(ref g, 122, Mathf.Pow(2f, 0.5f), 1.41421356f, 1e-7f);
        Same(ref g, 123, Mathf.Exp(0f), 1f); Near(ref g, 124, Mathf.Exp(1f), 2.7182817f, 1e-6f); Same(ref g, 125, Mathf.Log(1f), 0f);
        Near(ref g, 126, Mathf.Log(8f, 2f), 3f); Near(ref g, 127, Mathf.Log10(1000f), 3f); Near(ref g, 128, Mathf.Log(10f), 2.3025851f, 1e-6f);
        Same(ref g, 130, Mathf.Abs(-2.5f), 2.5f); True(ref g, 131, Mathf.Abs(-3) == 3 && Mathf.Abs(4) == 4);
        Same(ref g, 132, Mathf.Sign(0f), 1f); Same(ref g, 133, Mathf.Sign(-0.1f), -1f); Same(ref g, 134, Mathf.Sign(5f), 1f);
        Same(ref g, 140, Mathf.Min(1f, 2f), 1f); Same(ref g, 141, Mathf.Min(3f, 1f, 2f), 1f); Same(ref g, 142, Mathf.Max(1f, 2f), 2f); Same(ref g, 143, Mathf.Max(3f, 1f, 5f), 5f);
        True(ref g, 144, Mathf.Min(4, 7) == 4 && Mathf.Max(4, 7) == 7 && Mathf.Min(4, 7, 2) == 2 && Mathf.Max(4, 7, 9) == 9);
        Same(ref g, 145, Mathf.Clamp(5f, 0f, 3f), 3f); Same(ref g, 146, Mathf.Clamp(-1f, 0f, 3f), 0f); Same(ref g, 147, Mathf.Clamp(2f, 0f, 3f), 2f);
        True(ref g, 148, Mathf.Clamp(9, 0, 3) == 3 && Mathf.Clamp(-9, 0, 3) == 0 && Mathf.Clamp(1, 0, 3) == 1);
        Same(ref g, 149, Mathf.Clamp01(1.5f), 1f); Same(ref g, 149, Mathf.Clamp01(-0.5f), 0f); Same(ref g, 149, Mathf.Clamp01(0.25f), 0.25f);
        Same(ref g, 150, Mathf.Floor(-1.5f), -2f); Same(ref g, 151, Mathf.Ceil(-1.5f), -1f); Same(ref g, 152, Mathf.Round(2.5f), 2f); Same(ref g, 153, Mathf.Round(3.5f), 4f);
        True(ref g, 154, Mathf.FloorToInt(-0.5f) == -1 && Mathf.CeilToInt(0.2f) == 1 && Mathf.RoundToInt(2.5f) == 2 && Mathf.RoundToInt(-2.5f) == -2 && Mathf.RoundToInt(2.6f) == 3);
        Same(ref g, 160, Mathf.Lerp(10f, 20f, 0.25f), 12.5f); Same(ref g, 161, Mathf.Lerp(10f, 20f, 2f), 20f); Same(ref g, 162, Mathf.Lerp(10f, 20f, -1f), 10f);
        Same(ref g, 163, Mathf.LerpUnclamped(10f, 20f, 2f), 30f); Same(ref g, 164, Mathf.LerpUnclamped(10f, 20f, -1f), 0f);
        Same(ref g, 165, Mathf.InverseLerp(10f, 20f, 12.5f), 0.25f); Same(ref g, 166, Mathf.InverseLerp(5f, 5f, 5f), 0f); Same(ref g, 167, Mathf.InverseLerp(10f, 20f, 30f), 1f);
        Same(ref g, 168, Mathf.MoveTowards(0f, 10f, 3f), 3f); Same(ref g, 169, Mathf.MoveTowards(0f, 10f, 30f), 10f); Same(ref g, 169, Mathf.MoveTowards(0f, -10f, 3f), -3f);
        Same(ref g, 170, Mathf.SmoothStep(0f, 10f, 0.5f), 5f); Near(ref g, 171, Mathf.SmoothStep(0f, 10f, 0.25f), 1.5625f); Same(ref g, 172, Mathf.SmoothStep(0f, 10f, 2f), 10f);
        Same(ref g, 173, Mathf.Repeat(5.5f, 2f), 1.5f); Same(ref g, 174, Mathf.Repeat(-0.5f, 2f), 1.5f);
        Same(ref g, 175, Mathf.PingPong(3f, 2f), 1f); Same(ref g, 176, Mathf.PingPong(5f, 2f), 1f); Same(ref g, 177, Mathf.PingPong(1.5f, 2f), 1.5f);
        Same(ref g, 180, Mathf.DeltaAngle(350f, 10f), 20f); Same(ref g, 181, Mathf.DeltaAngle(10f, 350f), -20f); Same(ref g, 182, Mathf.DeltaAngle(0f, 180f), 180f);
        Same(ref g, 183, Mathf.LerpAngle(350f, 10f, 0.5f), 360f); Same(ref g, 184, Mathf.MoveTowardsAngle(350f, 10f, 5f), 355f); Same(ref g, 185, Mathf.MoveTowardsAngle(350f, 10f, 50f), 10f);
        True(ref g, 186, Mathf.Approximately(1f, 1.0000001f) && !Mathf.Approximately(1f, 1.001f));
        float speed = 0f, at = Mathf.SmoothDamp(0f, 10f, ref speed, 0.3f, Mathf.Infinity, 1f / 60f);
        Near(ref g, 187, at, 0.0559199f, 1e-5f); Near(ref g, 188, speed, 6.6293867f, 1e-3f);
        for (int i = 0; i < 300; i++)
        {
            float next = Mathf.SmoothDamp(at, 10f, ref speed, 0.3f, Mathf.Infinity, 1f / 60f);
            True(ref g, 189, next >= at && next <= 10f);
            at = next;
        }
        Near(ref g, 190, at, 10f, 1e-3f);
        Near(ref g, 191, Mathf.GammaToLinearSpace(0.5f), 0.21404114f, 1e-6f); Near(ref g, 192, Mathf.LinearToGammaSpace(0.21404114f), 0.5f, 1e-6f);
        Near(ref g, 193, Mathf.GammaToLinearSpace(0.04f), 0.0030959752f, 1e-8f); Near(ref g, 194, Mathf.LinearToGammaSpace(0.002f), 0.02584f, 1e-7f);
        True(ref g, 195, Mathf.IsPowerOfTwo(64) && !Mathf.IsPowerOfTwo(65) && !Mathf.IsPowerOfTwo(0));
        True(ref g, 196, Mathf.NextPowerOfTwo(65) == 128 && Mathf.NextPowerOfTwo(64) == 64 && Mathf.NextPowerOfTwo(0) == 1);
    }

    static void Threes(ref Game g)
    {
        Vector3 a = new Vector3(1f, 2f, 3f), b = new Vector3(-4f, 0.5f, 2f);
        N.Vector3 na = S(a), nb = S(b);
        Near(ref g, 200, Vector3.Dot(a, b), N.Vector3.Dot(na, nb)); Near(ref g, 201, Vector3.Cross(a, b), N.Vector3.Cross(na, nb));
        Near(ref g, 202, Vector3.Distance(a, b), N.Vector3.Distance(na, nb)); Near(ref g, 203, a.magnitude, na.Length()); Near(ref g, 204, a.sqrMagnitude, na.LengthSquared());
        Near(ref g, 205, a.normalized, N.Vector3.Normalize(na), 1e-6f); Near(ref g, 206, Vector3.Lerp(a, b, 0.3f), N.Vector3.Lerp(na, nb, 0.3f));
        Near(ref g, 207, Vector3.LerpUnclamped(a, b, 1.5f), N.Vector3.Lerp(na, nb, 1.5f)); Near(ref g, 208, Vector3.Lerp(a, b, 1.5f), nb);
        Near(ref g, 209, Vector3.Reflect(a, b.normalized), N.Vector3.Reflect(na, N.Vector3.Normalize(nb)));
        Near(ref g, 210, Vector3.Min(a, b), N.Vector3.Min(na, nb)); Near(ref g, 211, Vector3.Max(a, b), N.Vector3.Max(na, nb)); Near(ref g, 212, Vector3.Scale(a, b), na * nb);
        Near(ref g, 213, a + b, na + nb); Near(ref g, 214, a - b, na - nb); Near(ref g, 215, a * 2.5f, na * 2.5f); Near(ref g, 216, 2.5f * a, na * 2.5f);
        Near(ref g, 217, a / 4f, na / 4f); Near(ref g, 218, -a, -na);
        Near(ref g, 219, Vector3.Magnitude(a), na.Length()); Near(ref g, 219, Vector3.SqrMagnitude(a), 14f); Near(ref g, 219, Vector3.Normalize(a), a.normalized);
        // By hand.
        Same(ref g, 220, Vector3.Dot(a, b), 3f); Near(ref g, 221, Vector3.Cross(Vector3.right, Vector3.up), Vector3.forward, 0f);
        Near(ref g, 222, Vector3.Cross(a, b), new Vector3(2.5f, -14f, 8.5f), 0f); Same(ref g, 223, new Vector3(3f, 4f, 0f).magnitude, 5f);
        Near(ref g, 224, Vector3.Angle(Vector3.right, Vector3.up), 90f, 1e-4f); Near(ref g, 225, Vector3.Angle(a, a), 0f, 0.05f); Near(ref g, 226, Vector3.Angle(a, -a), 180f, 0.05f);
        Same(ref g, 227, Vector3.Angle(Vector3.zero, a), 0f);
        Near(ref g, 228, Vector3.SignedAngle(Vector3.right, Vector3.up, Vector3.forward), 90f, 1e-4f); Near(ref g, 229, Vector3.SignedAngle(Vector3.up, Vector3.right, Vector3.forward), -90f, 1e-4f);
        Near(ref g, 230, Vector3.Project(a, Vector3.up), new Vector3(0f, 2f, 0f), 0f); Near(ref g, 231, Vector3.ProjectOnPlane(a, Vector3.up), new Vector3(1f, 0f, 3f), 0f);
        Near(ref g, 232, Vector3.Project(a, Vector3.zero), Vector3.zero, 0f);
        Near(ref g, 233, Vector3.MoveTowards(Vector3.zero, new Vector3(10f, 0f, 0f), 3f), new Vector3(3f, 0f, 0f), 0f);
        Near(ref g, 234, Vector3.MoveTowards(Vector3.zero, new Vector3(10f, 0f, 0f), 30f), new Vector3(10f, 0f, 0f), 0f);
        Near(ref g, 235, Vector3.ClampMagnitude(new Vector3(3f, 4f, 0f), 2.5f), new Vector3(1.5f, 2f, 0f), 1e-6f); Near(ref g, 236, Vector3.ClampMagnitude(a, 100f), a, 0f);
        Near(ref g, 237, Vector3.zero.normalized, Vector3.zero, 0f); Near(ref g, 237, new Vector3(1e-7f, 0f, 0f).normalized, Vector3.zero, 0f);
        True(ref g, 238, a == new Vector3(1f, 2f, 3.000001f) && a != new Vector3(1f, 2f, 3.1f) && !a.Equals(new Vector3(1f, 2f, 3.000001f)) && a.Equals(new Vector3(1f, 2f, 3f)));
        True(ref g, 239, a.GetHashCode() == new Vector3(1f, 2f, 3f).GetHashCode() && a.Equals((object)a) && !a.Equals((object)"a"));
        Near(ref g, 240, Vector3.up, new Vector3(0f, 1f, 0f), 0f); Near(ref g, 240, Vector3.down, new Vector3(0f, -1f, 0f), 0f); Near(ref g, 240, Vector3.left, new Vector3(-1f, 0f, 0f), 0f);
        Near(ref g, 241, Vector3.right, new Vector3(1f, 0f, 0f), 0f); Near(ref g, 241, Vector3.forward, new Vector3(0f, 0f, 1f), 0f); Near(ref g, 241, Vector3.back, new Vector3(0f, 0f, -1f), 0f);
        Near(ref g, 242, Vector3.one, new Vector3(1f, 1f, 1f), 0f); Near(ref g, 242, Vector3.zero, new Vector3(0f, 0f, 0f), 0f); Near(ref g, 242, new Vector3(7f, 8f), new Vector3(7f, 8f, 0f), 0f);
        True(ref g, 243, float.IsPositiveInfinity(Vector3.positiveInfinity.y) && float.IsNegativeInfinity(Vector3.negativeInfinity.z));
        Vector3 set = a; set.Set(9f, 8f, 7f); Near(ref g, 244, set, new Vector3(9f, 8f, 7f), 0f); set.Normalize(); Near(ref g, 245, set.magnitude, 1f, 1e-6f);
        (double X, double Y, double Z) wide = a; True(ref g, 246, wide.X == 1.0 && wide.Y == 2.0 && wide.Z == 3.0); Near(ref g, 247, (Vector3)(0.1, 0.2, 0.3), new Vector3(0.1f, 0.2f, 0.3f), 0f);
        True(ref g, 248, a.ToString() == "(1.00, 2.00, 3.00)");
    }

    static void TwosAndFours(ref Game g)
    {
        Vector2 a = new Vector2(3f, 4f), b = new Vector2(-1f, 0.5f);
        N.Vector2 na = new N.Vector2(3f, 4f), nb = new N.Vector2(-1f, 0.5f);
        Same(ref g, 300, a.magnitude, 5f); Same(ref g, 301, a.sqrMagnitude, 25f); Near(ref g, 302, a.normalized, new N.Vector2(0.6f, 0.8f), 1e-7f);
        Near(ref g, 303, Vector2.Dot(a, b), N.Vector2.Dot(na, nb)); Near(ref g, 304, Vector2.Distance(a, b), N.Vector2.Distance(na, nb));
        Near(ref g, 305, Vector2.Lerp(a, b, 0.3f), N.Vector2.Lerp(na, nb, 0.3f)); Near(ref g, 306, Vector2.LerpUnclamped(a, b, -1f), N.Vector2.Lerp(na, nb, -1f)); Near(ref g, 307, Vector2.Lerp(a, b, -1f), na);
        Near(ref g, 308, Vector2.Reflect(a, Vector2.up), N.Vector2.Reflect(na, N.Vector2.UnitY)); Near(ref g, 309, Vector2.Min(a, b), N.Vector2.Min(na, nb)); Near(ref g, 310, Vector2.Max(a, b), N.Vector2.Max(na, nb));
        Near(ref g, 311, a + b, na + nb); Near(ref g, 312, a - b, na - nb); Near(ref g, 313, a * b, na * nb); Near(ref g, 314, a / b, na / nb); Near(ref g, 315, a * 2f, na * 2f);
        Near(ref g, 316, 2f * a, na * 2f); Near(ref g, 317, a / 2f, na / 2f); Near(ref g, 318, -a, -na); Near(ref g, 319, Vector2.Scale(a, b), na * nb);
        Near(ref g, 320, Vector2.Angle(Vector2.right, Vector2.up), 90f, 1e-4f); Near(ref g, 321, Vector2.SignedAngle(Vector2.right, Vector2.up), 90f, 1e-4f);
        Near(ref g, 322, Vector2.SignedAngle(Vector2.up, Vector2.right), -90f, 1e-4f); Near(ref g, 323, Vector2.Perpendicular(Vector2.right), new N.Vector2(0f, 1f), 0f);
        Near(ref g, 324, Vector2.MoveTowards(Vector2.zero, new Vector2(0f, 10f), 4f), new N.Vector2(0f, 4f), 0f); Near(ref g, 325, Vector2.ClampMagnitude(a, 2.5f), new N.Vector2(1.5f, 2f), 1e-6f);
        Near(ref g, 326, Vector2.zero, N.Vector2.Zero, 0f); Near(ref g, 326, Vector2.one, N.Vector2.One, 0f); Near(ref g, 326, Vector2.up, N.Vector2.UnitY, 0f); Near(ref g, 326, Vector2.right, N.Vector2.UnitX, 0f);
        Near(ref g, 327, Vector2.down, -N.Vector2.UnitY, 0f); Near(ref g, 327, Vector2.left, -N.Vector2.UnitX, 0f);
        Vector3 three = a; Vector2 two = new Vector3(5f, 6f, 7f); True(ref g, 328, three.x == 3f && three.y == 4f && three.z == 0f && two.x == 5f && two.y == 6f);
        Vector2 set = a; set.Set(0f, 2f); set.Normalize(); Near(ref g, 329, set, new N.Vector2(0f, 1f), 0f);
        (double X, double Y) wide = a; True(ref g, 330, wide.X == 3.0 && wide.Y == 4.0 && ((Vector2)(0.5, 0.25)).Equals(new Vector2(0.5f, 0.25f)));
        True(ref g, 331, a == new Vector2(3f, 4.000001f) && a != b && a.ToString() == "(3.00, 4.00)" && a.GetHashCode() == new Vector2(3f, 4f).GetHashCode());

        Vector4 c = new Vector4(1f, 2f, 3f, 4f), d = new Vector4(-2f, 0.5f, 1f, 8f);
        N.Vector4 nc = new N.Vector4(1f, 2f, 3f, 4f), nd = new N.Vector4(-2f, 0.5f, 1f, 8f);
        Same(ref g, 400, Vector4.Dot(c, Vector4.one), 10f); Same(ref g, 401, new Vector4(2f, 2f, 2f, 2f).magnitude, 4f); Same(ref g, 402, c.sqrMagnitude, 30f);
        Near(ref g, 403, c.normalized, N.Vector4.Normalize(nc), 1e-6f); Near(ref g, 404, Vector4.Lerp(c, d, 0.3f), N.Vector4.Lerp(nc, nd, 0.3f)); Near(ref g, 405, Vector4.LerpUnclamped(c, d, 2f), N.Vector4.Lerp(nc, nd, 2f));
        Near(ref g, 406, Vector4.Distance(c, d), N.Vector4.Distance(nc, nd)); Near(ref g, 407, Vector4.Min(c, d), N.Vector4.Min(nc, nd)); Near(ref g, 408, Vector4.Max(c, d), N.Vector4.Max(nc, nd));
        Near(ref g, 409, Vector4.Scale(c, d), nc * nd); Near(ref g, 410, c + d, nc + nd); Near(ref g, 411, c - d, nc - nd); Near(ref g, 412, c * 3f, nc * 3f); Near(ref g, 413, 3f * c, nc * 3f);
        Near(ref g, 414, c / 3f, nc / 3f); Near(ref g, 415, -c, -nc); Near(ref g, 416, Vector4.zero, N.Vector4.Zero, 0f); Near(ref g, 416, new Vector4(1f, 2f, 3f), new N.Vector4(1f, 2f, 3f, 0f), 0f);
        Vector3 cut = c; Vector4 grown = new Vector3(1f, 2f, 3f); Vector2 less = c; Vector4 more = new Vector2(1f, 2f);
        True(ref g, 417, cut.z == 3f && grown.w == 0f && less.y == 2f && more.z == 0f && c == new Vector4(1f, 2f, 3f, 4f) && c != d && c.Equals(c) && c.ToString() == "(1.00, 2.00, 3.00, 4.00)");
        True(ref g, 418, c.GetHashCode() == new Vector4(1f, 2f, 3f, 4f).GetHashCode() && Vector4.zero.normalized.Equals(Vector4.zero));
    }

    static void Turns(ref Game g)
    {
        const float half = 0.70710678f, rad = MathF.PI / 180f;
        True(ref g, 500, Quaternion.identity.Equals(new Quaternion(0f, 0f, 0f, 1f)));
        Near(ref g, 501, Quaternion.Euler(0f, 90f, 0f) * Vector3.forward, Vector3.right, 1e-6f); Near(ref g, 502, Quaternion.Euler(90f, 0f, 0f) * Vector3.forward, Vector3.down, 1e-6f);
        Near(ref g, 503, Quaternion.Euler(0f, 0f, 90f) * Vector3.right, Vector3.up, 1e-6f);
        Turn(ref g, 504, Quaternion.Euler(0f, 90f, 0f), new N.Quaternion(0f, half, 0f, half), 1e-7f); Turn(ref g, 505, Quaternion.Euler(90f, 0f, 0f), new N.Quaternion(half, 0f, 0f, half), 1e-7f);
        float[] angles = { 0f, 10f, -35.5f, 90f, 123.25f, 270f, 720.5f };
        for (int i = 0; i < angles.Length; i++)
        {
            float x = angles[i], y = angles[(i + 2) % angles.Length], z = angles[(i + 5) % angles.Length];
            // The engine's own turn, to the bit; and .NET's, which rounds its own way.
            Bits(ref g, 510, Quaternion.Euler(x, y, z), Quat.Turn(y, x, z)); Bits(ref g, 511, Quaternion.Euler(new Vector3(x, y, z)), Quat.Turn(y, x, z));
            Turn(ref g, 512, Quaternion.Euler(x, y, z), N.Quaternion.CreateFromYawPitchRoll(y * rad, x * rad, z * rad), 2e-6f);
        }
        Vector3 axis = new Vector3(1f, 2f, 3f);
        Turn(ref g, 520, Quaternion.AngleAxis(90f, Vector3.up), new N.Quaternion(0f, half, 0f, half), 1e-7f);
        Turn(ref g, 521, Quaternion.AngleAxis(70f, axis), N.Quaternion.CreateFromAxisAngle(N.Vector3.Normalize(S(axis)), 70f * rad), 1e-6f);
        True(ref g, 522, Quaternion.AngleAxis(70f, Vector3.zero).Equals(Quaternion.identity));
        Quaternion p = Quaternion.Euler(10f, 20f, 30f), q = Quaternion.Euler(-45f, 110f, 5f);
        Turn(ref g, 530, p * q, S(p) * S(q), 1e-6f); Near(ref g, 531, p * axis, N.Vector3.Transform(S(axis), S(p)), 1e-5f); Near(ref g, 532, q * axis, N.Vector3.Transform(S(axis), S(q)), 1e-5f);
        Turn(ref g, 533, Quaternion.Inverse(p), N.Quaternion.Inverse(S(p)), 1e-6f); Near(ref g, 534, Quaternion.Inverse(p) * (p * axis), axis, 1e-5f);
        True(ref g, 535, Quaternion.Inverse(new Quaternion(0f, 0f, 0f, 0f)).Equals(Quaternion.identity));
        Near(ref g, 536, Quaternion.Dot(p, q), N.Quaternion.Dot(S(p), S(q)), 1e-6f);
        for (int i = 0; i <= 4; i++)
        {
            float t = i * 0.25f;
            Turn(ref g, 540, Quaternion.Slerp(p, q, t), N.Quaternion.Slerp(S(p), S(q), t), 1e-5f); Bits(ref g, 541, Quaternion.Slerp(p, q, t), Quat.Slerp(p, q, t));
            Turn(ref g, 542, Quaternion.Lerp(p, q, t), N.Quaternion.Lerp(S(p), S(q), t), 1e-5f);
        }
        Bits(ref g, 543, Quaternion.Slerp(p, q, 7f), Quat.Slerp(p, q, 1.0)); Bits(ref g, 544, Quaternion.SlerpUnclamped(p, q, 1.5f), Quat.Slerp(p, q, 1.5));
        Bits(ref g, 545, Quaternion.Slerp(p, Quaternion.Euler(10f, 20.5f, 30f), 0.5f), Quat.Slerp(p, Quaternion.Euler(10f, 20.5f, 30f), 0.5));
        Near(ref g, 546, Quaternion.LerpUnclamped(p, q, 0f).x, p.x, 1e-6f); Near(ref g, 547, Quaternion.Lerp(p, q, 9f).w, q.w, 1e-6f);
        Near(ref g, 550, Quaternion.Angle(Quaternion.identity, Quaternion.Euler(0f, 90f, 0f)), 90f, 1e-3f); Same(ref g, 551, Quaternion.Angle(p, p), 0f);
        Quaternion part = Quaternion.RotateTowards(Quaternion.identity, Quaternion.Euler(0f, 90f, 0f), 30f);
        Near(ref g, 552, Quaternion.Angle(Quaternion.identity, part), 30f, 1e-3f); Near(ref g, 553, part * Vector3.forward, new Vector3(0.5f, 0f, 0.8660254f), 1e-5f);
        True(ref g, 554, Quaternion.RotateTowards(p, q, 720f) == q && Quaternion.RotateTowards(p, p, 5f).Equals(p));
        // Looking.
        Near(ref g, 560, Quaternion.LookRotation(Vector3.right) * Vector3.forward, Vector3.right, 1e-6f); True(ref g, 561, Quaternion.LookRotation(Vector3.forward) == Quaternion.identity);
        Vector3[] ways = { new Vector3(1f, 1f, 1f), new Vector3(0f, -1f, 0.5f), new Vector3(-3f, 0.2f, -1f), new Vector3(0f, 0f, -2f), new Vector3(1f, 0f, 0f) };
        foreach (Vector3 way in ways)
        {
            Quaternion look = Quaternion.LookRotation(way);
            Near(ref g, 562, look * Vector3.forward, way.normalized, 1e-5f); Near(ref g, 563, (look * Vector3.right).y, 0f, 1e-6f); True(ref g, 564, (look * Vector3.up).y >= 0f);
            var engines = Quat.Look(way.x, way.y, way.z);
            Turn(ref g, 565, look, new N.Quaternion((float)engines.X, (float)engines.Y, (float)engines.Z, (float)engines.W), 1e-5f);
        }
        Near(ref g, 566, Quaternion.LookRotation(Vector3.up) * Vector3.forward, Vector3.up, 1e-6f); Near(ref g, 567, Quaternion.LookRotation(Vector3.down) * Vector3.forward, Vector3.down, 1e-6f);
        Quaternion tilted = Quaternion.LookRotation(Vector3.forward, Vector3.right);
        Near(ref g, 568, tilted * Vector3.up, Vector3.right, 1e-6f); Near(ref g, 569, tilted * Vector3.forward, Vector3.forward, 1e-6f);
        True(ref g, 570, Quaternion.LookRotation(Vector3.zero).Equals(Quaternion.identity));
        Near(ref g, 571, Quaternion.FromToRotation(Vector3.right, Vector3.up) * Vector3.right, Vector3.up, 1e-6f);
        Near(ref g, 572, Quaternion.FromToRotation(axis, -axis) * axis, -axis, 1e-5f); Near(ref g, 573, Quaternion.FromToRotation(Vector3.right, Vector3.left) * Vector3.right, Vector3.left, 1e-6f);
        True(ref g, 574, Quaternion.FromToRotation(axis, axis * 2f) == Quaternion.identity && Quaternion.FromToRotation(Vector3.zero, axis).Equals(Quaternion.identity));
        Near(ref g, 575, Quaternion.FromToRotation(axis, new Vector3(-2f, 5f, 0.5f)) * axis.normalized, new Vector3(-2f, 5f, 0.5f).normalized, 1e-5f);
        // Back to degrees.
        Near(ref g, 580, Quaternion.Euler(30f, 40f, 50f).eulerAngles, new Vector3(30f, 40f, 50f), 1e-3f); Near(ref g, 581, Quaternion.Euler(-30f, 0f, 0f).eulerAngles, new Vector3(330f, 0f, 0f), 1e-3f);
        Near(ref g, 582, Quaternion.Euler(0f, 200f, -10f).eulerAngles, new Vector3(0f, 200f, 350f), 1e-3f); Near(ref g, 583, Quaternion.identity.eulerAngles, Vector3.zero, 0f);
        Vector3 steep = Quaternion.Euler(90f, 45f, 0f).eulerAngles;
        Near(ref g, 584, steep.x, 90f, 1e-2f); Near(ref g, 585, Quaternion.Angle(Quaternion.Euler(steep), Quaternion.Euler(90f, 45f, 0f)), 0f, 0.1f);
        foreach (float angle in angles)
            Near(ref g, 586, Quaternion.Angle(Quaternion.Euler(Quaternion.Euler(angle, angle * 0.5f, -angle).eulerAngles), Quaternion.Euler(angle, angle * 0.5f, -angle)), 0f, 0.1f);
        Quaternion.AngleAxis(70f, axis).ToAngleAxis(out float turned, out Vector3 about);
        Near(ref g, 587, turned, 70f, 1e-3f); Near(ref g, 588, about, axis.normalized, 1e-5f);
        Quaternion.identity.ToAngleAxis(out turned, out about); Near(ref g, 589, turned, 0f, 0f); Near(ref g, 589, about, Vector3.right, 0f);
        True(ref g, 590, Quaternion.Euler(0f, 90f, 0f) == Quaternion.AngleAxis(90f, Vector3.up) && p != q && p.Equals((object)p) && p.GetHashCode() == Quaternion.Euler(10f, 20f, 30f).GetHashCode());
        (double X, double Y, double Z, double W) wide = p; True(ref g, 591, wide.X == p.x && wide.W == p.w && ((Quaternion)wide).Equals(p));
        Near(ref g, 592, new Quaternion(0f, 0f, 0f, 2f).normalized.w, 1f, 0f); Near(ref g, 593, Quaternion.Normalize(new Quaternion(0f, 3f, 0f, 4f)).y, 0.6f, 1e-7f);
        True(ref g, 594, new Quaternion(0f, 0f, 0f, 0f).normalized.Equals(Quaternion.identity) && Quaternion.identity.ToString() == "(0.00000, 0.00000, 0.00000, 1.00000)");
    }

    static void Colours(ref Game g)
    {
        Colour(ref g, 600, Color.white, 1f, 1f, 1f, 1f, 0f); Colour(ref g, 600, Color.black, 0f, 0f, 0f, 1f, 0f); Colour(ref g, 600, Color.clear, 0f, 0f, 0f, 0f, 0f);
        Colour(ref g, 601, Color.red, 1f, 0f, 0f, 1f, 0f); Colour(ref g, 601, Color.green, 0f, 1f, 0f, 1f, 0f); Colour(ref g, 601, Color.blue, 0f, 0f, 1f, 1f, 0f);
        Colour(ref g, 602, Color.cyan, 0f, 1f, 1f, 1f, 0f); Colour(ref g, 602, Color.magenta, 1f, 0f, 1f, 1f, 0f); Colour(ref g, 602, Color.yellow, 1f, 0.92f, 0.016f, 1f, 0f);
        Colour(ref g, 603, Color.gray, 0.5f, 0.5f, 0.5f, 1f, 0f); Colour(ref g, 603, Color.grey, 0.5f, 0.5f, 0.5f, 1f, 0f); Colour(ref g, 603, new Color(0.1f, 0.2f, 0.3f), 0.1f, 0.2f, 0.3f, 1f, 0f);
        Colour(ref g, 604, Color.Lerp(Color.red, Color.blue, 0.5f), 0.5f, 0f, 0.5f, 1f, 0f); Colour(ref g, 605, Color.Lerp(Color.red, Color.blue, 3f), 0f, 0f, 1f, 1f, 0f);
        Colour(ref g, 606, Color.LerpUnclamped(Color.black, Color.white, 2f), 2f, 2f, 2f, 1f, 0f);
        Near(ref g, 607, Color.white.grayscale, 1f, 1e-6f); Near(ref g, 608, new Color(0.2f, 0.4f, 0.6f).grayscale, 0.363f, 1e-6f); Same(ref g, 609, new Color(0.2f, 0.7f, 0.6f).maxColorComponent, 0.7f);
        Colour(ref g, 610, Color.HSVToRGB(0f, 1f, 1f), 1f, 0f, 0f, 1f); Colour(ref g, 611, Color.HSVToRGB(1f / 3f, 1f, 1f), 0f, 1f, 0f, 1f); Colour(ref g, 612, Color.HSVToRGB(2f / 3f, 1f, 1f), 0f, 0f, 1f, 1f);
        Colour(ref g, 613, Color.HSVToRGB(0.3f, 0f, 0.5f), 0.5f, 0.5f, 0.5f, 1f); Colour(ref g, 614, Color.HSVToRGB(3.5f / 6f, 2f / 3f, 0.6f), 0.2f, 0.4f, 0.6f, 1f, 1e-6f);
        Color.RGBToHSV(Color.red, out float h, out float s, out float v); True(ref g, 615, h == 0f && s == 1f && v == 1f);
        Color.RGBToHSV(new Color(0.2f, 0.4f, 0.6f), out h, out s, out v); Near(ref g, 616, h, 3.5f / 6f, 1e-6f); Near(ref g, 617, s, 2f / 3f, 1e-6f); Near(ref g, 618, v, 0.6f, 0f);
        Color.RGBToHSV(Color.gray, out h, out s, out v); True(ref g, 619, h == 0f && s == 0f && v == 0.5f);
        Color.RGBToHSV(new Color(0.9f, 0.1f, 0.5f), out h, out s, out v); Colour(ref g, 620, Color.HSVToRGB(h, s, v), 0.9f, 0.1f, 0.5f, 1f, 1e-6f);
        True(ref g, 621, new Color(1f, 0.5f, 0f).ToRgb() == 0xFF8000 && Color.white.ToRgb() == 0xFFFFFF && new Color(2f, -1f, 0.2f).ToRgb() == 0xFF0033);
        Colour(ref g, 622, Color.FromRgb(0x336699), 0.2f, 0.4f, 0.6f, 1f, 1e-7f); Colour(ref g, 623, Color.FromRgb(0xFF0000, 0.5f), 1f, 0f, 0f, 0.5f, 0f);
        Color32 bytes = new Color(1f, 0.5f, 0f, 1f); True(ref g, 624, bytes.r == 255 && bytes.g == 128 && bytes.b == 0 && bytes.a == 255 && bytes.Equals(new Color32(255, 128, 0, 255)));
        Colour(ref g, 625, new Color32(51, 102, 153, 255), 0.2f, 0.4f, 0.6f, 1f, 1e-7f);
        Color32 between = Color32.Lerp(new Color32(0, 0, 0, 255), new Color32(255, 255, 255, 255), 0.5f); True(ref g, 626, between.r == 128 && between.a == 255 && between.ToString() == "RGBA(128, 128, 128, 255)");
        Colour(ref g, 627, Color.white.linear, 1f, 1f, 1f, 1f, 1e-6f); Near(ref g, 628, new Color(0.5f, 0.5f, 0.5f, 0.3f).linear.r, 0.21404114f, 1e-6f); Near(ref g, 629, new Color(0.5f, 0.5f, 0.5f, 0.3f).linear.a, 0.3f, 0f);
        Near(ref g, 630, new Color(0.21404114f, 0f, 0f).gamma.r, 0.5f, 1e-6f);
        Color one = new Color(0.1f, 0.2f, 0.3f, 0.4f), two = new Color(0.5f, 0.5f, 0.5f, 0.5f);
        Colour(ref g, 631, one + two, 0.6f, 0.7f, 0.8f, 0.9f, 1e-7f); Colour(ref g, 632, two - one, 0.4f, 0.3f, 0.2f, 0.1f, 1e-7f); Colour(ref g, 633, one * two, 0.05f, 0.1f, 0.15f, 0.2f, 1e-7f);
        Colour(ref g, 634, one * 2f, 0.2f, 0.4f, 0.6f, 0.8f, 0f); Colour(ref g, 635, 2f * one, 0.2f, 0.4f, 0.6f, 0.8f, 0f); Colour(ref g, 636, one / 2f, 0.05f, 0.1f, 0.15f, 0.2f, 0f);
        Vector4 four = one; Color back = four;
        True(ref g, 637, four.w == 0.4f && back.Equals(one) && one == new Color(0.1f, 0.2f, 0.3f, 0.4000001f) && one != two && one.GetHashCode() == back.GetHashCode() && Color.red.ToString() == "RGBA(1.000, 0.000, 0.000, 1.000)");
    }

    static void ChanceAndTime(ref Game g)
    {
        g.Drawn = Chance.value;
        for (int i = 0; i < 200; i++)
        {
            int whole = Chance.Range(3, 7); float part = Chance.Range(2f, 4f), unit = Chance.value;
            True(ref g, 700, whole >= 3 && whole < 7 && part >= 2f && part <= 4f && unit >= 0f && unit <= 1f);
            True(ref g, 701, Chance.insideUnitCircle.magnitude <= 1.0001f && Chance.insideUnitSphere.magnitude <= 1.0001f);
            Near(ref g, 702, Chance.onUnitSphere.magnitude, 1f, 1e-4f);
            Quaternion any = Chance.rotation; Near(ref g, 704, Quaternion.Dot(any, any), 1f, 1e-4f);
        }
        True(ref g, 705, Chance.Range(5, 5) == 5 && Chance.Range(5, 2) == 5 && Chance.Range(5, 6) == 5 && Chance.Range(1.5f, 1.5f) == 1.5f);

        const float dt = 1f / 60f;
        True(ref g, 800, Clock.Steps(0.5f, dt) == 30 && Clock.Steps(1f, dt) == 60 && Clock.Steps(0.1f, dt) == 6 && Clock.Steps(0.01f, dt) == 1 && Clock.Steps(dt * 3f, dt) == 3);
        True(ref g, 801, Clock.Steps(0f, dt) == 0 && Clock.Steps(-1f, dt) == 0 && Clock.Steps(1f, 0f) == 0 && Clock.Steps(2f, 0.5f) == 4 && Clock.Steps(2.1f, 0.5f) == 5);
        Clock clock = default;
        True(ref g, 802, clock.time == 0f && clock.frameCount == 0);
        for (int i = 0; i < 90; i++) clock.Tick(dt);
        Clock Time = clock.Tick(dt);
        True(ref g, 803, Time.frameCount == 91 && Time.deltaTime == dt && Time.fixedDeltaTime == dt && Time.unscaledDeltaTime == dt && clock.frameCount == 91);
        Same(ref g, 804, Time.time, (float)(91 * (double)dt)); Same(ref g, 805, Time.unscaledTime, Time.time); True(ref g, 806, Time.timeAsDouble == 91 * (double)dt);

        Sequence s = default;
        string trace = "";
        for (int step = 0; step < 12; step++)
        {
            if (step == 1) s.Start();
            s.Begin();
            if (s.Do()) trace += "a" + step;
            if (s.Wait(2)) trace += "w" + step;
            if (s.Do()) trace += "b" + step;
            if (s.During(3)) trace += "d" + step + (s.T(3) == 1f ? "!" : "");
            s.WaitUntil(step >= 9);
            if (s.Do()) trace += "c" + step;
            if (s.End()) trace += "e" + step;
            True(ref g, 900, s.Running == (step >= 1 && step < 9));
        }
        True(ref g, 901, trace == "a1w3b3d3d4d5!c9e9");
        // Seconds, a wait while, and round again; and stopped part way it does nothing more.
        trace = "";
        s.Start();
        for (int step = 0; step < 12; step++)
        {
            s.Begin();
            if (s.WaitSeconds(0.05f, dt)) trace += "s" + step;
            if (s.WaitWhile(step < 5)) trace += "u" + step;
            if (s.End()) { trace += "e" + step; if (step < 8) s.Start(); }
            if (step == 10) s.Stop();
        }
        True(ref g, 902, trace == "s3u5e5s9u9e9" && !s.Running && s.T(0) == 1f);
    }

    public static void Step(float dt, ref Game game)
    {
        if (game.Checks == 0)
        {
            Floats(ref game); Threes(ref game); TwosAndFours(ref game); Turns(ref game); Colours(ref game); ChanceAndTime(ref game);
            game.Intro.Start();
        }
        // What a struct of numbers keeps is kept field by field.
        game.Clock.Tick(dt);
        game.Place += new Vector3(1f, 0.5f, -0.25f);
        game.Tint = Color.Lerp(Color.black, Color.white, game.Clock.frameCount / 4f);
        game.Intro.Begin();
        game.Intro.Wait(2);
        if (game.Intro.Do()) game.Place.x += 100f;
        game.Intro.End();
    }
}
