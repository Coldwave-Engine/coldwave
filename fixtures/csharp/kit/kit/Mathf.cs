// The kit for code brought from another engine: the float maths under their familiar names.
//
// Every one is the same number on every machine. What is a few of `+ - * /`, a comparison
// or a square root is written out here in `float`, which every chip computes to the last
// bit. What no two systems compute alike (the sine and its kin, the powers and the
// logarithms) is the engine's own routine, `Maths`, of the `float` as a `double` and
// rounded back once: `(float)Maths.Sin(x)`.
//
// So a result is this engine's on every target, and the bits of a Luau script's
// `math.sin` rounded to a `float`. It is not promised to be another engine's last digit:
// there `Pow(2f, 0.5f)` is whatever that machine's library gives.
//
// A file of the kit is the game's own once it is in the game's folder (`frost add kit`),
// named under `libraries` like any library of the game's.
namespace Coldwave.Kit
{
    /// The float maths, by the names another engine gives them.
    [FusionCompile]
    public static class Mathf
    {
        /// The circle's number, as a `float`.
        public const float PI = 3.14159274f;
        /// What a number of degrees is multiplied by to be radians.
        public const float Deg2Rad = 0.0174532924f;
        /// What a number of radians is multiplied by to be degrees.
        public const float Rad2Deg = 57.29578f;
        /// The smallest `float` above nothing.
        public const float Epsilon = 1.401298E-45f;
        /// More than any number.
        public const float Infinity = float.PositiveInfinity;
        /// Less than any number.
        public const float NegativeInfinity = float.NegativeInfinity;

        /// The sine of an angle in radians.
        public static float Sin(float f) => (float)Maths.Sin(f);
        /// The cosine of an angle in radians.
        public static float Cos(float f) => (float)Maths.Cos(f);
        /// The tangent of an angle in radians.
        public static float Tan(float f) => (float)Maths.Tan(f);
        /// The angle in radians whose sine is `f`.
        public static float Asin(float f) => (float)Maths.Asin(f);
        /// The angle in radians whose cosine is `f`.
        public static float Acos(float f) => (float)Maths.Acos(f);
        /// The angle in radians whose tangent is `f`.
        public static float Atan(float f) => (float)Maths.Atan(f);
        /// The angle in radians from the x axis to the point (`x`, `y`).
        public static float Atan2(float y, float x) => (float)Maths.Atan2(y, x);
        /// The square root: every machine's own, which is the same to the last bit.
        public static float Sqrt(float f) => System.MathF.Sqrt(f);
        /// `f` to the power `p`.
        public static float Pow(float f, float p) => (float)Maths.Pow(f, p);
        /// e to the power `power`.
        public static float Exp(float power) => (float)Maths.Exp(power);
        /// The natural logarithm.
        public static float Log(float f) => (float)Maths.Log(f);
        /// The logarithm of `f` to the base `p`.
        public static float Log(float f, float p) => (float)(Maths.Log(f) / Maths.Log(p));
        /// The logarithm to the base 10.
        public static float Log10(float f) => (float)Maths.Log10(f);

        /// `f` without its sign.
        public static float Abs(float f) => System.MathF.Abs(f);
        /// `value` without its sign.
        public static int Abs(int value) => value < 0 ? -value : value;
        /// 1 for nothing and more, -1 for less: nothing is 1 here, where `Maths.Sign` gives 0.
        public static float Sign(float f) => f >= 0f ? 1f : -1f;

        /// The smaller of two.
        public static float Min(float a, float b) => a < b ? a : b;
        /// The smallest of three.
        public static float Min(float a, float b, float c) => Min(Min(a, b), c);
        /// The smaller of two.
        public static int Min(int a, int b) => a < b ? a : b;
        /// The smallest of three.
        public static int Min(int a, int b, int c) => Min(Min(a, b), c);
        /// The larger of two.
        public static float Max(float a, float b) => a > b ? a : b;
        /// The largest of three.
        public static float Max(float a, float b, float c) => Max(Max(a, b), c);
        /// The larger of two.
        public static int Max(int a, int b) => a > b ? a : b;
        /// The largest of three.
        public static int Max(int a, int b, int c) => Max(Max(a, b), c);

        /// `value`, or `min` when it is under it, or `max` when it is over it.
        public static float Clamp(float value, float min, float max) => value < min ? min : value > max ? max : value;
        /// `value`, or `min` when it is under it, or `max` when it is over it.
        public static int Clamp(int value, int min, int max) => value < min ? min : value > max ? max : value;
        /// `value` held from 0 to 1.
        public static float Clamp01(float value) => value < 0f ? 0f : value > 1f ? 1f : value;

        /// The whole number at or below `f`.
        public static float Floor(float f) => System.MathF.Floor(f);
        /// The whole number at or above `f`.
        public static float Ceil(float f) => System.MathF.Ceiling(f);
        /// The nearest whole number, a half going to the even one: 2.5 is 2, 3.5 is 4.
        public static float Round(float f) => System.MathF.Round(f);
        /// `Floor` as an `int`.
        public static int FloorToInt(float f) => (int)System.MathF.Floor(f);
        /// `Ceil` as an `int`.
        public static int CeilToInt(float f) => (int)System.MathF.Ceiling(f);
        /// `Round` as an `int`.
        public static int RoundToInt(float f) => (int)System.MathF.Round(f);

        /// From `a` to `b` by `t`, with `t` held from 0 to 1.
        public static float Lerp(float a, float b, float t) => a + (b - a) * Clamp01(t);
        /// From `a` to `b` by `t`, and on past either end.
        public static float LerpUnclamped(float a, float b, float t) => a + (b - a) * t;
        /// How far `value` is from `a` to `b`, from 0 to 1: what `Lerp` is given to get it back.
        public static float InverseLerp(float a, float b, float value) => a != b ? Clamp01((value - a) / (b - a)) : 0f;
        /// `current` moved towards `target` by no more than `maxDelta`.
        public static float MoveTowards(float current, float target, float maxDelta)
            => Abs(target - current) <= maxDelta ? target : current + Sign(target - current) * maxDelta;
        /// From `from` to `to` by `t` held from 0 to 1, on a curve that starts and ends level.
        public static float SmoothStep(float from, float to, float t)
        {
            t = Clamp01(t);
            t = -2f * t * t * t + 3f * t * t;
            return to * t + from * (1f - t);
        }
        /// `t` wrapped into 0 up to `length`, also when it is below nothing.
        public static float Repeat(float t, float length) => Clamp(t - Floor(t / length) * length, 0f, length);
        /// `t` going up to `length` and back down to 0, over and over.
        public static float PingPong(float t, float length)
        {
            t = Repeat(t, length * 2f);
            return length - Abs(t - length);
        }

        /// The shortest way from one angle to another in degrees, from -180 to 180.
        public static float DeltaAngle(float current, float target)
        {
            float delta = Repeat(target - current, 360f);
            return delta > 180f ? delta - 360f : delta;
        }
        /// From angle `a` to angle `b` in degrees the short way, with `t` held from 0 to 1.
        public static float LerpAngle(float a, float b, float t) => a + DeltaAngle(a, b) * Clamp01(t);
        /// An angle in degrees moved towards another, the short way, by no more than `maxDelta`.
        public static float MoveTowardsAngle(float current, float target, float maxDelta)
        {
            float delta = DeltaAngle(current, target);
            if (-maxDelta < delta && delta < maxDelta) return target;
            return MoveTowards(current, current + delta, maxDelta);
        }

        /// Whether two are as good as equal: within a millionth of the larger.
        public static bool Approximately(float a, float b) => Abs(b - a) < Max(0.000001f * Max(Abs(a), Abs(b)), Epsilon * 8f);

        /// `current` eased towards `target` like a spring that never overshoots, reaching it
        /// in about `smoothTime` seconds; `currentVelocity` is the caller's to keep between
        /// steps. `deltaTime` is given: the step's `dt`.
        public static float SmoothDamp(float current, float target, ref float currentVelocity, float smoothTime, float maxSpeed, float deltaTime)
        {
            smoothTime = Max(0.0001f, smoothTime);
            float omega = 2f / smoothTime, x = omega * deltaTime;
            float decay = 1f / (1f + x + 0.48f * x * x + 0.235f * x * x * x);
            float most = maxSpeed * smoothTime, goal = target;
            float change = Clamp(current - target, -most, most);
            target = current - change;
            float carried = (currentVelocity + omega * change) * deltaTime;
            currentVelocity = (currentVelocity - omega * carried) * decay;
            float result = target + (change + carried) * decay;
            // Past the goal: stop on it.
            if ((goal - current > 0f) == (result > goal))
            {
                result = goal;
                currentVelocity = (result - goal) / deltaTime;
            }
            return result;
        }

        /// A colour's part as light adds up, from how a screen stores it (sRGB).
        public static float GammaToLinearSpace(float value)
            => value <= 0.04045f ? value / 12.92f : Pow((value + 0.055f) / 1.055f, 2.4f);
        /// A colour's part as a screen stores it (sRGB), from how light adds up.
        public static float LinearToGammaSpace(float value)
            => value <= 0.0031308f ? value * 12.92f : 1.055f * Pow(value, 1f / 2.4f) - 0.055f;

        /// Whether a whole number is a power of two.
        public static bool IsPowerOfTwo(int value) => value > 0 && (value & (value - 1)) == 0;
        /// The power of two at or above a whole number.
        public static int NextPowerOfTwo(int value)
        {
            int power = 1;
            while (power < value && power < 1073741824) power *= 2;
            return power;
        }
    }
}
