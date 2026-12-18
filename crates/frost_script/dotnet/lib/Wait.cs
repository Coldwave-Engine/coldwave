// What a coroutine waits for (`lib/Coroutine.cs`): `yield return Wait.Steps(30);`,
// `yield return Wait.Seconds(0.5f);`. Under Fusion no `Wait` is made: the walk reads the
// call in the `yield return` itself (`Fusion.Coroutines.cs`, `Waiting`).
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote.
namespace Coldwave
{
    /// What a coroutine waits for: `yield return Wait.Steps(30);`, `yield return Wait.Seconds(0.5f);`.
    /// `yield return null;` waits for the next step.
    public sealed class Wait
    {
        /// What it waits for as a number: a whole number of steps, at least 1, or the
        /// seconds below 0.
        internal readonly float Asked;

        Wait(float asked) => Asked = asked;

        /// Until the `steps`-th step from now: 1 is the next step, and so is less than 1.
        public static Wait Steps(int steps) => new Wait(Asking(steps));

        /// Until the steps that `seconds` are at the step's `dt` have passed (`Coroutine.Steps`),
        /// at least the next step.
        public static Wait Seconds(float seconds) => new Wait(Asking(seconds));

        internal static float Asking(int steps) => steps < 1 ? 1f : steps;
        internal static float Asking(float seconds) => seconds > 0f ? -seconds : 1f;
    }
}
