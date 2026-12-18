// The engine's side of a game's C# scripts beside a web player: what `Aot.cs` is to a
// desktop's library, with the same functions, for a .NET runtime the page loads next to
// the player. The runtime has a memory of its own, so nothing here is called by the
// player directly: the page calls these (`[JSExport]`), with addresses in this runtime's
// memory that it filled from the player's, and the engine's calls go out through the
// page (`[JSImport]`, the module `engine`), which hands them to the player.
//
// Nothing here names the runtime under it: `[JSExport]` and `[JSImport]` are .NET's own
// way in and out of a page, whichever runtime carries them.
//
// `frost export web` writes `Scripts.cs` beside this file, as for a desktop: each script's
// entries through its assembly's alias, with its name and its stamp.
using System;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.JavaScript;
using System.Runtime.Versioning;

namespace Coldwave.Shipped;

/// One script of the game: its name, its stamp, and its entries.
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

/// What the page answers: the script API's one function and the engine's own maths, both
/// the player's (`frost_cs_call`, `frost_cs_math`).
[SupportedOSPlatform("browser")]
static partial class Engine
{
    [JSImport("call", "engine")]
    internal static partial int Call(int op, IntPtr numbers, IntPtr texts, IntPtr lengths, int many, IntPtr back, int room, int line);

    [JSImport("math", "engine")]
    internal static partial double Math(int which, double x, double y);

    [JSImport("read", "engine")]
    internal static partial int Read(int which, int place, int uses, int handle, IntPtr value);

    [JSImport("writes", "engine")]
    internal static partial int Writes(IntPtr records, int bytes, int count, IntPtr text, int units);
}

[SupportedOSPlatform("browser")]
public static unsafe partial class Exports
{
    static string? failure;
    static void* room;
    static int roomy;

    public static void Main() { }

    // The engine's routines as a script reads them (`EngineRoutines.Set`): the sixteen of
    // `dotnet.rs` in its order, and the script API's one function, then ABI v2's reads
    // and its queued writes.
    static double Sin(double x) => Engine.Math(0, x, 0);
    static double Cos(double x) => Engine.Math(1, x, 0);
    static double Tan(double x) => Engine.Math(2, x, 0);
    static double Asin(double x) => Engine.Math(3, x, 0);
    static double Acos(double x) => Engine.Math(4, x, 0);
    static double Atan(double x) => Engine.Math(5, x, 0);
    static double Atan2(double y, double x) => Engine.Math(6, y, x);
    static double Sinh(double x) => Engine.Math(7, x, 0);
    static double Cosh(double x) => Engine.Math(8, x, 0);
    static double Tanh(double x) => Engine.Math(9, x, 0);
    static double Exp(double x) => Engine.Math(10, x, 0);
    static double Log(double x) => Engine.Math(11, x, 0);
    static double Log2(double x) => Engine.Math(12, x, 0);
    static double Log10(double x) => Engine.Math(13, x, 0);
    static double Pow(double x, double y) => Engine.Math(14, x, y);
    static double Cbrt(double x) => Engine.Math(15, x, 0);

    static int Call(int op, double* numbers, char* texts, int* lengths, int many, char* back, int room, int line) =>
        Engine.Call(op, (IntPtr)numbers, (IntPtr)texts, (IntPtr)lengths, many, (IntPtr)back, room, line);

    static int GetNumber(uint place, uint uses, uint handle, double* value) =>
        Engine.Read(0, (int)place, (int)uses, (int)handle, (IntPtr)value);
    static int GetBool(uint place, uint uses, uint handle, double* value) =>
        Engine.Read(1, (int)place, (int)uses, (int)handle, (IntPtr)value);
    static int Has(uint place, uint uses, uint component) =>
        Engine.Read(2, (int)place, (int)uses, (int)component, IntPtr.Zero);

    // A record of the queue is `RecordBytes` long (`lib/Writes.cs`, `csharp/calls/queue.rs`).
    const int RecordBytes = 96;
    static int Writes(void* records, int count, char* text, int units) =>
        Engine.Writes((IntPtr)records, count * RecordBytes, count, (IntPtr)text, units);

    // `called` is the script's own function the entry that threw calls, or none.
    static int Threw(Exception e, string called = "")
    {
        string what = e.GetType().FullName == "Coldwave.EngineError" ? "" : e.GetType().Name + ": ";
        // A shipped script has no symbols, so its line is not known: the nearest of its
        // own functions is, from the names the runtime keeps. Compiled ahead of time
        // (`FROST_CSHARP_AOT=1`) the stack has only the functions with a `try` of their own
        // (compiled code is not walked), so with none of the script's in it the one
        // named is the one the engine called, under which it was thrown.
        string where = called == "" ? "" : " (in " + called + ")";
        foreach (string frame in (e.StackTrace ?? "").Split('\n'))
        {
            string name = frame.Trim();
            if (!name.StartsWith("at ") || name.StartsWith("at Coldwave.") || name.StartsWith("at System.")) continue;
            int end = name.IndexOf('(');
            where = " (in " + (end < 0 ? name.Substring(3) : name.Substring(3, end - 3)) + ")";
            break;
        }
        failure = (e.Data["Coldwave.Location"] as string ?? "0:0") + "\n" + what + e.Message + where;
        return 1;
    }

#if FROST_DEV
    // Scripts compiled while the page plays (`frost dev --web` sends each saved one): each
    // an assembly in a context of its own, numbered after the game's. Only a page `frost dev
    // --web` publishes has them (`FROST_DEV`); an export's has the game's alone.
    static readonly System.Collections.Generic.List<Script> loaded = new();

    static Script? Numbered(int script) => script >= 0 && script < Scripts.Length ? Scripts[script]
        : script >= Scripts.Length && script - Scripts.Length < loaded.Count ? loaded[script - Scripts.Length] : null;
#else
    static Script? Numbered(int script) => script >= 0 && script < Scripts.Length ? Scripts[script] : null;
#endif

    static Script At(int script) => Numbered(script)!;

    // The engine's routines, as every script is handed them.
    static void Routines(void** table)
    {
        delegate*<double, double>[] one = [&Sin, &Cos, &Tan, &Asin, &Acos, &Atan, null, &Sinh, &Cosh, &Tanh, &Exp, &Log, &Log2, &Log10, null, &Cbrt];
        for (int at = 0; at < 16; at++) table[at] = one[at];
        table[6] = (delegate*<double, double, double>)&Atan2;
        table[14] = (delegate*<double, double, double>)&Pow;
        table[16] = (delegate*<int, double*, char*, int*, int, char*, int, int, int>)&Call;
        table[17] = (delegate*<uint, uint, uint, double*, int>)&GetNumber;
        table[18] = (delegate*<uint, uint, uint, int>)&Has;
        table[19] = (delegate*<uint, uint, uint, double*, int>)&GetBool;
        table[20] = (delegate*<void*, int, char*, int, int>)&Writes;
        // No `Chunks`: a page's .NET has no threads, so `Parallel` runs its chunks in order here.
        table[21] = null;
    }

    /// Hands every script the routines: once, before anything else is asked. Returns how
    /// many scripts there are, or -1 with `Failure` saying why.
    [JSExport]
    internal static int Start()
    {
        try
        {
            void** table = stackalloc void*[22];
            Routines(table);
            foreach (Script script in Scripts) script.Routines(table, 22);
            return Scripts.Length;
        }
        catch (Exception e)
        {
            failure = e.Message;
            return -1;
        }
    }

    /// Room in this runtime's memory for what the page copies in for one call: at least
    /// `bytes`, at an address good until the next call asks for more.
    [JSExport]
    internal static IntPtr Room(int bytes)
    {
        if (bytes > roomy)
        {
            roomy = Math.Max(bytes, roomy * 2);
            room = NativeMemory.AlignedRealloc(room, (nuint)roomy, 16);
        }
        return (IntPtr)room;
    }

#if FROST_DEV
    /// A script saved while the page plays, compiled by `frost dev --web` for this runtime
    /// (`assembly`, in base 64) from code whose stamp is `stamp`: loaded beside the game's,
    /// and from then on the one its name finds. Its number, or -1 with `Failure` saying why.
    /// A page an export wrote is never sent one.
    [JSExport]
    internal static int Load(string assembly, string name, string stamp)
    {
        try
        {
            var context = new System.Runtime.Loader.AssemblyLoadContext(name + " " + stamp);
            var code = context.LoadFromStream(new System.IO.MemoryStream(Convert.FromBase64String(assembly)));
            Type entry = code.GetType("Coldwave.Entry") ?? throw new InvalidOperationException("the script has no `Step`");
            Type routines = code.GetType("Coldwave.EngineRoutines") ?? throw new InvalidOperationException("the script has no routines");
            string Text(string field) => (string)entry.GetField(field)!.GetRawConstantValue()!;
            bool Truth(string field) => (bool)entry.GetField(field)!.GetRawConstantValue()!;
            nint At(string method) => entry.GetMethod(method)!.MethodHandle.GetFunctionPointer();
            var script = new Script(name, stamp, Text("Wants"), Text("Keeps"), Text("In"), Truth("Scenes"), Truth("Restores"),
                (delegate*<void**, int, void>)routines.GetMethod("Set")!.MethodHandle.GetFunctionPointer(),
                (delegate*<double*, void>)At("Fresh"), (delegate*<void***, int*, int, double*, float, void>)At("Step"),
                (delegate*<double*, char*, int, void>)At("Scene"), (delegate*<void>)At("Restore"), (delegate*<void>)At("Drain"));
            void** table = stackalloc void*[22];
            Routines(table);
            script.Routines(table, 22);
            loaded.Add(script);
            return Scripts.Length + loaded.Count - 1;
        }
        catch (Exception e)
        {
            failure = e.GetType().Name + ": " + e.Message;
            return -1;
        }
    }

    /// The script of that name: the last loaded while the page plays, or the game's own.
    [JSExport]
    internal static int Named(string name)
    {
        int at = loaded.FindLastIndex(script => script.Name == name);
        return at >= 0 ? Scripts.Length + at : Array.FindIndex(Scripts, script => script.Name == name);
    }
#else
    [JSExport]
    internal static int Named(string name) => Array.FindIndex(Scripts, script => script.Name == name);
#endif

    [JSExport]
    internal static string Stamp(int script) => Numbered(script)?.Stamp ?? "";

    [JSExport]
    internal static string Wants(int script) => Numbered(script)?.Wants ?? "";

    [JSExport]
    internal static string Keeps(int script) => Numbered(script)?.Keeps ?? "";

    [JSExport]
    internal static string Failure() => failure ?? "";

    [JSExport]
    internal static int Fresh(int script, IntPtr state)
    {
        try
        {
            At(script).Fresh((double*)state);
            return 0;
        }
        catch (Exception e)
        {
            return Threw(e);
        }
    }

    [JSExport]
    internal static int Step(int script, IntPtr columns, IntPtr rows, int slots, IntPtr state, float dt)
    {
        try
        {
            At(script).Step((void***)columns, (int*)rows, slots, (double*)state, dt);
            return 0;
        }
        catch (Exception e)
        {
            return Threw(e, At(script).In[0]);
        }
    }

    [JSExport]
    internal static int Scene(int script, IntPtr state, string name)
    {
        if (!At(script).Scenes) return 3;
        try
        {
            fixed (char* text = name) At(script).Scene((double*)state, text, name.Length);
            return 0;
        }
        catch (Exception e)
        {
            return Threw(e, At(script).In[1]);
        }
    }

    [JSExport]
    internal static int Restore(int script)
    {
        if (!At(script).Restores) return 3;
        try
        {
            At(script).Restore();
            return 0;
        }
        catch (Exception e)
        {
            return Threw(e, At(script).In[2]);
        }
    }

    /// The step's or the scene's queued writes end: after it, whether or not it threw.
    [JSExport]
    internal static int Drain(int script)
    {
        try
        {
            At(script).Drain();
            return 0;
        }
        catch (Exception e)
        {
            return Threw(e);
        }
    }
}
