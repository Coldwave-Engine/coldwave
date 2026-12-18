// The kit for code brought from another engine: two, three and four numbers as one value,
// with the members and operators that code already writes.
//
// The numbers are `float`, and what is done with them is `float` arithmetic written out
// (`+ - * /` and a square root), which every chip computes to the last bit; an angle goes
// through the engine's own `Maths`. So a result is the same on every machine.
//
// `==` is "as good as equal" (within a hundred-thousandth), as that code expects;
// `Equals` is exact. The engine's own numbers are `double`: a vector becomes a tuple of
// them without a word (nothing is lost), and a tuple becomes a vector by a cast, written
// out, because a `double` is rounded.
namespace Coldwave.Kit
{
    /// Two numbers: a place or a direction on a plane.
    public struct Vector2 : System.IEquatable<Vector2>
    {
        public float x, y;

        public Vector2(float x, float y) { this.x = x; this.y = y; }

        public static Vector2 zero => new Vector2(0f, 0f);
        public static Vector2 one => new Vector2(1f, 1f);
        public static Vector2 up => new Vector2(0f, 1f);
        public static Vector2 down => new Vector2(0f, -1f);
        public static Vector2 left => new Vector2(-1f, 0f);
        public static Vector2 right => new Vector2(1f, 0f);

        /// How long it is.
        public readonly float magnitude => System.MathF.Sqrt(x * x + y * y);
        /// Its length squared: cheaper, and enough to compare two.
        public readonly float sqrMagnitude => x * x + y * y;
        /// The same direction, one long; nothing for a vector too short to have one.
        public readonly Vector2 normalized
        {
            get
            {
                float length = magnitude;
                return length > 0.00001f ? new Vector2(x / length, y / length) : zero;
            }
        }
        /// Makes this one long.
        public void Normalize() => this = normalized;
        /// Writes both numbers.
        public void Set(float newX, float newY) { x = newX; y = newY; }

        public static float Dot(Vector2 a, Vector2 b) => a.x * b.x + a.y * b.y;
        public static float Distance(Vector2 a, Vector2 b) => (a - b).magnitude;
        /// The angle between two directions in degrees, 0 to 180.
        public static float Angle(Vector2 from, Vector2 to)
        {
            float under = System.MathF.Sqrt(from.sqrMagnitude * to.sqrMagnitude);
            if (under < 1e-15f) return 0f;
            return (float)Maths.Degrees(Maths.Acos(Mathf.Clamp(Dot(from, to) / under, -1f, 1f)));
        }
        /// The angle from one direction to another in degrees, anticlockwise above nothing.
        public static float SignedAngle(Vector2 from, Vector2 to) => Angle(from, to) * Mathf.Sign(from.x * to.y - from.y * to.x);
        /// From `a` to `b` by `t`, with `t` held from 0 to 1.
        public static Vector2 Lerp(Vector2 a, Vector2 b, float t) => LerpUnclamped(a, b, Mathf.Clamp01(t));
        /// From `a` to `b` by `t`, and on past either end.
        public static Vector2 LerpUnclamped(Vector2 a, Vector2 b, float t) => new Vector2(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        /// `current` moved towards `target` by no more than `maxDistanceDelta`.
        public static Vector2 MoveTowards(Vector2 current, Vector2 target, float maxDistanceDelta)
        {
            Vector2 to = target - current;
            float far = to.magnitude;
            return far <= maxDistanceDelta || far == 0f ? target : current + to / far * maxDistanceDelta;
        }
        /// The vector, no longer than `maxLength`.
        public static Vector2 ClampMagnitude(Vector2 vector, float maxLength)
            => vector.sqrMagnitude > maxLength * maxLength ? vector.normalized * maxLength : vector;
        /// Each number of one times the same of the other.
        public static Vector2 Scale(Vector2 a, Vector2 b) => new Vector2(a.x * b.x, a.y * b.y);
        public static Vector2 Min(Vector2 a, Vector2 b) => new Vector2(Mathf.Min(a.x, b.x), Mathf.Min(a.y, b.y));
        public static Vector2 Max(Vector2 a, Vector2 b) => new Vector2(Mathf.Max(a.x, b.x), Mathf.Max(a.y, b.y));
        /// The direction a quarter turn anticlockwise from this one.
        public static Vector2 Perpendicular(Vector2 direction) => new Vector2(-direction.y, direction.x);
        /// A direction bounced off a surface whose normal is one long.
        public static Vector2 Reflect(Vector2 direction, Vector2 normal) => direction - 2f * Dot(normal, direction) * normal;

        public static Vector2 operator +(Vector2 a, Vector2 b) => new Vector2(a.x + b.x, a.y + b.y);
        public static Vector2 operator -(Vector2 a, Vector2 b) => new Vector2(a.x - b.x, a.y - b.y);
        public static Vector2 operator -(Vector2 a) => new Vector2(-a.x, -a.y);
        public static Vector2 operator *(Vector2 a, float d) => new Vector2(a.x * d, a.y * d);
        public static Vector2 operator *(float d, Vector2 a) => new Vector2(a.x * d, a.y * d);
        public static Vector2 operator *(Vector2 a, Vector2 b) => new Vector2(a.x * b.x, a.y * b.y);
        public static Vector2 operator /(Vector2 a, float d) => new Vector2(a.x / d, a.y / d);
        public static Vector2 operator /(Vector2 a, Vector2 b) => new Vector2(a.x / b.x, a.y / b.y);
        /// As good as equal: within a hundred-thousandth.
        public static bool operator ==(Vector2 a, Vector2 b) => (a - b).sqrMagnitude < 1e-10f;
        public static bool operator !=(Vector2 a, Vector2 b) => !(a == b);

        public static implicit operator Vector2(Vector3 v) => new Vector2(v.x, v.y);
        public static implicit operator Vector3(Vector2 v) => new Vector3(v.x, v.y, 0f);
        /// As the engine's numbers: nothing is lost.
        public static implicit operator (double X, double Y)(Vector2 v) => (v.x, v.y);
        /// From the engine's numbers, each rounded to a `float`.
        public static explicit operator Vector2((double X, double Y) v) => new Vector2((float)v.X, (float)v.Y);

        /// Exactly equal, number for number.
        public readonly bool Equals(Vector2 other) => x == other.x && y == other.y;
        public override readonly bool Equals(object? other) => other is Vector2 vector && Equals(vector);
        public override readonly int GetHashCode() => x.GetHashCode() ^ (y.GetHashCode() << 2);
        public override readonly string ToString() => $"({x:F2}, {y:F2})";
    }

    /// Three numbers: a place or a direction in space.
    public struct Vector3 : System.IEquatable<Vector3>
    {
        public float x, y, z;

        public Vector3(float x, float y, float z) { this.x = x; this.y = y; this.z = z; }
        public Vector3(float x, float y) { this.x = x; this.y = y; z = 0f; }

        public static Vector3 zero => new Vector3(0f, 0f, 0f);
        public static Vector3 one => new Vector3(1f, 1f, 1f);
        public static Vector3 up => new Vector3(0f, 1f, 0f);
        public static Vector3 down => new Vector3(0f, -1f, 0f);
        public static Vector3 left => new Vector3(-1f, 0f, 0f);
        public static Vector3 right => new Vector3(1f, 0f, 0f);
        /// +z: a model's front here too.
        public static Vector3 forward => new Vector3(0f, 0f, 1f);
        public static Vector3 back => new Vector3(0f, 0f, -1f);
        public static Vector3 positiveInfinity => new Vector3(float.PositiveInfinity, float.PositiveInfinity, float.PositiveInfinity);
        public static Vector3 negativeInfinity => new Vector3(float.NegativeInfinity, float.NegativeInfinity, float.NegativeInfinity);

        /// How long it is.
        public readonly float magnitude => System.MathF.Sqrt(x * x + y * y + z * z);
        /// Its length squared: cheaper, and enough to compare two.
        public readonly float sqrMagnitude => x * x + y * y + z * z;
        /// The same direction, one long; nothing for a vector too short to have one.
        public readonly Vector3 normalized
        {
            get
            {
                float length = magnitude;
                return length > 0.00001f ? new Vector3(x / length, y / length, z / length) : zero;
            }
        }
        /// Makes this one long.
        public void Normalize() => this = normalized;
        /// Writes the three numbers.
        public void Set(float newX, float newY, float newZ) { x = newX; y = newY; z = newZ; }

        public static float Dot(Vector3 a, Vector3 b) => a.x * b.x + a.y * b.y + a.z * b.z;
        /// The vector square to both. The same sum in every engine; which way it points on
        /// screen follows the world's axes, which here are right-handed.
        public static Vector3 Cross(Vector3 a, Vector3 b)
            => new Vector3(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);
        public static float Distance(Vector3 a, Vector3 b) => (a - b).magnitude;
        public static float Magnitude(Vector3 vector) => vector.magnitude;
        public static float SqrMagnitude(Vector3 vector) => vector.sqrMagnitude;
        public static Vector3 Normalize(Vector3 value) => value.normalized;
        /// The angle between two directions in degrees, 0 to 180.
        public static float Angle(Vector3 from, Vector3 to)
        {
            float under = System.MathF.Sqrt(from.sqrMagnitude * to.sqrMagnitude);
            if (under < 1e-15f) return 0f;
            return (float)Maths.Degrees(Maths.Acos(Mathf.Clamp(Dot(from, to) / under, -1f, 1f)));
        }
        /// The angle from one direction to another in degrees, signed about `axis`.
        public static float SignedAngle(Vector3 from, Vector3 to, Vector3 axis)
            => Angle(from, to) * Mathf.Sign(Dot(axis, Cross(from, to)));
        /// From `a` to `b` by `t`, with `t` held from 0 to 1.
        public static Vector3 Lerp(Vector3 a, Vector3 b, float t) => LerpUnclamped(a, b, Mathf.Clamp01(t));
        /// From `a` to `b` by `t`, and on past either end.
        public static Vector3 LerpUnclamped(Vector3 a, Vector3 b, float t)
            => new Vector3(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t);
        /// `current` moved towards `target` by no more than `maxDistanceDelta`.
        public static Vector3 MoveTowards(Vector3 current, Vector3 target, float maxDistanceDelta)
        {
            Vector3 to = target - current;
            float far = to.magnitude;
            return far <= maxDistanceDelta || far == 0f ? target : current + to / far * maxDistanceDelta;
        }
        /// The vector, no longer than `maxLength`.
        public static Vector3 ClampMagnitude(Vector3 vector, float maxLength)
            => vector.sqrMagnitude > maxLength * maxLength ? vector.normalized * maxLength : vector;
        /// The part of a vector that lies along another.
        public static Vector3 Project(Vector3 vector, Vector3 onNormal)
        {
            float length = Dot(onNormal, onNormal);
            return length < Mathf.Epsilon ? zero : onNormal * (Dot(vector, onNormal) / length);
        }
        /// A vector with what lies along a plane's normal taken away.
        public static Vector3 ProjectOnPlane(Vector3 vector, Vector3 planeNormal) => vector - Project(vector, planeNormal);
        /// A direction bounced off a surface whose normal is one long.
        public static Vector3 Reflect(Vector3 inDirection, Vector3 inNormal) => inDirection - 2f * Dot(inNormal, inDirection) * inNormal;
        /// Each number of one times the same of the other.
        public static Vector3 Scale(Vector3 a, Vector3 b) => new Vector3(a.x * b.x, a.y * b.y, a.z * b.z);
        public static Vector3 Min(Vector3 a, Vector3 b) => new Vector3(Mathf.Min(a.x, b.x), Mathf.Min(a.y, b.y), Mathf.Min(a.z, b.z));
        public static Vector3 Max(Vector3 a, Vector3 b) => new Vector3(Mathf.Max(a.x, b.x), Mathf.Max(a.y, b.y), Mathf.Max(a.z, b.z));

        public static Vector3 operator +(Vector3 a, Vector3 b) => new Vector3(a.x + b.x, a.y + b.y, a.z + b.z);
        public static Vector3 operator -(Vector3 a, Vector3 b) => new Vector3(a.x - b.x, a.y - b.y, a.z - b.z);
        public static Vector3 operator -(Vector3 a) => new Vector3(-a.x, -a.y, -a.z);
        public static Vector3 operator *(Vector3 a, float d) => new Vector3(a.x * d, a.y * d, a.z * d);
        public static Vector3 operator *(float d, Vector3 a) => new Vector3(a.x * d, a.y * d, a.z * d);
        public static Vector3 operator /(Vector3 a, float d) => new Vector3(a.x / d, a.y / d, a.z / d);
        /// As good as equal: within a hundred-thousandth.
        public static bool operator ==(Vector3 a, Vector3 b) => (a - b).sqrMagnitude < 1e-10f;
        public static bool operator !=(Vector3 a, Vector3 b) => !(a == b);

        /// As the engine's numbers: nothing is lost.
        public static implicit operator (double X, double Y, double Z)(Vector3 v) => (v.x, v.y, v.z);
        /// From the engine's numbers, each rounded to a `float`.
        public static explicit operator Vector3((double X, double Y, double Z) v) => new Vector3((float)v.X, (float)v.Y, (float)v.Z);

        /// Exactly equal, number for number.
        public readonly bool Equals(Vector3 other) => x == other.x && y == other.y && z == other.z;
        public override readonly bool Equals(object? other) => other is Vector3 vector && Equals(vector);
        public override readonly int GetHashCode() => x.GetHashCode() ^ (y.GetHashCode() << 2) ^ (z.GetHashCode() >> 2);
        public override readonly string ToString() => $"({x:F2}, {y:F2}, {z:F2})";
    }

    /// Four numbers.
    public struct Vector4 : System.IEquatable<Vector4>
    {
        public float x, y, z, w;

        public Vector4(float x, float y, float z, float w) { this.x = x; this.y = y; this.z = z; this.w = w; }
        public Vector4(float x, float y, float z) { this.x = x; this.y = y; this.z = z; w = 0f; }

        public static Vector4 zero => new Vector4(0f, 0f, 0f, 0f);
        public static Vector4 one => new Vector4(1f, 1f, 1f, 1f);

        public readonly float magnitude => System.MathF.Sqrt(Dot(this, this));
        public readonly float sqrMagnitude => Dot(this, this);
        /// The same direction, one long; nothing for a vector too short to have one.
        public readonly Vector4 normalized
        {
            get
            {
                float length = magnitude;
                return length > 0.00001f ? this / length : zero;
            }
        }

        public static float Dot(Vector4 a, Vector4 b) => a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w;
        public static float Distance(Vector4 a, Vector4 b) => (a - b).magnitude;
        /// From `a` to `b` by `t`, with `t` held from 0 to 1.
        public static Vector4 Lerp(Vector4 a, Vector4 b, float t) => LerpUnclamped(a, b, Mathf.Clamp01(t));
        /// From `a` to `b` by `t`, and on past either end.
        public static Vector4 LerpUnclamped(Vector4 a, Vector4 b, float t)
            => new Vector4(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t, a.w + (b.w - a.w) * t);
        /// Each number of one times the same of the other.
        public static Vector4 Scale(Vector4 a, Vector4 b) => new Vector4(a.x * b.x, a.y * b.y, a.z * b.z, a.w * b.w);
        public static Vector4 Min(Vector4 a, Vector4 b) => new Vector4(Mathf.Min(a.x, b.x), Mathf.Min(a.y, b.y), Mathf.Min(a.z, b.z), Mathf.Min(a.w, b.w));
        public static Vector4 Max(Vector4 a, Vector4 b) => new Vector4(Mathf.Max(a.x, b.x), Mathf.Max(a.y, b.y), Mathf.Max(a.z, b.z), Mathf.Max(a.w, b.w));

        public static Vector4 operator +(Vector4 a, Vector4 b) => new Vector4(a.x + b.x, a.y + b.y, a.z + b.z, a.w + b.w);
        public static Vector4 operator -(Vector4 a, Vector4 b) => new Vector4(a.x - b.x, a.y - b.y, a.z - b.z, a.w - b.w);
        public static Vector4 operator -(Vector4 a) => new Vector4(-a.x, -a.y, -a.z, -a.w);
        public static Vector4 operator *(Vector4 a, float d) => new Vector4(a.x * d, a.y * d, a.z * d, a.w * d);
        public static Vector4 operator *(float d, Vector4 a) => new Vector4(a.x * d, a.y * d, a.z * d, a.w * d);
        public static Vector4 operator /(Vector4 a, float d) => new Vector4(a.x / d, a.y / d, a.z / d, a.w / d);
        /// As good as equal: within a hundred-thousandth.
        public static bool operator ==(Vector4 a, Vector4 b) => (a - b).sqrMagnitude < 1e-10f;
        public static bool operator !=(Vector4 a, Vector4 b) => !(a == b);

        public static implicit operator Vector4(Vector3 v) => new Vector4(v.x, v.y, v.z, 0f);
        public static implicit operator Vector3(Vector4 v) => new Vector3(v.x, v.y, v.z);
        public static implicit operator Vector4(Vector2 v) => new Vector4(v.x, v.y, 0f, 0f);
        public static implicit operator Vector2(Vector4 v) => new Vector2(v.x, v.y);

        /// Exactly equal, number for number.
        public readonly bool Equals(Vector4 other) => x == other.x && y == other.y && z == other.z && w == other.w;
        public override readonly bool Equals(object? other) => other is Vector4 vector && Equals(vector);
        public override readonly int GetHashCode() => x.GetHashCode() ^ (y.GetHashCode() << 2) ^ (z.GetHashCode() >> 2) ^ (w.GetHashCode() >> 1);
        public override readonly string ToString() => $"({x:F2}, {y:F2}, {z:F2}, {w:F2})";
    }
}
