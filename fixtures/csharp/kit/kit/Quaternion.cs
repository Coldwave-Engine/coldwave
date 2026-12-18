// The kit for code brought from another engine: a turn in space as one value.
//
// What makes a turn from angles (`Euler`, `AngleAxis`, `Slerp`) is worked out in `double`,
// operation for operation as the engine's own `quat` works it out, with the engine's sine
// and cosine, and rounded to `float` once. So `Quaternion.Euler(x, y, z)` is the bits of
// `Quat.Turn(y, x, z)` and of a scene's `turn = { x, y, z }` rounded to `float`, and
// `Slerp` those of `Quat.Slerp`, on every machine. Composing two and turning a vector are
// `float` arithmetic written out.
//
// The sums are every engine's. What differs is the world they are drawn in: its axes
// here are right-handed with y up, so `Euler(0, 90, 0)` still takes `forward` (+z) to
// `right` (+x), and +x is to the left of a model that faces +z. Angles are degrees.
namespace Coldwave.Kit
{
    /// A turn: `(x, y, z, w)`, no turn `(0, 0, 0, 1)`.
    public struct Quaternion : System.IEquatable<Quaternion>
    {
        public float x, y, z, w;

        public Quaternion(float x, float y, float z, float w) { this.x = x; this.y = y; this.z = z; this.w = w; }

        /// No turn.
        public static Quaternion identity => new Quaternion(0f, 0f, 0f, 1f);

        // The engine's own: degrees in a radian, and a half turn about one axis.
        const double Degrees = 180.0 / 3.141592653589793;

        static Quaternion Rounded(double x, double y, double z, double w) => new Quaternion((float)x, (float)y, (float)z, (float)w);

        /// The turn of `z` degrees about z, then `x` about x, then `y` about y: a scene's
        /// `turn = { x, y, z }`, and `Quat.Turn(y, x, z)` rounded to `float`.
        public static Quaternion Euler(float x, float y, float z)
        {
            double yaw = y / Degrees / 2.0, pitch = x / Degrees / 2.0, roll = z / Degrees / 2.0;
            double ys = Maths.Sin(yaw), yc = Maths.Cos(yaw), ps = Maths.Sin(pitch), pc = Maths.Cos(pitch);
            double rs = Maths.Sin(roll), rc = Maths.Cos(roll);
            // (0, ys, 0, yc) times (ps, 0, 0, pc), term for term as the engine multiplies.
            double ax = yc * ps + 0.0 * pc + ys * 0.0 - 0.0 * 0.0, ay = yc * 0.0 - 0.0 * 0.0 + ys * pc + 0.0 * ps;
            double az = yc * 0.0 + 0.0 * 0.0 - ys * ps + 0.0 * pc, aw = yc * pc - 0.0 * ps - ys * 0.0 - 0.0 * 0.0;
            // That times (0, 0, rs, rc).
            return Rounded(
                aw * 0.0 + ax * rc + ay * rs - az * 0.0,
                aw * 0.0 - ax * rs + ay * rc + az * 0.0,
                aw * rs + ax * 0.0 - ay * 0.0 + az * rc,
                aw * rc - ax * 0.0 - ay * 0.0 - az * rs);
        }
        /// `Euler(euler.x, euler.y, euler.z)`.
        public static Quaternion Euler(Vector3 euler) => Euler(euler.x, euler.y, euler.z);

        /// The turn of `angle` degrees about `axis`.
        public static Quaternion AngleAxis(float angle, Vector3 axis)
        {
            double length = System.Math.Sqrt((double)axis.x * axis.x + (double)axis.y * axis.y + (double)axis.z * axis.z);
            if (!(length > 0.0)) return identity;
            double half = angle / Degrees / 2.0, sin = Maths.Sin(half) / length;
            return Rounded(axis.x * sin, axis.y * sin, axis.z * sin, Maths.Cos(half));
        }

        /// The turn that points a thing's front (+z) along `forward` with its top towards +y.
        public static Quaternion LookRotation(Vector3 forward) => LookRotation(forward, Vector3.up);
        /// The turn that points a thing's front (+z) along `forward` with its top towards `upwards`.
        public static Quaternion LookRotation(Vector3 forward, Vector3 upwards)
        {
            double fx = forward.x, fy = forward.y, fz = forward.z;
            double length = System.Math.Sqrt(fx * fx + fy * fy + fz * fz);
            if (!(length > 0.0)) return identity;
            (fx, fy, fz) = (fx / length, fy / length, fz / length);
            // Its right is square to the top and the front; with the top along the front
            // there is none, and the shortest turn from +z stands in.
            double rx = upwards.y * fz - upwards.z * fy, ry = upwards.z * fx - upwards.x * fz, rz = upwards.x * fy - upwards.y * fx;
            length = System.Math.Sqrt(rx * rx + ry * ry + rz * rz);
            if (!(length > 1e-12)) return FromToRotation(Vector3.forward, forward);
            (rx, ry, rz) = (rx / length, ry / length, rz / length);
            double ux = fy * rz - fz * ry, uy = fz * rx - fx * rz, uz = fx * ry - fy * rx;
            // The turn whose three axes are right, up and front: the largest of its four
            // numbers first, so nothing small is divided by.
            double trace = rx + uy + fz;
            if (trace > 0.0)
            {
                double s = System.Math.Sqrt(trace + 1.0) * 2.0;
                return Rounded((uz - fy) / s, (fx - rz) / s, (ry - ux) / s, 0.25 * s);
            }
            if (rx > uy && rx > fz)
            {
                double s = System.Math.Sqrt(1.0 + rx - uy - fz) * 2.0;
                return Rounded(0.25 * s, (ux + ry) / s, (fx + rz) / s, (uz - fy) / s);
            }
            if (uy > fz)
            {
                double s = System.Math.Sqrt(1.0 + uy - rx - fz) * 2.0;
                return Rounded((ux + ry) / s, 0.25 * s, (fy + uz) / s, (fx - rz) / s);
            }
            else
            {
                double s = System.Math.Sqrt(1.0 + fz - rx - uy) * 2.0;
                return Rounded((fx + rz) / s, (fy + uz) / s, 0.25 * s, (ry - ux) / s);
            }
        }

        /// The shortest turn that takes one direction to another.
        public static Quaternion FromToRotation(Vector3 fromDirection, Vector3 toDirection)
        {
            double ax = fromDirection.x, ay = fromDirection.y, az = fromDirection.z, bx = toDirection.x, by = toDirection.y, bz = toDirection.z;
            double a = System.Math.Sqrt(ax * ax + ay * ay + az * az), b = System.Math.Sqrt(bx * bx + by * by + bz * bz);
            if (!(a > 0.0) || !(b > 0.0)) return identity;
            (ax, ay, az, bx, by, bz) = (ax / a, ay / a, az / a, bx / b, by / b, bz / b);
            double dot = ax * bx + ay * by + az * bz;
            double x = ay * bz - az * by, y = az * bx - ax * bz, z = ax * by - ay * bx, w = 1.0 + dot;
            if (w < 1e-9)
            {
                // Opposite: half a turn about any axis square to it.
                (x, y, z, w) = System.Math.Abs(ax) < 0.9 ? (0.0, -az, ay, 0.0) : (az, 0.0, -ax, 0.0);
            }
            double length = System.Math.Sqrt(x * x + y * y + z * z + w * w);
            return Rounded(x / length, y / length, z / length, w / length);
        }

        /// The turn that undoes this one.
        public static Quaternion Inverse(Quaternion rotation)
        {
            float size = Dot(rotation, rotation);
            return size > 0f ? new Quaternion(-rotation.x / size, -rotation.y / size, -rotation.z / size, rotation.w / size) : identity;
        }

        public static float Dot(Quaternion a, Quaternion b) => a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w;

        /// The angle between two turns in degrees, 0 to 180.
        public static float Angle(Quaternion a, Quaternion b)
        {
            float dot = Mathf.Min(Mathf.Abs(Dot(a, b)), 1f);
            return dot > 0.999999f ? 0f : (float)(Maths.Acos(dot) * 2.0 * Degrees);
        }

        /// The turn `t` of the way from `a` to `b`, the short way, at an even speed, with
        /// `t` held from 0 to 1: `Quat.Slerp` rounded to `float`.
        public static Quaternion Slerp(Quaternion a, Quaternion b, float t) => SlerpUnclamped(a, b, Mathf.Clamp01(t));
        /// The same, and on past either end.
        public static Quaternion SlerpUnclamped(Quaternion a, Quaternion b, float t)
        {
            // As the engine's: both made one long, the short way, a straight line between
            // two that are nearly the same, and the result made one long.
            double al = System.Math.Sqrt(0.0 + (double)a.x * a.x + (double)a.y * a.y + (double)a.z * a.z + (double)a.w * a.w);
            double bl = System.Math.Sqrt(0.0 + (double)b.x * b.x + (double)b.y * b.y + (double)b.z * b.z + (double)b.w * b.w);
            bool whole = al > 0.0 && !double.IsInfinity(al) && !double.IsNaN(al), other = bl > 0.0 && !double.IsInfinity(bl) && !double.IsNaN(bl);
            double ax = whole ? a.x / al : 0.0, ay = whole ? a.y / al : 0.0, az = whole ? a.z / al : 0.0, aw = whole ? a.w / al : 1.0;
            double bx = other ? b.x / bl : 0.0, by = other ? b.y / bl : 0.0, bz = other ? b.z / bl : 0.0, bw = other ? b.w / bl : 1.0;
            double cos = 0.0 + ax * bx + ay * by + az * bz + aw * bw;
            if (cos < 0.0) (bx, by, bz, bw, cos) = (-bx, -by, -bz, -bw, -cos);
            double from, to;
            if (cos > 0.9995) (from, to) = (1.0 - (double)t, t);
            else
            {
                double angle = Maths.Acos(cos), sin = Maths.Sin(angle);
                (from, to) = (Maths.Sin((1.0 - (double)t) * angle) / sin, Maths.Sin((double)t * angle) / sin);
            }
            double x = ax * from + bx * to, y = ay * from + by * to, z = az * from + bz * to, w = aw * from + bw * to;
            double length = System.Math.Sqrt(0.0 + x * x + y * y + z * z + w * w);
            return length > 0.0 && !double.IsInfinity(length) && !double.IsNaN(length) ? Rounded(x / length, y / length, z / length, w / length) : identity;
        }

        /// Number by number from `a` to `b` the short way, made one long, with `t` held from 0 to 1.
        public static Quaternion Lerp(Quaternion a, Quaternion b, float t) => LerpUnclamped(a, b, Mathf.Clamp01(t));
        /// The same, and on past either end.
        public static Quaternion LerpUnclamped(Quaternion a, Quaternion b, float t)
        {
            float side = Dot(a, b) < 0f ? -1f : 1f;
            return new Quaternion(a.x + (b.x * side - a.x) * t, a.y + (b.y * side - a.y) * t, a.z + (b.z * side - a.z) * t, a.w + (b.w * side - a.w) * t).normalized;
        }

        /// `from` turned towards `to` by no more than `maxDegreesDelta`.
        public static Quaternion RotateTowards(Quaternion from, Quaternion to, float maxDegreesDelta)
        {
            float angle = Angle(from, to);
            return angle == 0f ? to : SlerpUnclamped(from, to, Mathf.Min(1f, maxDegreesDelta / angle));
        }

        /// The same turn with its four numbers one long together; no turn for nothing.
        public static Quaternion Normalize(Quaternion q) => q.normalized;
        /// The same turn with its four numbers one long together; no turn for nothing.
        public readonly Quaternion normalized
        {
            get
            {
                float length = System.MathF.Sqrt(Dot(this, this));
                return length > 0f ? new Quaternion(x / length, y / length, z / length, w / length) : identity;
            }
        }

        /// The turn as degrees about x, y and z, each from 0 up to 360: what `Euler` is
        /// given to make it again.
        public readonly Vector3 eulerAngles
        {
            get
            {
                double qx = x, qy = y, qz = z, qw = w;
                double sinX = -2.0 * (qy * qz - qw * qx);
                double ex, ey, ez;
                if (System.Math.Abs(sinX) > 0.9999999)
                {
                    // Looking straight up or down: the turn about z is taken as none.
                    ex = sinX > 0.0 ? 90.0 : -90.0;
                    ey = Maths.Atan2(-2.0 * (qx * qz - qw * qy), 1.0 - 2.0 * (qy * qy + qz * qz)) * Degrees;
                    ez = 0.0;
                }
                else
                {
                    ex = Maths.Asin(sinX) * Degrees;
                    ey = Maths.Atan2(2.0 * (qx * qz + qw * qy), 1.0 - 2.0 * (qx * qx + qy * qy)) * Degrees;
                    ez = Maths.Atan2(2.0 * (qx * qy + qw * qz), 1.0 - 2.0 * (qx * qx + qz * qz)) * Degrees;
                }
                return new Vector3(Turned(ex), Turned(ey), Turned(ez));
            }
        }
        static float Turned(double degrees)
        {
            float angle = (float)degrees;
            if (angle < 0f) angle += 360f;
            return angle >= 360f ? angle - 360f : angle;
        }

        /// The turn as an angle in degrees about an axis one long.
        public readonly void ToAngleAxis(out float angle, out Vector3 axis)
        {
            Quaternion q = normalized;
            double under = System.Math.Sqrt(1.0 - (double)q.w * q.w);
            angle = (float)(2.0 * Maths.Acos(q.w) * Degrees);
            axis = under < 0.000001 ? Vector3.right : new Vector3((float)(q.x / under), (float)(q.y / under), (float)(q.z / under));
        }

        /// Turning by `b`, then by `a`, as one turn.
        public static Quaternion operator *(Quaternion a, Quaternion b) => new Quaternion(
            a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
            a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
            a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
            a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z);

        /// A vector turned by a turn that is one long.
        public static Vector3 operator *(Quaternion q, Vector3 v)
        {
            // v + 2w(u × v) + 2 u × (u × v), where u is the turn's (x, y, z).
            float cx = q.y * v.z - q.z * v.y, cy = q.z * v.x - q.x * v.z, cz = q.x * v.y - q.y * v.x;
            float dx = q.y * cz - q.z * cy, dy = q.z * cx - q.x * cz, dz = q.x * cy - q.y * cx;
            return new Vector3(v.x + 2f * (q.w * cx + dx), v.y + 2f * (q.w * cy + dy), v.z + 2f * (q.w * cz + dz));
        }

        /// As good as the same turn.
        public static bool operator ==(Quaternion a, Quaternion b) => Dot(a, b) > 0.999999f;
        public static bool operator !=(Quaternion a, Quaternion b) => !(a == b);

        /// As the engine's numbers, for `Quat` and `World.Place`: nothing is lost.
        public static implicit operator (double X, double Y, double Z, double W)(Quaternion q) => (q.x, q.y, q.z, q.w);
        /// From the engine's numbers, each rounded to a `float`.
        public static explicit operator Quaternion((double X, double Y, double Z, double W) q) => new Quaternion((float)q.X, (float)q.Y, (float)q.Z, (float)q.W);

        /// Exactly equal, number for number.
        public readonly bool Equals(Quaternion other) => x == other.x && y == other.y && z == other.z && w == other.w;
        public override readonly bool Equals(object? other) => other is Quaternion turn && Equals(turn);
        public override readonly int GetHashCode() => x.GetHashCode() ^ (y.GetHashCode() << 2) ^ (z.GetHashCode() >> 2) ^ (w.GetHashCode() >> 1);
        public override readonly string ToString() => $"({x:F5}, {y:F5}, {z:F5}, {w:F5})";
    }
}
