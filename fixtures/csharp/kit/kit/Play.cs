// The kit for code brought from another engine: chance, time, and sequences that wait.
//
// Each keeps what it knows in the world, so a snapshot, a restore, a rollback and a replay
// hold it. `Random` draws from the game's own seeded source (`World.Random`). A `Clock`
// and a `Sequence` are a few whole numbers in the struct the script keeps (`[State]`),
// never a static field: a static is not put back with the game.
namespace Coldwave.Kit
{
    /// Chance from the game's seeded source: the same draws on every machine and every
    /// replay, and other numbers than another engine's generator gives. The seed is the
    /// project file's `seed`; there is no `InitState`.
    public static class Random
    {
        /// From 0 up to 1. One draw.
        public static float value => (float)World.Random();
        /// A number from `minInclusive` up to `maxInclusive`. One draw.
        public static float Range(float minInclusive, float maxInclusive) => minInclusive + (maxInclusive - minInclusive) * value;
        /// A whole number from `minInclusive` up to but not `maxExclusive`; `minInclusive`
        /// when there is none. One draw, or none.
        public static int Range(int minInclusive, int maxExclusive)
            => maxExclusive > minInclusive ? World.Random(minInclusive, maxExclusive - 1) : minInclusive;
        /// A point in the circle one across at nothing, any as likely as another. Two draws.
        public static Vector2 insideUnitCircle
        {
            get
            {
                float angle = value * 2f * Mathf.PI, far = Mathf.Sqrt(value);
                return new Vector2(Mathf.Cos(angle) * far, Mathf.Sin(angle) * far);
            }
        }
        /// A direction one long, any as likely as another. Two draws.
        public static Vector3 onUnitSphere
        {
            get
            {
                float z = value * 2f - 1f, angle = value * 2f * Mathf.PI, far = Mathf.Sqrt(Mathf.Max(0f, 1f - z * z));
                return new Vector3(Mathf.Cos(angle) * far, Mathf.Sin(angle) * far, z);
            }
        }
        /// A point in the ball one across at nothing, any as likely as another. Three draws.
        public static Vector3 insideUnitSphere => onUnitSphere * (float)Maths.Cbrt(value);
        /// A turn, any as likely as another. Three draws.
        public static Quaternion rotation
        {
            get
            {
                float u = value, a = value * 2f * Mathf.PI, b = value * 2f * Mathf.PI;
                float near = Mathf.Sqrt(1f - u), far = Mathf.Sqrt(u);
                return new Quaternion(near * Mathf.Sin(a), near * Mathf.Cos(a), far * Mathf.Sin(b), far * Mathf.Cos(b));
            }
        }
    }

    /// The game's time, counted in steps and kept with the game: a field of the `[State]`
    /// struct. At the top of `Step`: `Clock Time = game.Clock.Tick(dt);`, and
    /// `Time.deltaTime`, `Time.time` and `Time.frameCount` then read as they did.
    [FusionCompile]
    public struct Clock
    {
        /// How many steps were counted.
        public int frameCount;
        /// The step's seconds: `Step`'s `dt`.
        public float deltaTime;

        /// Counts a step of `dt` seconds, and gives the clock as it now stands.
        public Clock Tick(float dt)
        {
            frameCount++;
            deltaTime = dt;
            return this;
        }

        /// Seconds since the clock began: the steps times the step, worked out as a
        /// `double`, so it does not drift as a sum of `float`s does.
        public readonly float time => (float)timeAsDouble;
        /// The same, as a `double`.
        public readonly double timeAsDouble => frameCount * (double)deltaTime;
        /// The step's seconds: every step is a fixed one here.
        public readonly float fixedDeltaTime => deltaTime;
        /// `deltaTime`: nothing scales a game's time here.
        public readonly float unscaledDeltaTime => deltaTime;
        /// `time`: nothing scales a game's time here.
        public readonly float unscaledTime => time;

        /// How many steps `seconds` are at `dt` seconds a step: the next whole number at
        /// or above, a ten-thousandth of a step forgiven, so a half second at sixty steps a
        /// second is 30 and never 31. One division of the two numbers given as `double`s,
        /// the same everywhere.
        public static int Steps(float seconds, float dt)
        {
            if (!(seconds > 0f) || !(dt > 0f)) return 0;
            return (int)System.Math.Ceiling((double)seconds / dt - 0.0001);
        }
    }

    /// A sequence that waits, with where it has got to kept as three whole numbers: a field
    /// of the `[State]` struct, where a snapshot, a restore and a rollback hold it. The
    /// other way is a coroutine, `Coroutine.Start`, which the world keeps where it stopped.
    ///
    /// Each step, between `Begin()` and `End()`, the stages are written in order, and each
    /// is run when the sequence has got to it:
    ///
    ///     ref Sequence s = ref game.Intro;      // started somewhere with s.Start()
    ///     s.Begin();
    ///     if (s.Do()) Open();                   // once
    ///     s.Wait(30);                           // 30 steps
    ///     if (s.During(60)) Fade(s.T(60));      // each step of 60, T from above 0 to 1
    ///     s.WaitSeconds(0.5f, dt);
    ///     s.WaitUntil(game.Score > 3);
    ///     if (s.Do()) Close();
    ///     if (s.End()) { /* it has just ended */ }
    ///
    /// The stages are counted by the order they are called in, so every step calls the
    /// same ones in the same order: a stage inside an `if` that changes is another
    /// sequence's stage the step it does. A condition given to `WaitUntil` is worked out
    /// every step, also before the sequence has got there.
    [FusionCompile]
    public struct Sequence
    {
        /// The stage it has got to, counted from 1; 0 when it is not running.
        public int Stage;
        /// How many steps it has been at that stage.
        public int Waited;
        /// Which stage this step's calls have counted to: `Begin` puts it back to 0.
        public int At;

        /// Whether it is running.
        public readonly bool Running => Stage > 0;

        /// Starts it at its first stage, also when it was running.
        public void Start() { Stage = 1; Waited = 0; }
        /// Stops it where it is.
        public void Stop() { Stage = 0; Waited = 0; }

        /// Before the stages, each step.
        public void Begin() => At = 0;
        /// After the stages, each step. True in the step the last stage was passed, after
        /// which it is not running; `Start()` there runs it again from the next step.
        public bool End()
        {
            if (Stage <= At) return false;
            Stop();
            return true;
        }

        bool Passed()
        {
            Stage++;
            Waited = 0;
            return true;
        }

        /// A stage that is done at once: true once, the step the sequence gets to it.
        public bool Do() => ++At == Stage && Passed();
        /// A stage that waits `steps` steps: true once, in the step the wait is over, and
        /// what follows it runs in that same step.
        public bool Wait(int steps)
        {
            if (++At != Stage) return false;
            if (Waited >= steps) return Passed();
            Waited++;
            return false;
        }
        /// `Wait` of the steps that `seconds` are at `dt` seconds a step (`Clock.Steps`).
        public bool WaitSeconds(float seconds, float dt) => Wait(Clock.Steps(seconds, dt));
        /// A stage that waits until `now` is true: true once, in the step it is.
        public bool WaitUntil(bool now)
        {
            if (++At != Stage) return false;
            if (now) return Passed();
            Waited++;
            return false;
        }
        /// A stage that waits while `now` is true.
        public bool WaitWhile(bool now) => WaitUntil(!now);
        /// A stage that lasts `steps` steps: true in each of them, and what follows it
        /// runs the step after the last.
        public bool During(int steps)
        {
            if (++At != Stage) return false;
            if (Waited >= steps) { Passed(); return false; }
            Waited++;
            return true;
        }
        /// How far through a stage of `steps` steps it is, from above 0 to 1 at its last
        /// step: for the body of `During`.
        public readonly float T(int steps) => steps > 0 ? Mathf.Clamp01(Waited / (float)steps) : 1f;
    }
}
