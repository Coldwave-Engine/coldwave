// Jobs: an `async` method of the script's that returns `Job` and waits with `await`, which
// spreads work over steps as a coroutine does, kept in the world where it waits on every
// route. The name `Job` is written
// only in this file, in `Fusion.Coroutines.cs` and in the reference.
//
// - Calling one starts it: it runs at once up to its first `await` of what has not happened
//   yet, and gives back its `Job`. An `await` of what has happened goes on at once.
// - It waits for the step-based waits a coroutine has (`await Wait.Steps(n)`,
//   `await Wait.Seconds(s)`, the same arithmetic as `Coroutine`), for another job
//   (`await other`), and for `Job.All(a, b)` and `Job.Any(a, b)`, each as a statement.
// - After the script's `Step` and its coroutines, in the same step, the jobs whose wait is
//   over go on: while one is ready, the ready job with the lowest number (the order they
//   were started in) goes on to its next `await` or its end. A job that ends makes those
//   that wait for it ready in the same pass; one started meanwhile runs at once to its first
//   `await`. A wait asked in `Step` is counted as a coroutine's is: `Wait.Steps(1)` goes on
//   in the next step's pass.
// - It ends at the end of its body or a `return`, by `Stop`, by `Job.StopAll`, or, given an
//   owner by `For(thing)`, when that thing is gone (looked at as each pass begins).
// - A throw inside it stops the step on its line, as a throw in a coroutine does.
//
// Where each waits is kept in the world: `Awaits`' static fields are kept as every
// `[FusionCompile]` class's are, and a job's frame as a coroutine is (`Fusion.Coroutines.cs`):
// where it stands and what it reads again. A wait is kept as when it is due, in a heap by
// that step and then the job's number, so a pass with nothing due is one comparison and a
// job that waits costs nothing until it is due; a job that waits for another is on that
// one's list of waiters, woken only when it ends.
//
// Under .NET a job is .NET's own async state machine, built by `JobBuilder`, whose
// continuations come to `Awaits` and never to .NET's scheduler; under Fusion the walk writes
// an `async` method as a coroutine (`fusion/resume.rs`) and `Awaits.Next` as its `next`.
//
// This file is kept in the generator as text (`Generator.cs`) and added to every script as it
// compiles, as one the engine wrote. `Awaits`' fields, and `Job`, are kept and compiled only
// in a script that has an `async` method.
namespace Coldwave
{
    using System.Collections.Generic;
    using System.Runtime.CompilerServices;

    /// An `async` method of the script's, started: `Job open = Open(door);`. Await it from
    /// another (`await open;`), stop it (`open.Stop()`), or ask whether it has ended (`open.Done`).
    [FusionCompile]
    [AsyncMethodBuilder(typeof(JobBuilder))]
    public struct Job
    {
        // Its number (from 1, in the order started; 0 for one that was over as it was made)
        // and its place among the jobs kept.
        internal int Id;
        internal int Slot;

        /// Whether it has ended: at its end, a `return`, `Stop`, or its owner gone.
        public bool Done => Awaits.Ended(this);

        /// Ends it where it waits: it is not resumed again, and what waits for it goes on.
        public void Stop() => Awaits.Stop(this);

        /// Gives it an owner: it is stopped in the first pass that finds `owner` gone. Gives back the same job.
        public Job For(Thing owner)
        {
            Awaits.Own(this, owner);
            return this;
        }

        /// A job that ends when both have ended.
        public static Job All(Job a, Job b) => Awaits.Gate(a, b, default, 2, true);

        /// A job that ends when all three have ended.
        public static Job All(Job a, Job b, Job c) => Awaits.Gate(a, b, c, 3, true);

        /// A job that ends when either has ended (when both end in one pass, the one that ended
        /// first in the pass's order; ask `Done` of each to know).
        public static Job Any(Job a, Job b) => Awaits.Gate(a, b, default, 2, false);

        /// A job that ends when one of the three has ended.
        public static Job Any(Job a, Job b, Job c) => Awaits.Gate(a, b, c, 3, false);

        /// Stops every job of the script.
        public static void StopAll() => Awaits.StopAll();
    }

    /// The jobs of a script, and the pass that resumes them (`Job`).
    [FusionCompile]
    public static class Awaits
    {
        // Each kept job: its frame (null for one made by `All` or `Any`, which has none), its
        // number (0: the place is free), how many of what it waits for are left (a gate's; 0
        // for a frame), and the first of the links of those waiting for it (-1: none).
        static readonly List<IAsyncStateMachine?> frames = new List<IAsyncStateMachine?>();
        static readonly List<int> ids = new List<int>();
        static readonly List<int> counts = new List<int>();
        static readonly List<int> firsts = new List<int>();
        // The places let go, the last let go taken first.
        static readonly List<int> free = new List<int>();
        // Who waits for a job: a link's waiter (place and number) and the next link (-1: none).
        static readonly List<int> linkSlots = new List<int>();
        static readonly List<int> linkIds = new List<int>();
        static readonly List<int> linkNexts = new List<int>();
        static readonly List<int> linksFree = new List<int>();
        // The waits, a heap by the pass each is due in and then the job's number.
        static readonly List<int> dueAts = new List<int>();
        static readonly List<int> dueSlots = new List<int>();
        static readonly List<int> dueIds = new List<int>();
        // Seconds asked in a step, before its pass says the step's length.
        static readonly List<int> laterSlots = new List<int>();
        static readonly List<int> laterIds = new List<int>();
        static readonly List<float> laterSeconds = new List<float>();
        // The jobs ready in this pass, a heap by number.
        static readonly List<int> readyIds = new List<int>();
        static readonly List<int> readySlots = new List<int>();
        // The jobs with an owner, in the order given: the job and the thing.
        static readonly List<int> ownedIds = new List<int>();
        static readonly List<int> ownedSlots = new List<int>();
        static readonly List<Thing> owners = new List<Thing>();
        // How many numbers have been given; how many passes have ended (the pass that runs, or
        // the next, is `now + 1`). And what the job that just stopped at an `await` waits for:
        // `asked` as `Wait` says it (above all numbers: a job, which `onSlot`, `onId` name).
        static int made, now, onSlot, onId;
        static float asked;

        const float OnJob = float.PositiveInfinity;

        /// Runs a job's frame, just made, up to its first `await` of what has not happened, and
        /// keeps it if it has not ended (`JobBuilder.Start`; under Fusion a call of an `async` method).
        internal static Job Start(IAsyncStateMachine frame)
        {
            int slot = Open(0);
            int id = ids[slot];
            Settle(slot, id, frame, Next(frame));
            return new Job { Id = id, Slot = slot };
        }

        /// Runs a frame up to its next `await` of what has not happened: 0 when it ended, else
        /// what it waits for. Under Fusion this is the frame's own `next` (`fusion/resume.rs`).
        static float Next(IAsyncStateMachine frame)
        {
            Resumes.Since = true;
            frame.MoveNext();
            return asked;
        }

        /// What an awaiter says as its job stops at an `await` (.NET; under Fusion the walk
        /// writes it beside the `await`): a wait, or another job.
        internal static void Waits(float wait) => asked = wait;

        internal static void On(Job job)
        {
            onSlot = job.Slot;
            onId = job.Id;
            asked = OnJob;
        }

        internal static bool Ended(Job job) => job.Id == 0 || ids[job.Slot] != job.Id;

        /// Whether `await job` stops: not when it has ended; else it waits for it (under Fusion,
        /// written by the walk where .NET's awaiter would say so).
        internal static bool Holds(Job job)
        {
            if (Ended(job)) return false;
            On(job);
            return true;
        }

        static int Open(int count)
        {
            int slot;
            if (free.Count > 0)
            {
                slot = free[free.Count - 1];
                free.RemoveAt(free.Count - 1);
            }
            else
            {
                slot = ids.Count;
                frames.Add(null);
                ids.Add(0);
                counts.Add(0);
                firsts.Add(-1);
            }
            ids[slot] = ++made;
            counts[slot] = count;
            return slot;
        }

        // Where a job's frame stopped: ended, or waiting for what it said.
        static void Settle(int slot, int id, IAsyncStateMachine frame, float wait)
        {
            int on = onSlot, onNumber = onId;
            onSlot = 0;
            onId = 0;
            asked = 0f;
            // It may have stopped itself.
            if (ids[slot] != id) return;
            if (wait == 0f)
            {
                End(slot);
                return;
            }
            frames[slot] = frame;
            if (wait == OnJob) Link(on, onNumber, slot, id);
            // In a step or in a pass alike, the n-th pass from the one that runs or is next.
            else if (wait > 0f) Due(now + 1 + (int)wait, slot, id);
            // Counted in steps when this pass ends, at its `dt`, as `Coroutine` counts them.
            else
            {
                laterSlots.Add(slot);
                laterIds.Add(id);
                laterSeconds.Add(-wait);
            }
        }

        // `slot`'s job ends: its place is let go, and each that waits for it is woken.
        static void End(int slot)
        {
            int link = firsts[slot];
            ids[slot] = 0;
            frames[slot] = null;
            counts[slot] = 0;
            firsts[slot] = -1;
            free.Add(slot);
            while (link >= 0)
            {
                int next = linkNexts[link];
                int waiter = linkSlots[link], number = linkIds[link];
                linksFree.Add(link);
                if (ids[waiter] == number)
                {
                    if (frames[waiter] != null) Ready(waiter, number);
                    else if (--counts[waiter] == 0) End(waiter);
                }
                link = next;
            }
        }

        static void Link(int slot, int id, int waiter, int number)
        {
            int link;
            if (linksFree.Count > 0)
            {
                link = linksFree[linksFree.Count - 1];
                linksFree.RemoveAt(linksFree.Count - 1);
                linkSlots[link] = waiter;
                linkIds[link] = number;
                linkNexts[link] = firsts[slot];
            }
            else
            {
                link = linkSlots.Count;
                linkSlots.Add(waiter);
                linkIds.Add(number);
                linkNexts.Add(firsts[slot]);
            }
            firsts[slot] = link;
        }

        internal static Job Gate(Job a, Job b, Job c, int given, bool all)
        {
            int left = (Ended(a) ? 0 : 1) + (Ended(b) ? 0 : 1) + (given > 2 && !Ended(c) ? 1 : 0);
            if (left == 0 || (!all && left < given)) return default;
            int slot = Open(all ? left : 1);
            int id = ids[slot];
            if (!Ended(a)) Link(a.Slot, a.Id, slot, id);
            if (!Ended(b)) Link(b.Slot, b.Id, slot, id);
            if (given > 2 && !Ended(c)) Link(c.Slot, c.Id, slot, id);
            return new Job { Id = id, Slot = slot };
        }

        internal static void Stop(Job job)
        {
            if (!Ended(job)) End(job.Slot);
        }

        internal static void StopAll()
        {
            for (int slot = 0; slot < ids.Count; slot++)
                if (ids[slot] != 0) End(slot);
            dueAts.Clear();
            dueSlots.Clear();
            dueIds.Clear();
            laterSlots.Clear();
            laterIds.Clear();
            laterSeconds.Clear();
            readyIds.Clear();
            readySlots.Clear();
            ownedIds.Clear();
            ownedSlots.Clear();
            owners.Clear();
        }

        internal static void Own(Job job, Thing owner)
        {
            if (Ended(job)) return;
            if (owner.Place <= 0)
                throw new System.ArgumentException("`Job.For` is given a thing made in this step or no thing: give a job an owner that is in the world (a thing `Spawn` made, from the next step)");
            ownedIds.Add(job.Id);
            ownedSlots.Add(job.Slot);
            owners.Add(owner);
        }

        /// The engine's, before `Pass` in a script that gives a job an owner (`For`): stops each
        /// job whose owner is gone, in the order they were given one. Apart, so that a script
        /// that gives none asks the engine nothing.
        public static void Owners()
        {
            int kept = 0;
            for (int i = 0; i < ownedIds.Count; i++)
            {
                int slot = ownedSlots[i], id = ownedIds[i];
                if (ids[slot] != id) continue;
                if (!World.Has(owners[i], ""))
                {
                    End(slot);
                    continue;
                }
                ownedIds[kept] = id;
                ownedSlots[kept] = slot;
                owners[kept] = owners[i];
                kept++;
            }
            while (ownedIds.Count > kept)
            {
                ownedIds.RemoveAt(ownedIds.Count - 1);
                ownedSlots.RemoveAt(ownedSlots.Count - 1);
                owners.RemoveAt(owners.Count - 1);
            }
        }

        /// The engine's, after the script's `Step` and its coroutines: resumes each job whose wait is over.
        public static void Pass(float dt)
        {
            while (dueAts.Count > 0 && dueAts[0] <= now + 1)
            {
                int slot = dueSlots[0], id = dueIds[0];
                PopDue();
                if (ids[slot] == id) Ready(slot, id);
            }
            while (readyIds.Count > 0)
            {
                int slot = readySlots[0], id = readyIds[0];
                PopReady();
                if (ids[slot] != id) continue;
                IAsyncStateMachine frame = frames[slot]!;
                Settle(slot, id, frame, Next(frame));
            }
            // Emptied only when it holds some: a list emptied changes (its count of changes), and
            // a pass with nothing to do writes nothing but `now`.
            if (laterSlots.Count > 0)
            {
                for (int i = 0; i < laterSlots.Count; i++) Due(now + 1 + Steps(laterSeconds[i], dt), laterSlots[i], laterIds[i]);
                laterSlots.Clear();
                laterIds.Clear();
                laterSeconds.Clear();
            }
            now++;
        }

        /// How many steps `seconds` are at `dt` seconds a step, as `Coroutine.Steps` counts them.
        static int Steps(float seconds, float dt)
        {
            if (!(seconds > 0f) || !(dt > 0f)) return 0;
            return (int)System.Math.Ceiling((double)seconds / dt - 0.0001);
        }

        // The heap of waits, by (pass, number).
        static bool Before(int a, int b) => dueAts[a] < dueAts[b] || (dueAts[a] == dueAts[b] && dueIds[a] < dueIds[b]);

        static void SwapDue(int a, int b)
        {
            int at = dueAts[a], slot = dueSlots[a], id = dueIds[a];
            dueAts[a] = dueAts[b];
            dueSlots[a] = dueSlots[b];
            dueIds[a] = dueIds[b];
            dueAts[b] = at;
            dueSlots[b] = slot;
            dueIds[b] = id;
        }

        static void Due(int at, int slot, int id)
        {
            dueAts.Add(at);
            dueSlots.Add(slot);
            dueIds.Add(id);
            int i = dueAts.Count - 1;
            while (i > 0 && Before(i, (i - 1) / 2))
            {
                SwapDue(i, (i - 1) / 2);
                i = (i - 1) / 2;
            }
        }

        static void PopDue()
        {
            int last = dueAts.Count - 1;
            SwapDue(0, last);
            dueAts.RemoveAt(last);
            dueSlots.RemoveAt(last);
            dueIds.RemoveAt(last);
            int i = 0;
            while (true)
            {
                int least = i, left = 2 * i + 1, right = left + 1;
                if (left < last && Before(left, least)) least = left;
                if (right < last && Before(right, least)) least = right;
                if (least == i) return;
                SwapDue(i, least);
                i = least;
            }
        }

        // The heap of jobs ready, by number.
        static void SwapReady(int a, int b)
        {
            int slot = readySlots[a], id = readyIds[a];
            readySlots[a] = readySlots[b];
            readyIds[a] = readyIds[b];
            readySlots[b] = slot;
            readyIds[b] = id;
        }

        static void Ready(int slot, int id)
        {
            readyIds.Add(id);
            readySlots.Add(slot);
            int i = readyIds.Count - 1;
            while (i > 0 && readyIds[i] < readyIds[(i - 1) / 2])
            {
                SwapReady(i, (i - 1) / 2);
                i = (i - 1) / 2;
            }
        }

        static void PopReady()
        {
            int last = readyIds.Count - 1;
            SwapReady(0, last);
            readyIds.RemoveAt(last);
            readySlots.RemoveAt(last);
            int i = 0;
            while (true)
            {
                int least = i, left = 2 * i + 1, right = left + 1;
                if (left < last && readyIds[left] < readyIds[least]) least = left;
                if (right < last && readyIds[right] < readyIds[least]) least = right;
                if (least == i) return;
                SwapReady(i, least);
                i = least;
            }
        }
#if FROST_JIT

        /// One script's own of the fields above, while another runs (`lib/ScriptOwn.cs`).
        internal sealed class Held
        {
            readonly List<IAsyncStateMachine?> frames = new List<IAsyncStateMachine?>();
            readonly List<int> ids = new List<int>();
            readonly List<int> counts = new List<int>();
            readonly List<int> firsts = new List<int>();
            readonly List<int> free = new List<int>();
            readonly List<int> linkSlots = new List<int>();
            readonly List<int> linkIds = new List<int>();
            readonly List<int> linkNexts = new List<int>();
            readonly List<int> linksFree = new List<int>();
            readonly List<int> dueAts = new List<int>();
            readonly List<int> dueSlots = new List<int>();
            readonly List<int> dueIds = new List<int>();
            readonly List<int> laterSlots = new List<int>();
            readonly List<int> laterIds = new List<int>();
            readonly List<float> laterSeconds = new List<float>();
            readonly List<int> readyIds = new List<int>();
            readonly List<int> readySlots = new List<int>();
            readonly List<int> ownedIds = new List<int>();
            readonly List<int> ownedSlots = new List<int>();
            readonly List<Thing> owners = new List<Thing>();
            int made, now, onSlot, onId;
            float asked;

            internal void Trade()
            {
                ScriptOwn.Trade(Awaits.frames, frames);
                ScriptOwn.Trade(Awaits.ids, ids);
                ScriptOwn.Trade(Awaits.counts, counts);
                ScriptOwn.Trade(Awaits.firsts, firsts);
                ScriptOwn.Trade(Awaits.free, free);
                ScriptOwn.Trade(Awaits.linkSlots, linkSlots);
                ScriptOwn.Trade(Awaits.linkIds, linkIds);
                ScriptOwn.Trade(Awaits.linkNexts, linkNexts);
                ScriptOwn.Trade(Awaits.linksFree, linksFree);
                ScriptOwn.Trade(Awaits.dueAts, dueAts);
                ScriptOwn.Trade(Awaits.dueSlots, dueSlots);
                ScriptOwn.Trade(Awaits.dueIds, dueIds);
                ScriptOwn.Trade(Awaits.laterSlots, laterSlots);
                ScriptOwn.Trade(Awaits.laterIds, laterIds);
                ScriptOwn.Trade(Awaits.laterSeconds, laterSeconds);
                ScriptOwn.Trade(Awaits.readyIds, readyIds);
                ScriptOwn.Trade(Awaits.readySlots, readySlots);
                ScriptOwn.Trade(Awaits.ownedIds, ownedIds);
                ScriptOwn.Trade(Awaits.ownedSlots, ownedSlots);
                ScriptOwn.Trade(Awaits.owners, owners);
                (Awaits.made, made) = (made, Awaits.made);
                (Awaits.now, now) = (now, Awaits.now);
                (Awaits.onSlot, onSlot) = (onSlot, Awaits.onSlot);
                (Awaits.onId, onId) = (onId, Awaits.onId);
                (Awaits.asked, asked) = (asked, Awaits.asked);
            }
        }
#endif
    }

    /// What builds a job under .NET: the compiler's `async` method calls it, and every
    /// continuation comes to `Awaits` (never to .NET's scheduler). Under Fusion it is not used.
    public struct JobBuilder
    {
        Job made;

        public static JobBuilder Create() => default;

        /// The frame is the compiler's state machine: boxed once here (a class already in a
        /// Debug build) and run from the box, so where it waits is in the box `Awaits` keeps.
        public void Start<TMachine>(ref TMachine machine) where TMachine : IAsyncStateMachine => made = Awaits.Start(machine);

        public Job Task => made;

        public void SetStateMachine(IAsyncStateMachine machine) { }

        public void SetResult() { }

        /// A throw inside a job stops the step on its line, as one in a coroutine does.
        public void SetException(System.Exception thrown) => System.Runtime.ExceptionServices.ExceptionDispatchInfo.Throw(thrown);

        public void AwaitOnCompleted<TAwaiter, TMachine>(ref TAwaiter awaiter, ref TMachine machine)
            where TAwaiter : INotifyCompletion where TMachine : IAsyncStateMachine => awaiter.OnCompleted(null!);

        public void AwaitUnsafeOnCompleted<TAwaiter, TMachine>(ref TAwaiter awaiter, ref TMachine machine)
            where TAwaiter : ICriticalNotifyCompletion where TMachine : IAsyncStateMachine => awaiter.OnCompleted(null!);
    }

    /// `await job`: goes on at once when it has ended, else when it ends.
    public readonly struct JobAwaiter : INotifyCompletion
    {
        readonly Job job;
        internal JobAwaiter(Job job) => this.job = job;
        public bool IsCompleted => job.Done;
        public void OnCompleted(System.Action continuation) => Awaits.On(job);
        public void GetResult() { }
    }

    /// `await Wait.Steps(n)`, `await Wait.Seconds(s)`: as a coroutine's `yield return` of the same.
    public readonly struct WaitAwaiter : INotifyCompletion
    {
        readonly float asked;
        internal WaitAwaiter(float asked) => this.asked = asked;
        public bool IsCompleted => false;
        public void OnCompleted(System.Action continuation) => Awaits.Waits(asked);
        public void GetResult() { }
    }

    /// What makes a `Job` and a `Wait` something to `await`.
    public static class Awaiting
    {
        public static JobAwaiter GetAwaiter(this Job job) => new JobAwaiter(job);
        public static WaitAwaiter GetAwaiter(this Wait wait) => new WaitAwaiter(wait.Asked);
    }
}
