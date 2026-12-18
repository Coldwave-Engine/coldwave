// The current-script switch: what the engine's library keeps for each script alone, under
// .NET in this process (`FROST_JIT`: `frost dev`, `run`, `serve`, `test`, the editor).
//
// A script's coroutines (`Coroutine`), its jobs (`Awaits`), whether a frame of them ran since
// the world was handed its static fields (`Resumes.Since`) and the renamed names it was told of
// once (`Calls.said`) are the script's own: its step resumes only its own, and a library
// method that starts a coroutine starts it in the script that is running. The static fields
// that hold them are the live ones of the script being run. Each script has a `ScriptOwn` (its
// `Entry`'s), which its entries name first (`Fresh`, `Scene`, `Step`, `Restore`): entering
// another script trades the live fields' contents with the one left's `ScriptOwn` and then with
// the one entered's, each list by its array, count and version and each number by its value,
// so no field is given another object and no field is copied element by element. One script
// runs at a time (`Writes.Check`), so `now` is a plain static: a `[ThreadStatic]` in an
// assembly that can be collected is unsafe on .NET 11 (`Writes.cs`), and a loop's chunks on
// the engine's threads (`Parallel`) only read the live fields, never start a coroutine or a
// job (CW111).
//
// Fusion's machine code and every export compile each script with its own copy of these
// fields (no `FROST_JIT`), and have nothing to trade. This file is kept in the generator as
// text (`Generator.cs`) and added to every script as it compiles, as one the engine wrote.
#if FROST_JIT
namespace Coldwave
{
    using System.Collections.Generic;
    using System.Runtime.CompilerServices;

    /// What the engine's library keeps for one script alone, while another runs.
    internal sealed class ScriptOwn
    {
        // The script whose state the live fields hold: none before the first entry.
        static ScriptOwn? now;

        readonly Coroutine.Held coroutines = new Coroutine.Held();
        readonly Awaits.Held jobs = new Awaits.Held();
        bool since;
        HashSet<(string Old, int Line)>? said;
        /// What the kept walk's runtime keeps for this script (its classes' numbers), which it
        /// trades in `Others` (`Fusion.KeptRuntime.cs`): the runtime is the unit's too.
        internal object? Dyn;
        /// What else trades a script's own as it is entered, added once by its keeper.
        internal static System.Action<ScriptOwn>? Others;

        /// The script with this `ScriptOwn` runs from here: the live fields become its own.
        internal static void Enter(ScriptOwn own)
        {
            if (now == own) return;
            now?.Trade();
            own.Trade();
            now = own;
        }

        /// The script with this `ScriptOwn` is let go: the live fields stop holding its own.
        internal static void Leave(ScriptOwn own)
        {
            if (now != own) return;
            own.Trade();
            now = null;
        }

        // The live fields' contents and this script's, traded.
        void Trade()
        {
            coroutines.Trade();
            jobs.Trade();
            (Resumes.Since, since) = (since, Resumes.Since);
            Calls.Trade(ref said);
            Others?.Invoke(this);
        }

        /// Trades two lists' contents, each one's array, count and version given to the other.
        internal static void Trade<T>(List<T> live, List<T> held) => Lists<T>.Trade(live, held);

        static class Lists<T>
        {
            [UnsafeAccessor(UnsafeAccessorKind.Field, Name = "_items")]
            static extern ref T[] Items(List<T> list);
            [UnsafeAccessor(UnsafeAccessorKind.Field, Name = "_size")]
            static extern ref int Size(List<T> list);
            [UnsafeAccessor(UnsafeAccessorKind.Field, Name = "_version")]
            static extern ref int Version(List<T> list);

            internal static void Trade(List<T> live, List<T> held)
            {
                (Items(live), Items(held)) = (Items(held), Items(live));
                (Size(live), Size(held)) = (Size(held), Size(live));
                (Version(live), Version(held)) = (Version(held), Version(live));
            }
        }
    }
}
#endif
