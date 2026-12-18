// Coroutines: a method that returns `IEnumerator` and has `yield return` in it, which
// spreads work over steps, run by the engine as `Coroutine.Start` asks. Where each has got
// to is kept in the world: the static fields below are kept as every `[FusionCompile]`
// class's are (`Fusion.Kept.cs`, `fusion/kept.rs`), and a coroutine in them is kept as where
// it stopped and what it will read again (`Fusion.Coroutines.cs`). So a snapshot, a seek and
// a rollback put back every coroutine where it was, on every route.
//
// - `Coroutine.Start` runs the coroutine at once, up to its first `yield`, and keeps it if
//   it has not ended.
// - After the script's `Step` returns, in the same step, the kept ones whose wait is over
//   are resumed in the order they were started: `yield return null` the next step,
//   `Wait.Steps(n)` the n-th step from now, `Wait.Seconds(s)` the steps `s` are at the
//   step's `dt`, worked out the first step after it. One started meanwhile is first
//   resumed the step after, and so is one started in the step or a scene's start.
// - It ends at the end of its body, at `yield break`, or by `Stop` or `StopAll`.
//
// A wait is kept as the pass it is due in, in a heap by that pass and then the order the
// coroutines were kept in, as `Awaits` keeps a job's: a pass in which nothing is due is one
// comparison, and a coroutine that sleeps costs nothing until it is due.
//
// Under Fusion, `Next` is the coroutine's own code, compiled to a state machine (the walk
// writes it `(call coroutine.next ...)`); under .NET it is .NET's iterator.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script
// as it compiles, as one the engine wrote. Its static fields are kept only in a script
// that has a coroutine.
namespace Coldwave
{
    using System.Collections;
    using System.Collections.Generic;

    /// Whether a coroutine or a job ran since what the static fields hold was last handed to
    /// the world (`Fusion.Kept.cs`, `Keep`): only a run of its frame changes a frame. Written by
    /// `Coroutine.Next` and `Awaits.Next` alone, whose bodies are .NET's (Fusion has the
    /// frame's own `next` there), and kept by no route.
    internal static class Resumes
    {
        internal static bool Since;
    }

    /// The coroutines of a script.
    [FusionCompile]
    public static class Coroutine
    {
        // Each kept coroutine by its place: itself, the number `Start` gave it (0: the place
        // is free), and what it waits for: the pass it is due in, or the seconds asked (below
        // 0) until the first pass after it asked counts them.
        static readonly List<IEnumerator?> running = new List<IEnumerator?>();
        static readonly List<int> numbers = new List<int>();
        static readonly List<float> waits = new List<float>();
        // How many numbers `Start` has given, and how many of `later` a pass counts (those
        // asked before the last pass ended: one asked since is counted by the pass after).
        static int made, settled;
        // How many passes have ended since the count last began again from 0 (each time it
        // reaches `Again`, so that a pass a wait is due in is a whole number a `float` holds).
        // -1 in a world kept before the field was (the readers put that run back so, as the
        // walk's numbers had no place for it): its waits were then the passes left.
        static int passes;
        const int Again = 1 << 22;
        // The places let go, the last let go taken first; the places waiting for a pass, a
        // heap by (pass, rank); and those waiting for seconds, in the order asked. Every place
        // is in one of the three, but the one a pass is resuming. And each place's rank: how
        // many numbers `Start` had given when it was kept. One started while another starts
        // is kept first, so of two kept with the same count the one with the higher number
        // was kept first: the order kept, which a pass has always run them in. All empty in a
        // world kept before they were, whose places `Converted` sorts into them.
        static readonly List<int> free = new List<int>();
        static readonly List<int> order = new List<int>();
        static readonly List<int> later = new List<int>();
        static readonly List<int> ranks = new List<int>();

        /// Runs `routine`, a call of one of the script's coroutines, up to its first
        /// `yield`, and keeps it if it has not ended. Gives its number, from 1, for `Stop`
        /// and `Running`.
        public static int Start(IEnumerator routine)
        {
            Converted();
            int number = ++made;
            float asked = Next(routine);
            if (asked == 0f) return number;
            int slot;
            if (free.Count > 0)
            {
                slot = free[free.Count - 1];
                free.RemoveAt(free.Count - 1);
                running[slot] = routine;
                numbers[slot] = number;
                waits[slot] = asked;
                ranks[slot] = made;
            }
            else
            {
                slot = running.Count;
                running.Add(routine);
                numbers.Add(number);
                waits.Add(asked);
                ranks.Add(made);
            }
            // A coroutine started in a step or a pass is first seen by the pass after.
            if (asked > 0f) Due(slot, passes + 1 + asked);
            else later.Add(slot);
            return number;
        }

        /// Stops the coroutine `Start` gave this number: it is not resumed again.
        public static void Stop(int number)
        {
            if (number <= 0) return;
            for (int slot = 0; slot < numbers.Count; slot++)
                if (numbers[slot] == number) Drop(slot);
        }

        /// Stops every coroutine of the script.
        public static void StopAll()
        {
            for (int slot = 0; slot < numbers.Count; slot++)
                if (numbers[slot] != 0) Drop(slot);
        }

        /// Whether the coroutine `Start` gave this number is kept and not stopped.
        public static bool Running(int number)
        {
            if (number <= 0) return false;
            for (int slot = 0; slot < numbers.Count; slot++)
                if (numbers[slot] == number) return true;
            return false;
        }

        // A coroutine stopped: out of the heap or of `later`, and its place let go.
        static void Drop(int slot)
        {
            Converted();
            numbers[slot] = 0;
            running[slot] = null;
            int at = order.IndexOf(slot);
            if (at >= 0) Remove(at);
            else
            {
                at = later.IndexOf(slot);
                if (at >= 0)
                {
                    later.RemoveAt(at);
                    if (at < settled) settled--;
                }
            }
            free.Add(slot);
        }

        /// The engine's, after the script's `Step`: resumes each coroutine whose wait is over.
        public static void Pass(float dt)
        {
            Converted();
            // This pass is the one after the `passes` that have ended.
            int now = passes + 1;
            // Seconds asked before the last pass ended are counted in passes now, at this `dt`
            // (one due already runs in this pass, among the others by its number).
            if (settled > 0)
            {
                for (int i = 0; i < settled; i++)
                {
                    int slot = later[i];
                    float due = passes + (float)Steps(-waits[slot], dt);
                    Due(slot, due < now ? now : due);
                }
                later.RemoveRange(0, settled);
                settled = 0;
            }
            // The due come off the heap in the order kept: every pass still waited for is
            // `now` or later. The one resumed stays on top while it runs, as nothing it starts or
            // asks is due before it, so `Drop` finds it there when it stops itself.
            while (order.Count > 0 && waits[order[0]] <= now)
            {
                int slot = order[0], number = numbers[slot];
                float asked = Next(running[slot]!);
                // It may have stopped itself.
                if (numbers[slot] != number) continue;
                if (asked > 0f)
                {
                    waits[slot] = passes + 1 + asked;
                    Down(0);
                    continue;
                }
                Remove(0);
                if (asked == 0f)
                {
                    numbers[slot] = 0;
                    running[slot] = null;
                    free.Add(slot);
                }
                else
                {
                    waits[slot] = asked;
                    later.Add(slot);
                }
            }
            settled = later.Count;
            passes++;
            if (passes < Again) return;
            passes = 0;
            // Each pass waited for is lowered by as much, every one of them: the heap's order stays.
            for (int i = 0; i < order.Count; i++) waits[order[i]] = waits[order[i]] - Again;
        }

        // The heap of places waiting for a pass, by (pass, the order kept).
        static bool Before(int a, int b)
        {
            float x = waits[a], y = waits[b];
            if (x != y) return x < y;
            int r = ranks[a], q = ranks[b];
            return r < q || (r == q && numbers[a] > numbers[b]);
        }

        static void Due(int slot, float at)
        {
            waits[slot] = at;
            order.Add(slot);
            Up(order.Count - 1);
        }

        static void Up(int i)
        {
            int slot = order[i];
            while (i > 0)
            {
                int parent = (i - 1) / 2;
                if (!Before(slot, order[parent])) break;
                order[i] = order[parent];
                i = parent;
            }
            order[i] = slot;
        }

        static void Down(int i)
        {
            int slot = order[i], count = order.Count;
            while (true)
            {
                int least = 2 * i + 1;
                if (least >= count) break;
                if (least + 1 < count && Before(order[least + 1], order[least])) least++;
                if (!Before(order[least], slot)) break;
                order[i] = order[least];
                i = least;
            }
            order[i] = slot;
        }

        static void Remove(int at)
        {
            int last = order.Count - 1, moved = order[last];
            order.RemoveAt(last);
            if (at == last) return;
            order[at] = moved;
            if (at > 0 && Before(moved, order[(at - 1) / 2])) Up(at);
            else Down(at);
        }

        /// A world kept before the heap was: its places are sorted into `free`, `order` and
        /// `later`. And one kept before `passes` was: its waits counted the passes left from
        /// the pass that came next, and one started since that pass from the pass after.
        /// Each kept coroutine of those worlds was at a place of its own, in the order kept,
        /// the settled first.
        static void Converted()
        {
            if (passes >= 0 && running.Count == free.Count + order.Count + later.Count) return;
            bool counted = passes >= 0;
            if (!counted) passes = 0;
            int unsettled = 0;
            for (int slot = 0; slot < running.Count; slot++) ranks.Add(slot);
            for (int slot = 0; slot < running.Count; slot++)
            {
                if (numbers[slot] == 0) free.Add(slot);
                else if (waits[slot] > 0f)
                {
                    // Due in the next pass at the soonest, which then runs all that are due by number.
                    float due = counted || slot < settled ? waits[slot] : waits[slot] + 1f;
                    Due(slot, due < passes + 1 ? passes + 1 : due);
                }
                else
                {
                    later.Add(slot);
                    if (slot >= settled) unsettled++;
                }
            }
            settled = later.Count - unsettled;
        }

        /// How many steps `seconds` are at `dt` seconds a step: the next whole number at or
        /// above, a ten-thousandth of a step forgiven, so a half second at sixty steps a
        /// second is 30 and never 31. One division of the two as `double`s, the same everywhere.
        public static int Steps(float seconds, float dt)
        {
            if (!(seconds > 0f) || !(dt > 0f)) return 0;
            return (int)System.Math.Ceiling((double)seconds / dt - 0.0001);
        }

        /// Runs `routine` up to its next `yield`: 0 when it ended, else what it waits for,
        /// as `Wait` says it. A `yield return` of anything but `null` or a `Wait` is refused
        /// as the script compiles (CW108).
        static float Next(IEnumerator routine)
        {
            Resumes.Since = true;
            if (!routine.MoveNext()) return 0f;
            return routine.Current is Wait wait ? wait.Asked : 1f;
        }
#if FROST_JIT

        /// One script's own of the fields above, while another runs (`lib/ScriptOwn.cs`).
        internal sealed class Held
        {
            readonly List<IEnumerator?> running = new List<IEnumerator?>();
            readonly List<int> numbers = new List<int>();
            readonly List<float> waits = new List<float>();
            int made, settled, passes;
            readonly List<int> free = new List<int>(), order = new List<int>(), later = new List<int>(), ranks = new List<int>();

            internal void Trade()
            {
                ScriptOwn.Trade(Coroutine.running, running);
                ScriptOwn.Trade(Coroutine.numbers, numbers);
                ScriptOwn.Trade(Coroutine.waits, waits);
                (Coroutine.made, made) = (made, Coroutine.made);
                (Coroutine.settled, settled) = (settled, Coroutine.settled);
                (Coroutine.passes, passes) = (passes, Coroutine.passes);
                ScriptOwn.Trade(Coroutine.free, free);
                ScriptOwn.Trade(Coroutine.order, order);
                ScriptOwn.Trade(Coroutine.later, later);
                ScriptOwn.Trade(Coroutine.ranks, ranks);
            }
        }
#endif
    }
}
