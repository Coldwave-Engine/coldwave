// The engine's side of C# scripts, in C#. `frost` compiles this file once, loads it when the
// first C# script is loaded, and never unloads it. Each script is an assembly of its own in
// a context that can be collected, so saving the script swaps its code: the new assembly is
// loaded, the old context is told to unload, and the collector takes it once nothing holds
// it. A script keeps nothing here between steps. What a game is lives in the world: its
// columns, which the engine lends for the length of one call, and the script's state
// struct, which the engine hands over as numbers before a step and takes back after.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Pipes;
using System.Net.Sockets;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Runtime.Loader;
using System.Text;
using System.Threading.Tasks;

namespace Coldwave.Hosting;

public static unsafe class Host
{
    sealed class Script
    {
        public AssemblyLoadContext Context = null!;
        public delegate*<void***, int*, int, double*, float, void> Step;
        public delegate*<double*, void> Fresh;
        public delegate*<double*, char*, int, void> Scene;
        public bool Scenes;
        public delegate*<void> Restore, Drain;
        public bool Restores;
        public string Wants = "", Keeps = "";
        // What the unit keeps for this script alone, and the unit's way to let it go
        // (`lib/ScriptOwn.cs`): none for a script that has the library in it.
        public object? Own;
        public MethodInfo? Leave;
    }

    // A script's number is its place here. A place is emptied, never used again. More
    // than one thread may load and step scripts (each its own: two worlds in one process,
    // as a test run has them), so the list is only touched under its lock.
    static readonly List<Script?> scripts = new();
    // The engine's library compiled once (`csharp/compiled.rs`), each load of it by its place:
    // one for each host of scripts (a world), never shared by two, numbered -3 - place. Its
    // context can be collected; each script context of the world resolves the unit's name to
    // it, so every script of the world runs the one library, JIT-compiled once. A place is
    // emptied, never used again. `Load` given `Unit` loads one.
    static readonly List<UnitLoad?> units = new();
    const int Unit = -2;

    sealed class UnitLoad
    {
        public AssemblyLoadContext Context = null!;
        public Assembly Loaded = null!;
    }

    // A script's context: the script, with the engine's library from its world's unit.
    sealed class ScriptContext : AssemblyLoadContext
    {
        readonly Assembly? unit;
        public ScriptContext(Assembly? unit) : base("script", isCollectible: true) => this.unit = unit;
        protected override Assembly? Load(AssemblyName name) => unit != null && name.Name == unit.GetName().Name ? unit : null;
    }

    // A unit loaded, handed the engine's routines, its kept walk begun.
    static int LoadUnit(byte* assembly, int assemblyBytes, byte* symbols, int symbolBytes)
    {
        try
        {
            var context = new AssemblyLoadContext("unit", isCollectible: true);
            using var code = new UnmanagedMemoryStream(assembly, assemblyBytes);
            using var lines = symbolBytes > 0 ? new UnmanagedMemoryStream(symbols, symbolBytes) : null;
            Assembly loaded = context.LoadFromStream(code, lines);
            MethodInfo hand = loaded.GetType("Coldwave.EngineRoutines")!.GetMethod("Set")!;
            fixed (nint* table = routines) ((delegate*<void**, int, void>)hand.MethodHandle.GetFunctionPointer())((void**)table, routines.Length);
            // The kept walk's runtime begins before any script runs, so each script's tables are
            // traded from its first entry on (`lib/ScriptOwn.cs`).
            if (loaded.GetType("Coldwave.Kept+Dyn") is Type dyn) RuntimeHelpers.RunClassConstructor(dyn.TypeHandle);
            lock (scripts)
            {
                units.Add(new UnitLoad { Context = context, Loaded = loaded });
                return -3 - (units.Count - 1);
            }
        }
        catch (Exception e)
        {
            failure = e.GetType().Name + ": " + e.Message;
            return -1;
        }
    }
    // The engine's own routines (`dotnet.rs`), kept to hand to each script as it is loaded.
    static nint[] routines = Array.Empty<nint>();
    // Why the last call on this thread failed: asked for by the thread that made the call.
    [ThreadStatic] static string? failure;

    // Nothing here names a culture: the runtime is started with invariant globalization
    // (`sdk.rs`'s `GLOBALIZATION`), as a shipped game's is, so a number is written and read one
    // way on every machine and a string is compared by its code units on every thread.

    /// Takes the engine's own routines: once, before any script is loaded.
    [UnmanagedCallersOnly]
    public static int Routines(nint* table, int count, int version)
    {
        if (version != 3 || count != 22) return 1;
        routines = new ReadOnlySpan<nint>(table, count).ToArray();
        return 0;
    }

    /// Loads a compiled script from memory against the unit of that number (-1: a script that
    /// has the engine's library in it), or, when `unit` is `Unit`, the engine's library compiled
    /// once (`csharp/compiled.rs`), handed the engine's routines. Returns its number (a unit's
    /// is below -2, for `Load` and `Unload`), or -1 with `Failure` saying why.
    [UnmanagedCallersOnly]
    public static int Load(byte* assembly, int assemblyBytes, byte* symbols, int symbolBytes, int unit)
    {
        if (unit == Unit) return LoadUnit(assembly, assemblyBytes, symbols, symbolBytes);
        try
        {
            Assembly? against;
            lock (scripts) against = (uint)(-3 - unit) < (uint)units.Count ? units[-3 - unit]?.Loaded : null;
            if (unit >= 0 && against == null)
            {
                failure = "the engine's library for this game is not loaded";
                return -1;
            }
            var context = new ScriptContext(against);
            using var code = new UnmanagedMemoryStream(assembly, assemblyBytes);
            using var lines = symbolBytes > 0 ? new UnmanagedMemoryStream(symbols, symbolBytes) : null;
            Assembly loaded = context.LoadFromStream(code, lines);
            Type? entry = loaded.GetType("Coldwave.Entry");
            if (entry == null)
            {
                context.Unload();
                failure = "the script has no `public static void Step(float dt, ...)` in a static class: `using Coldwave; public static class Main { public static void Step(float dt) { ... } }`";
                return -1;
            }
            // The script's own copy of the engine's library reaches the engine through these.
            MethodInfo? hand = loaded.GetType("Coldwave.EngineRoutines")?.GetMethod("Set");
            if (hand != null)
                fixed (nint* table = routines) ((delegate*<void**, int, void>)hand.MethodHandle.GetFunctionPointer())((void**)table, routines.Length);
            var script = new Script
            {
                Context = context,
                Wants = (string)entry.GetField("Wants")!.GetRawConstantValue()!,
                Keeps = (string)entry.GetField("Keeps")!.GetRawConstantValue()!,
                Step = (delegate*<void***, int*, int, double*, float, void>)entry.GetMethod("Step")!.MethodHandle.GetFunctionPointer(),
                Fresh = (delegate*<double*, void>)entry.GetMethod("Fresh")!.MethodHandle.GetFunctionPointer(),
                Scene = (delegate*<double*, char*, int, void>)entry.GetMethod("Scene")!.MethodHandle.GetFunctionPointer(),
                Scenes = (bool)entry.GetField("Scenes")!.GetRawConstantValue()!,
                Restore = (delegate*<void>)entry.GetMethod("Restore")!.MethodHandle.GetFunctionPointer(),
                Drain = (delegate*<void>)entry.GetMethod("Drain")!.MethodHandle.GetFunctionPointer(),
                Restores = (bool)entry.GetField("Restores")!.GetRawConstantValue()!,
                Own = entry.GetField("own", BindingFlags.Static | BindingFlags.NonPublic)?.GetValue(null),
                Leave = against?.GetType("Coldwave.ScriptOwn")?.GetMethod("Leave", BindingFlags.Static | BindingFlags.NonPublic),
            };
            lock (scripts)
            {
                scripts.Add(script);
                return scripts.Count - 1;
            }
        }
        catch (Exception e)
        {
            failure = e.GetType().Name + ": " + e.Message;
            return -1;
        }
    }

    /// The components the script's `Step` takes, one name a line, in the order of its parameters.
    [UnmanagedCallersOnly]
    public static int Wants(int script, byte* to, int room) => Put(Find(script)?.Wants ?? "", to, room);

    /// The fields of the struct the script keeps, a line each as `Name:kind`, in the order
    /// their numbers are handed over; a kind is `bool`, `i32`, `f32` or `f64`.
    [UnmanagedCallersOnly]
    public static int Keeps(int script, byte* to, int room) => Put(Find(script)?.Keeps ?? "", to, room);

    /// Writes what the script's state struct is before any step, one number for each
    /// field of `Keeps`. Returns 0, or 1 when making the struct threw, or 2.
    [UnmanagedCallersOnly]
    public static int Fresh(int script, double* state)
    {
        Script? found = Find(script);
        if (found == null) return Missing();
        try
        {
            found.Fresh(state);
            return 0;
        }
        catch (Exception e)
        {
            return Threw(e);
        }
    }

    /// Why the last call failed. For `Step`: the line of the script, a line break, the message.
    [UnmanagedCallersOnly]
    public static int Failure(byte* to, int room) => Put(failure ?? "", to, room);

    /// Runs one step. `columns[c][f]` is field `f` of the script's component `c`, and after
    /// its fields come three lists of the world's own: the slot of the thing at each row,
    /// the row of each slot, and how many times each slot was used up. `rows[2 * c]` is how
    /// many rows the component has and `rows[2 * c + 1]` how long its list by slot is;
    /// `slots` is how long the list of uses is. `state` has one number for each field of
    /// `Keeps`, read before the step and written after it. Returns 0, or 1 when the script
    /// threw (the state is then as it was), or 2 when the number is not a loaded script's.
    [UnmanagedCallersOnly]
    public static int Step(int script, void*** columns, int* rows, int slots, double* state, float dt)
    {
        Script? found = Find(script);
        if (found == null) return Missing();
        try
        {
            found.Step(columns, rows, slots, state, dt);
            return 0;
        }
        catch (Exception e)
        {
            return Threw(e);
        }
    }

    /// Calls the script's `OnScene` with the name of the scene that has just started.
    /// Returns 0, 1 when it threw (the state is then as it was), 2 when the number is not
    /// a loaded script's, or 3 when the script has no `OnScene`.
    [UnmanagedCallersOnly]
    public static int Scene(int script, double* state, char* name, int length)
    {
        Script? found = Find(script);
        if (found == null) return Missing();
        if (!found.Scenes) return 3;
        try
        {
            found.Scene(state, name, length);
            return 0;
        }
        catch (Exception e)
        {
            return Threw(e);
        }
    }

    /// Drained by Rust after Step/Scene, even when either threw.
    [UnmanagedCallersOnly]
    public static int Drain(int script)
    {
        Script? found = Find(script);
        if (found == null) return Missing();
        try { found.Drain(); return 0; }
        catch (Exception e) { return Threw(e); }
    }

    /// Calls the script's `OnRestore` after the game was put back to another moment.
    /// Returns 0, 1 when it threw, 2 when the number is not a loaded script's, or 3 when
    /// the script has no `OnRestore`.
    [UnmanagedCallersOnly]
    public static int Restore(int script)
    {
        Script? found = Find(script);
        if (found == null) return Missing();
        if (!found.Restores) return 3;
        try
        {
            found.Restore();
            return 0;
        }
        catch (Exception e)
        {
            return Threw(e);
        }
    }

    static int Missing()
    {
        failure = "0:0\nno C# script is loaded under this number";
        return 2;
    }

    static int Threw(Exception e)
    {
        // What the engine's own calls throw is the engine's sentence, not a type of .NET's.
        string what = e.GetType().FullName == "Coldwave.EngineError" ? "" : e.GetType().Name + ": ";
        failure = (e.Data["Coldwave.Location"] as string ?? Line(e)) + "\n" + what + e.Message;
        return 1;
    }

    /// Lets a script's code go, or a unit's (`Load`). Returns how many collections it took, or -1 when the code
    /// is still held after ten: by an object of the script's kept outside it, or by a
    /// thread of its own that still runs.
    [UnmanagedCallersOnly]
    public static int Unload(int script)
    {
        WeakReference? gone = Drop(script);
        if (gone == null) return 0;
        for (int collections = 1; collections <= 10; collections++)
        {
            GC.Collect();
            GC.WaitForPendingFinalizers();
            if (!gone.IsAlive) return collections;
        }
        return -1;
    }

    // Apart, and never inlined, so that no slot of `Unload`'s own frame holds the context.
    [MethodImpl(MethodImplOptions.NoInlining)]
    static WeakReference? Drop(int script)
    {
        if (script <= -3)
        {
            UnitLoad? unit;
            lock (scripts)
            {
                unit = (uint)(-3 - script) < (uint)units.Count ? units[-3 - script] : null;
                if (unit == null) return null;
                units[-3 - script] = null;
            }
            var gone = new WeakReference(unit.Context, trackResurrection: true);
            unit.Context.Unload();
            return gone;
        }
        Script? found;
        lock (scripts)
        {
            found = (uint)script < (uint)scripts.Count ? scripts[script] : null;
            if (found == null) return null;
            scripts[script] = null;
        }
        // The unit's live fields hold none of the script's objects once it is gone.
        found.Leave?.Invoke(null, new[] { found.Own });
        var weak = new WeakReference(found.Context, trackResurrection: true);
        found.Context.Unload();
        return weak;
    }

    static Script? Find(int script)
    {
        lock (scripts) return (uint)script < (uint)scripts.Count ? scripts[script] : null;
    }

    // The line and column of the script that threw and the file they are in (the script's,
    // or a library's of the game), as `line:column:file`: the nearest frame that has one
    // and is in neither this file nor code the engine wrote for the script.
    static string Line(Exception e)
    {
        foreach (StackFrame frame in new StackTrace(e, true).GetFrames())
        {
            string? file = frame.GetFileName();
            bool ours = frame.GetMethod()?.DeclaringType?.Assembly == typeof(Host).Assembly;
            if (frame.GetFileLineNumber() > 0 && file != null && !ours && !file.EndsWith(".g.cs"))
                return frame.GetFileLineNumber() + ":" + frame.GetFileColumnNumber() + ":" + file;
        }
        return "0:0";
    }

    /// Compiles through the compiler's server as its own client would, but from this process,
    /// so a save does not start a `dotnet` to carry the request (measured: 50 ms of every
    /// compile, the whole of a compile of nothing). `request` is UTF-8 lines: the server's
    /// pipe (empty: the one the compiler in the folder of the second line uses), that
    /// folder, the compiler's commit, the file what the compiler printed is written to, and
    /// each argument. The same request the client sends and the same answer it prints, by
    /// Roslyn's `BuildClient.cs`, `BuildProtocol.cs` and `BuildServerConnection.cs` (MIT; dotnet/roslyn, src/Compilers/Shared): the
    /// server's exit code, or -1 with `Failure` saying why it was not compiled there (no
    /// server yet, one this process may not reach, another version of it, a request it refused),
    /// when the caller starts the compiler's own client instead, which starts a server. The
    /// first two begin alike, and `csharp/server.rs` tells them by that.
    [UnmanagedCallersOnly]
    public static int Compile(byte* request, int bytes)
    {
        try
        {
            string[] lines = Encoding.UTF8.GetString(request, bytes).Split('\n');
            // The client checks a Windows pipe's owner first, and adds a flag for this
            // variable: neither is done here, so the client is left to it.
            if (OperatingSystem.IsWindows() || lines.Length < 4 || Environment.GetEnvironmentVariable("ROSLYN_CACHE_PATH") is { Length: > 0 })
            {
                failure = "not sent to the compiler's server from this process";
                return -1;
            }
            string name = lines[0] != "" ? lines[0] : PipeName(lines[1]);
            string pipe = Path.Combine("/tmp", name);
            // No server: the client starts one, at once, where a connect would wait. A server
            // holds its mutex as long as it runs, and the client asks that before it connects
            // (`WasServerMutexOpen` in Roslyn's BuildServerConnection.cs): a socket a server
            // left when it crashed is still a file, and .NET's connect to one is refused and
            // tried again until its time is up (measured: a compile asked beside such a socket
            // waited the whole five seconds this connect was once given, then threw).
            if (!File.Exists(pipe) || !Running(name))
            {
                failure = "no compiler's server is running";
                return -1;
            }
            using var stream = new System.IO.Pipes.NamedPipeClientStream(".", pipe, System.IO.Pipes.PipeDirection.InOut, System.IO.Pipes.PipeOptions.CurrentUserOnly);
            // A running server's socket takes a connect at once, whatever the server is
            // doing; one that does not in this long is left to the client.
            try
            {
                stream.Connect(50);
            }
            catch (Exception e)
            {
                failure = "no compiler's server answers here: " + e.GetType().Name + ": " + e.Message;
                return -1;
            }
            // The folder for temporary files as the SDK's own client sends it, after the current
            // one (Roslyn 733dd14b5694's `BuildRequest.Create`; a server from after Roslyn
            // #86326 asks none, and one that refuses it is left to the client).
            var arguments = new List<(int Id, int At, string Value)> { (0x51147221, 0, Directory.GetCurrentDirectory()), (0x51147226, 0, Path.GetTempPath()) };
            if (Environment.GetEnvironmentVariable("LIB") is string lib) arguments.Add((0x51147223, 0, lib));
            for (int at = 4; at < lines.Length; at++) arguments.Add((0x51147222, at - 4, lines[at].Trim()));
            using var body = new MemoryStream();
            using (var writer = new BinaryWriter(body, Encoding.Unicode, leaveOpen: true))
            {
                writer.Write(Guid.NewGuid().ToString());
                writer.Write(0x44532521u);
                writer.Write(lines[2]);
                writer.Write(arguments.Count);
                foreach (var (id, at, value) in arguments)
                {
                    writer.Write(id);
                    writer.Write(at);
                    writer.Write(value.Length);
                    writer.Write(value.ToCharArray());
                }
            }
            var sent = new byte[4 + body.Length];
            BitConverter.TryWriteBytes(sent, checked((int)body.Length));
            body.ToArray().CopyTo(sent, 4);
            var answering = CompileServer.Answer(stream, sent);
            if (CompileServer.Stands(answering, stream) is string stands)
            {
                failure = stands;
                return -1;
            }
            byte[] answer = answering.GetAwaiter().GetResult();
            using var reader = new BinaryReader(new MemoryStream(answer), Encoding.Unicode);
            // 1 is a compile that was done; every other answer is the client's to take.
            int kind = reader.ReadInt32();
            if (kind != 1)
            {
                // A refusal says why (`RejectedBuildResponse`).
                string why = kind == 4 && reader.ReadInt32() is int n and >= 0 ? ": " + new string(reader.ReadChars(n)) : "";
                failure = $"the compiler's server answered {kind}{why}";
                return -1;
            }
            int code = reader.ReadInt32();
            reader.ReadBoolean();
            int count = reader.ReadInt32();
            File.WriteAllText(lines[3], count < 0 ? "" : new string(reader.ReadChars(count)));
            return code;
        }
        catch (Exception e)
        {
            failure = e.GetType().Name + ": " + e.Message;
            return -1;
        }
    }

    /// The pipe of the server the compiler in `folder` starts for this person: a SHA-256 of
    /// who they are and the folder, as `BuildServerConnection.GetPipeName` names it.
    static string PipeName(string folder)
    {
        string said = $"{Environment.UserName}.{false}.{folder.TrimEnd(Path.DirectorySeparatorChar).ToLowerInvariant()}";
        return Convert.ToBase64String(System.Security.Cryptography.SHA256.HashData(Encoding.UTF8.GetBytes(said))).Replace("/", "_").Replace("=", string.Empty);
    }

    /// Whether the server of this pipe runs: whether its mutex is held, named as
    /// `BuildServerConnection.GetServerMutexName` names it and asked as `ServerNamedMutex.WasOpen`
    /// asks (Roslyn 297acf93, the SDK's).
    static bool Running(string pipe)
    {
        try
        {
            if (!System.Threading.Mutex.TryOpenExisting($"Global\\{pipe}.server", out var mutex)) return false;
            mutex.Dispose();
            return true;
        }
        catch (Exception)
        {
            return false;
        }
    }

    /// Writes as much of `text` as there is room for, and answers how long all of it is.
    static int Put(string text, byte* to, int room)
    {
        byte[] bytes = Encoding.UTF8.GetBytes(text);
        int count = Math.Min(bytes.Length, room);
        bytes.AsSpan(0, count).CopyTo(new Span<byte>(to, count));
        return bytes.Length;
    }
}

/// The compiler's server at the other end of a pipe: what it answers, and whether it works.
/// Beside [`Host`] and not in it, for nothing waits in `unsafe` code.
static class CompileServer
{
    /// The server's answer to `request`, without the length before it.
    public static async Task<byte[]> Answer(Stream stream, byte[] request)
    {
        await stream.WriteAsync(request).ConfigureAwait(false);
        var length = new byte[4];
        await stream.ReadExactlyAsync(length).ConfigureAwait(false);
        var answer = new byte[BitConverter.ToUInt32(length)];
        await stream.ReadExactlyAsync(answer).ConfigureAwait(false);
        return answer;
    }

    /// Waits for `answering` as long as the server at the other end of `stream` works: why no
    /// longer, or null once it is there. A server that ends closes the connection, which is an
    /// answer. One that lives and never answers (stopped, or stuck) does not, and its client
    /// waited for ever. What tells it from one that is slow is what the system gave it, not a
    /// clock: a compile takes hundreds of milliseconds of the processor in each second, on a
    /// machine with a hundred programs waiting too, and one that waits for its memory to be read
    /// back takes a fault for each page; one that stands still takes neither. So one given less
    /// than `Idle` and `Pages` in `Quiet` seconds is ended here, for nobody it serves would
    /// have an answer, and the next compile starts another. One that works and has not answered
    /// in `Most` seconds is left to those it does answer. `csharp/server.rs` tells the two by
    /// how they begin.
    public static string? Stands(Task answering, NamedPipeClientStream stream)
    {
        const int Most = 180, Pages = 50;
        // A test of it sets less, and waits as long as it must.
        int quiet = int.TryParse(Environment.GetEnvironmentVariable("FROST_CSHARP_QUIET"), out int set) && set > 0 ? set : 10;
        TimeSpan Idle = TimeSpan.FromMilliseconds(20);
        Process? server = null;
        (TimeSpan Time, long Faults)? before = null;
        try
        {
            for (int second = 0; ; second++)
            {
                // Most answers come within the first second, and nothing is asked of the system
                // then. A task that failed is an answer: what it threw is the caller's to say.
                if (Task.WaitAny([answering], 1000) == 0) return null;
                if (second == 0) server = Server(stream);
                if (second == Most) return $"{Named}{server?.Id}) has not answered for {Most} seconds";
                if (server == null || second % quiet != 0) continue;
                var now = Given(server);
                if (before is var (time, faults) && now.Time - time < Idle && now.Faults - faults < Pages)
                {
                    string ended = "and was ended";
                    try { server.Kill(); }
                    catch (Exception e) { ended = $"and could not be ended ({e.Message})"; }
                    return $"{Named}{server.Id}) did nothing for {quiet} seconds {ended}";
                }
                before = now;
            }
        }
        finally
        {
            server?.Dispose();
        }
    }

    /// How a failure of a server that runs begins.
    const string Named = "the C# compiler's server (process ";

    /// The processor time a process has had, and how many of its pages were not there when it
    /// wanted them.
    static (TimeSpan Time, long Faults) Given(Process process)
    {
        process.Refresh();
        long faults;
        if (OperatingSystem.IsMacOS())
        {
            // `struct proc_taskinfo`: six numbers of 8 bytes, then its policy and its faults.
            var told = new int[24];
            faults = proc_pidinfo(process.Id, 4, 0, told, 96) == 96 ? told[13] : 0;
        }
        else
        {
            // After the program's name, which may hold anything: its state, seven numbers, the
            // faults that read nothing, its children's, and those that read a disk.
            string stat = File.ReadAllText($"/proc/{process.Id}/stat");
            string[] told = stat[(stat.LastIndexOf(')') + 2)..].Split(' ');
            faults = long.Parse(told[7]) + long.Parse(told[9]);
        }
        return (process.TotalProcessorTime, faults);
    }

    [DllImport("libSystem")]
    static extern int proc_pidinfo(int pid, int flavor, ulong arg, int[] buffer, int size);

    /// The compiler's server at the other end of a pipe, as the system says who that is
    /// (`LOCAL_PEERPID` on macOS, the first number of Linux's `SO_PEERCRED`): null when it does
    /// not say, or it is another program.
    static Process? Server(NamedPipeClientStream stream)
    {
        try
        {
            using var socket = new Socket(new SafeSocketHandle(stream.SafePipeHandle.DangerousGetHandle(), ownsHandle: false));
            Span<byte> said = stackalloc byte[12];
            socket.GetRawSocketOption(OperatingSystem.IsMacOS() ? 0 : 1, OperatingSystem.IsMacOS() ? 2 : 17, said);
            var process = Process.GetProcessById(BitConverter.ToInt32(said));
            if (process.ProcessName is "VBCSCompiler" or "dotnet") return process;
            process.Dispose();
        }
        catch (Exception)
        {
        }
        return null;
    }
}
