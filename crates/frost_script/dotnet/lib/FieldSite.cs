// A call site's names are resolved by Entry.Scene, with RUNNING installed. Its static
// constructor only keeps data; it never asks the engine anything.
namespace Coldwave
{
    using System.Runtime.InteropServices;

    internal sealed unsafe class FieldSite
    {
        readonly string component, field;
        readonly int line, column;
        readonly bool presence;
        uint key = uint.MaxValue;
        public FieldSite(string component, string field, bool presence, int line, int column)
            => (this.component, this.field, this.presence, this.line, this.column) = (component, field, presence, line, column);

        internal void Resolve()
        {
            double* n = stackalloc double[Calls.Room];
            n[0] = presence ? 1 : 0;
            try
            {
                Calls.Ask(Calls.Resolve, n, line, false, component, field);
                key = (uint)n[0];
            }
            catch (EngineError error)
            {
                error.Data["Coldwave.Location"] = line + ":" + column;
                throw;
            }
        }

        // These entries only read a few values on the calling thread. They neither
        // block nor call managed code nor run long, so suppressing the GC transition
        // is sound. All parameters are blittable; no text or pinned buffer crosses.
        // A phone's library takes them from the routines the engine hands it, as a page
        // does: an iPhone's player exports no symbol to it, and an Android library is
        // loaded where it cannot see the player's.
#if !FROST_WEB && !FROST_PHONE
        [DllImport("coldwave"), SuppressGCTransition]
        static extern int frost_get_number(uint place, uint uses, uint handle, double* value);
        [DllImport("coldwave"), SuppressGCTransition]
        static extern int frost_get_bool(uint place, uint uses, uint handle, double* value);
        [DllImport("coldwave"), SuppressGCTransition]
        static extern int frost_has(uint place, uint uses, uint component);
#endif

        internal double Get(Thing thing)
        {
            double value;
#if FROST_JIT || FROST_WEB || FROST_PHONE
            int status = EngineRoutines.GetNumber((uint)thing.Place, (uint)thing.Uses, key, &value);
#else
            int status = frost_get_number((uint)thing.Place, (uint)thing.Uses, key, &value);
#endif
            // The slow path supplies the existing error sentence and handles text
            // fields and schemas too large for a compact key without changing them.
            return status == 0 ? value : World.Get(thing, component, field);
        }

        internal bool GetBool(Thing thing)
        {
            double value;
#if FROST_JIT || FROST_WEB || FROST_PHONE
            int status = EngineRoutines.GetBool((uint)thing.Place, (uint)thing.Uses, key, &value);
#else
            int status = frost_get_bool((uint)thing.Place, (uint)thing.Uses, key, &value);
#endif
            return status == 0 ? value != 0 : World.GetBool(thing, component, field);
        }

        internal bool Has(Thing thing)
        {
#if FROST_JIT || FROST_WEB || FROST_PHONE
            int status = EngineRoutines.Has((uint)thing.Place, (uint)thing.Uses, key);
#else
            int status = frost_has((uint)thing.Place, (uint)thing.Uses, key);
#endif
            return status >= 0 ? status != 0 : World.Has(thing, component);
        }

        bool Fits(ushort kind, double number)
        {
            uint type = key >> 29;
            return kind == 2 ? type == 5 : kind == 1 ? type == 4
                : type == 0 || type == 2
                || (type == 1 && double.IsFinite(number) && number == System.Math.Truncate(number)
                    && number >= int.MinValue && number <= int.MaxValue)
                || (type == 3 && double.IsFinite(number) && number == System.Math.Truncate(number)
                    && number >= uint.MinValue && number <= uint.MaxValue);
        }

        internal void Set(Thing thing, double value, int line)
        {
            if (key != uint.MaxValue && Fits(0, value)) { Writes.Set(thing, key, 0, value, "", line, column); return; }
            Slow(thing, 0, value, "", line);
        }
        internal void Set(Thing thing, bool value, int line)
        {
            if (key != uint.MaxValue && Fits(1, 0)) { Writes.Set(thing, key, 1, value ? 1 : 0, "", line, column); return; }
            Slow(thing, 1, value ? 1 : 0, "", line);
        }
        internal void Set(Thing thing, string value, int line)
        {
            if (key != uint.MaxValue && Fits(2, 0)) { Writes.Set(thing, key, 2, 0, value, line, column); return; }
            Slow(thing, 2, 0, value, line);
        }
        void Slow(Thing thing, int kind, double value, string text, int at)
        {
            try { World.Write(thing, component, field, kind, value, text, at); }
            catch (EngineError error) { error.Data["Coldwave.Location"] = at + ":" + column; throw; }
        }
    }
}
