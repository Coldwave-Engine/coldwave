// The engine's side of a game's C# scripts compiled ahead of time, for a game that ships:
// what `Host.cs` is to the scripts `frost` runs, with the same functions under the same
// signatures, for all of a game's scripts compiled with it into one native library, with
// one runtime under them. There is no runtime to start and nothing to load: the scripts
// are in the library, and these call them directly, through pointers taken when it was
// compiled, with no reflection, so that nothing is left for the compiler's trimming to take
// away. Each takes a script's number as `Host.cs`'s does: its place in `Scripts`.
//
// Each script is compiled as `frost` compiles it, into an assembly of its own with the
// engine's generator (so two scripts may each have a class `Game`, and each has its own
// statics); `frost export desktop` writes `Scripts.cs` beside this file, which names each
// script's entries through its assembly's alias (`script0::Coldwave.Entry`) with its name and
// the stamp of what it was compiled from. The player refuses a script whose stamp is not
// its own: the columns a step is lent are laid out by the schema the stamp covers.
using System;
using System.Runtime.InteropServices;
using System.Text;

namespace Coldwave.Shipped;

/// One script of the library: its name in the game, its stamp, and its entries.
sealed unsafe class Script
{
    public readonly string Name, Stamp, Wants, Keeps;
    /// The script's own functions `Step`, `Scene` and `Restore` call, in that order: `Main.Step`.
    public readonly string[] In;
    public readonly bool Scenes, Restores;
    public readonly delegate*<void**, int, void> Routines;
    public readonly delegate*<double*, void> Fresh;
    public readonly delegate*<void***, int*, int, double*, float, void> Step;
    public readonly delegate*<double*, char*, int, void> Scene;
    public readonly delegate*<void> Restore, Drain;

    public Script(string name, string stamp, string wants, string keeps, string @in, bool scenes, bool restores,
        delegate*<void**, int, void> routines, delegate*<double*, void> fresh,
        delegate*<void***, int*, int, double*, float, void> step, delegate*<double*, char*, int, void> scene,
        delegate*<void> restore, delegate*<void> drain)
    {
        (Name, Stamp, Wants, Keeps, Scenes, Restores) = (name, stamp, wants, keeps, scenes, restores);
        In = @in.Split('\n');
        Routines = routines;
        Fresh = fresh;
        Step = step;
        Scene = scene;
        Restore = restore;
        Drain = drain;
    }
}

public static unsafe partial class Exports
{
    [ThreadStatic] static string? failure;

    /// Writes as much of `text` as there is room for, and answers how long all of it is.
    static int Put(string text, byte* to, int room)
    {
        byte[] bytes = Encoding.UTF8.GetBytes(text);
        int count = Math.Min(bytes.Length, room);
        bytes.AsSpan(0, count).CopyTo(new Span<byte>(to, count));
        return bytes.Length;
    }

    static int Threw(Exception e)
    {
        string what = e.GetType().FullName == "Coldwave.EngineError" ? "" : e.GetType().Name + ": ";
        // A shipped script has no symbols: its line is not known.
        failure = (e.Data["Coldwave.Location"] as string ?? "0:0") + "\n" + what + e.Message;
        return 1;
    }

    static Script? Numbered(int script) => script >= 0 && script < Scripts.Length ? Scripts[script] : null;

    [UnmanagedCallersOnly(EntryPoint = "frost_script")]
    public static int Named(byte* name, int length)
    {
        string wanted = Encoding.UTF8.GetString(name, length);
        return Array.FindIndex(Scripts, script => script.Name == wanted);
    }

    [UnmanagedCallersOnly(EntryPoint = "frost_stamp")]
    public static int Stamped(int script, byte* to, int room) => Put(Numbered(script)?.Stamp ?? "", to, room);

    [UnmanagedCallersOnly(EntryPoint = "frost_routines")]
    public static int Routines(nint* table, int count, int version)
    {
        if (version != 3 || count != 22) return 1;
        try
        {
            foreach (Script script in Scripts) script.Routines((void**)table, count);
            return 0;
        }
        catch (Exception e)
        {
            failure = e.Message;
            return 1;
        }
    }

    [UnmanagedCallersOnly(EntryPoint = "frost_wants")]
    public static int Wants(int script, byte* to, int room) => Put(Numbered(script)?.Wants ?? "", to, room);

    [UnmanagedCallersOnly(EntryPoint = "frost_keeps")]
    public static int Keeps(int script, byte* to, int room) => Put(Numbered(script)?.Keeps ?? "", to, room);

    [UnmanagedCallersOnly(EntryPoint = "frost_failure")]
    public static int Failure(byte* to, int room) => Put(failure ?? "", to, room);

    [UnmanagedCallersOnly(EntryPoint = "frost_fresh")]
    public static int Made(int script, double* state)
    {
        try
        {
            Scripts[script].Fresh(state);
            return 0;
        }
        catch (Exception e)
        {
            return Threw(e);
        }
    }

    [UnmanagedCallersOnly(EntryPoint = "frost_step")]
    public static int Stepped(int script, void*** columns, int* rows, int slots, double* state, float dt)
    {
        try
        {
            Scripts[script].Step(columns, rows, slots, state, dt);
            return 0;
        }
        catch (Exception e)
        {
            return Threw(e);
        }
    }

    [UnmanagedCallersOnly(EntryPoint = "frost_scene")]
    public static int Started(int script, double* state, char* name, int length)
    {
        if (!Scripts[script].Scenes) return 3;
        try
        {
            Scripts[script].Scene(state, name, length);
            return 0;
        }
        catch (Exception e)
        {
            return Threw(e);
        }
    }

    [UnmanagedCallersOnly(EntryPoint = "frost_drain")]
    public static int Drained(int script)
    {
        try { Scripts[script].Drain(); return 0; }
        catch (Exception e) { return Threw(e); }
    }

    [UnmanagedCallersOnly(EntryPoint = "frost_restore")]
    public static int Restored(int script)
    {
        if (!Scripts[script].Restores) return 3;
        try
        {
            Scripts[script].Restore();
            return 0;
        }
        catch (Exception e)
        {
            return Threw(e);
        }
    }

    [UnmanagedCallersOnly(EntryPoint = "frost_unload")]
    public static int Unload(int script) => 0;
}
