// Coldwave.Testing: a unit test's hold on a game. Written by `frost add tests`, which writes
// it again when the engine changes it: it is the engine's file, and your tests are yours.
//
// `Game.Load` starts the game in `frost serve`, the engine's headless session (the one an
// editor and an agent drive), so the game's C# runs on the engine's own C# host exactly as
// under `frost run`. A test moves it by steps, sets input, reads and writes the world with
// the names a script uses, and asserts with xUnit. There is no clock: a game played the same
// steps with the same input comes to the same world on every run and every machine.
//
// `Game.Load(path, fusion: true)` plays the game twice: under .NET, and with every class
// marked `[FusionCompile]` run as Fusion's machine code, as a desktop export with
// `fusion = "native"` ships it. Every write goes to both, every step is taken on both, and
// after each step the two worlds must be the same to the bit, or `Step` throws
// `FusionDiffers` naming the step and the first value that differs.
//
// The `frost` started is the one `FROST` names (`frost test` sets it), or else `frost` on
// the PATH. See "Testing your C#" in the engine's guide, and `frost reference csharp`.
#nullable enable
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Coldwave.Testing
{
    /// A thing of the game, by the engine's id for it (`e12.0`), or `Thing.None`.
    public readonly record struct Thing(string? Id)
    {
        /// No thing: what `Find` gives for a name no thing has.
        public static Thing None => default;
        /// Whether this is no thing.
        public bool IsNone => Id == null;
        public override string ToString() => Id ?? "none";
    }

    /// What the engine refused, in its own sentence (an `E` code and what to change).
    public sealed class EngineError : Exception
    {
        /// The engine's code for it (`E0414`), when it gave one.
        public string? Code { get; }
        public EngineError(string message, string? code = null) : base(message) { Code = code; }
    }

    /// A step after which the game through Fusion is not the game under .NET.
    public sealed class FusionDiffers : Exception
    {
        /// The step after which the two worlds first differ.
        public int Step { get; }
        public FusionDiffers(int step, string message) : base(message) { Step = step; }
    }

    /// The game, played headless by the engine for as long as the test holds it.
    public sealed class Game : IDisposable
    {
        readonly Session dotnet;
        readonly Session? fused;

        Game(Session dotnet, Session? fused)
        {
            this.dotnet = dotnet;
            this.fused = fused;
        }

        /// Loads the game of a project file, at its step 0. A relative path is found from
        /// the folder the tests run in and each folder above it, so `Game.Load("game.toml")`
        /// finds the game whose `tests/` this is. With `fusion`, the game is also played
        /// with its `[FusionCompile]` classes as Fusion's machine code and held to .NET
        /// at every step.
        public static Game Load(string project, bool fusion = false)
        {
            string path = Found(project);
            var dotnet = new Session(path, fusion: false);
            Session? fused = null;
            try
            {
                if (fusion) fused = new Session(path, fusion: true);
            }
            catch
            {
                dotnet.Dispose();
                throw;
            }
            return new Game(dotnet, fused);
        }

        /// The step the game stands at: 0 when loaded.
        public int Steps { get; private set; }

        /// Plays `steps` steps of 1/60 s with the input held now. Returns the step it is at.
        public int Step(int steps = 1)
        {
            if (steps < 0) throw new ArgumentOutOfRangeException(nameof(steps), "a game steps on, never back");
            if (fused == null)
            {
                if (steps > 0) Steps = dotnet.Ask("game.step", new JsonObject { ["steps"] = steps })["step"]!.GetValue<int>();
                return Steps;
            }
            for (int i = 0; i < steps; i++)
            {
                var asked = new JsonObject { ["steps"] = 1 };
                string net = dotnet.Ask("game.step", asked)["checksum"]!.GetValue<string>();
                string fusion = fused.Ask("game.step", asked)["checksum"]!.GetValue<string>();
                Steps++;
                if (net != fusion) throw new FusionDiffers(Steps, $"after step {Steps} the game through Fusion is not the game under .NET: {Differs()}");
            }
            return Steps;
        }

        /// The thing with this name, or `Thing.None`.
        public Thing Find(string name)
        {
            try
            {
                return new Thing(dotnet.Ask("world.get", new JsonObject { ["entity"] = name })["entity"]!.GetValue<string>());
            }
            catch (EngineError error) when (error.Code == "E0414")
            {
                return Thing.None;
            }
        }

        /// Every thing that has all these components, in the world's order.
        public Thing[] With(params string[] components)
        {
            var asked = new JsonObject { ["with"] = new JsonArray(components.Select(c => (JsonNode)c).ToArray()), ["limit"] = 1_000_000 };
            return dotnet.Ask("world.query", asked)["entities"]!.AsArray().Select(e => new Thing(e!["id"]!.GetValue<string>())).ToArray();
        }

        /// Whether the thing has the component.
        public bool Has(Thing thing, string component) => Fields(thing).ContainsKey(component);

        /// A number field of a component of a thing (`World.Get` in a script).
        public double Get(Thing thing, string component, string field) => Field(thing, component, field).GetValue<double>();

        /// A true-or-false field (`World.GetBool`).
        public bool GetBool(Thing thing, string component, string field) => Field(thing, component, field).GetValue<bool>();

        /// A text field (`World.GetText`).
        public string GetText(Thing thing, string component, string field) => Field(thing, component, field).GetValue<string>();

        /// Writes a field of a thing (`World.Set`).
        public void Set(Thing thing, string component, string field, double value) => Write(thing, component, field, value);
        public void Set(Thing thing, string component, string field, bool value) => Write(thing, component, field, value);
        public void Set(Thing thing, string component, string field, string value) => Write(thing, component, field, value);

        /// Makes a thing with these components, each with its fields' defaults, named `name`
        /// (or no name, for null). It is in the world at once.
        public Thing Spawn(string? name, params string[] components)
        {
            var parts = new JsonObject();
            foreach (string component in components) parts[component] = new JsonObject();
            var asked = new JsonObject { ["components"] = parts };
            if (name != null) asked["name"] = name;
            return new Thing(Both("world.spawn", asked)["entity"]!.GetValue<string>());
        }

        /// Takes a thing out of the world (`World.Despawn`).
        public void Despawn(Thing thing) => Both("world.despawn", new JsonObject { ["entity"] = Id(thing) });

        /// Holds an input action at a value, as a player would, until it is held again:
        /// `Hold("fire")` presses it, `Hold("fire", 0)` lets go, `Hold("move_x", -1)` steers.
        public void Hold(string action, double value = 1, int player = 0)
            => Both("input.set", new JsonObject { ["player"] = player, ["action"] = action, ["value"] = value });

        /// A field of what a script keeps between steps: its `[State]` struct in C#, its
        /// `state` in Luau; true is 1 and false 0. `script` names the script when two keep
        /// a field of that name.
        public double Kept(string field, string? script = null)
        {
            var states = dotnet.Ask("script.state", new JsonObject())["states"]!.AsObject();
            var holding = states.Where(s => (script == null || s.Key == script) && s.Value is JsonObject kept && kept.ContainsKey(field)).ToList();
            if (holding.Count == 1)
                return holding[0].Value![field]!.GetValueKind() switch
                {
                    JsonValueKind.True => 1,
                    JsonValueKind.False => 0,
                    _ => holding[0].Value![field]!.GetValue<double>(),
                };
            string scripts = string.Join(", ", states.Select(s => s.Key));
            throw new EngineError(holding.Count == 0
                ? $"no script keeps a field `{field}`{(script == null ? "" : $" in {script}")}: the scripts are {scripts}"
                : $"{string.Join(" and ", holding.Select(s => s.Key))} each keep `{field}`: name the script, `Kept(\"{field}\", \"{holding[0].Key}\")`");
        }

        /// The world's checksum now, as `frost run` prints it.
        public string Checksum => dotnet.Ask("world.checksum", new JsonObject())["checksum"]!.GetValue<string>();

        public void Dispose()
        {
            dotnet.Dispose();
            fused?.Dispose();
        }

        JsonObject Fields(Thing thing) => dotnet.Ask("world.get", new JsonObject { ["entity"] = Id(thing) })["components"]!.AsObject();

        JsonNode Field(Thing thing, string component, string field)
        {
            var components = Fields(thing);
            if (components[component] is not JsonObject fields)
                throw new EngineError($"{thing} has no {component}: it has {string.Join(", ", components.Select(c => c.Key))}");
            return fields[field] ?? throw new EngineError($"{component} has no field `{field}`: it has {string.Join(", ", fields.Select(f => f.Key))}");
        }

        void Write(Thing thing, string component, string field, JsonNode value)
            => Both("world.set", new JsonObject { ["entity"] = Id(thing), ["component"] = component, ["field"] = field, ["value"] = value });

        static string Id(Thing thing) => thing.Id ?? throw new EngineError("that is no thing (`Thing.None`): `Find` found none of that name");

        /// Asks both games, when there are two, and answers .NET's.
        JsonNode Both(string command, JsonObject asked)
        {
            JsonNode answer = dotnet.Ask(command, asked);
            fused?.Ask(command, asked);
            return answer;
        }

        /// The first value that differs between the two games, narrowed by the world's
        /// checksum of one part at a time: a component, then its field, then the thing.
        string Differs()
        {
            string Sum(Session session, string part) =>
                session.Ask("world.checksum", new JsonObject { ["only"] = new JsonArray(part) })["checksum"]!.GetValue<string>();
            bool Same(string part) => Sum(dotnet, part) == Sum(fused!, part);
            foreach (var component in dotnet.Ask("world.components", new JsonObject())["components"]!.AsArray())
            {
                string name = component!["name"]!.GetValue<string>();
                if (Same(name)) continue;
                foreach (var each in component["fields"]!.AsArray())
                {
                    string field = $"{name}.{each!["name"]!.GetValue<string>()}";
                    if (Same(field)) continue;
                    var asked = new JsonObject { ["with"] = new JsonArray(name), ["fields"] = new JsonArray(field), ["limit"] = 1_000_000 };
                    var net = dotnet.Ask("world.query", asked)["entities"]!.AsArray();
                    var fusion = fused!.Ask("world.query", asked)["entities"]!.AsArray();
                    for (int i = 0; i < Math.Min(net.Count, fusion.Count); i++)
                    {
                        string a = net[i]!["components"]![name]!.ToJsonString(), b = fusion[i]!["components"]![name]!.ToJsonString();
                        if (a != b) return $"{field} of {Named(net[i]!)} is {Value(fusion[i]!, name)} through Fusion and {Value(net[i]!, name)} under .NET";
                    }
                    return $"{field} differs";
                }
                return $"{name} differs";
            }
            if (!Same("state"))
            {
                var net = dotnet.Ask("script.state", new JsonObject())["states"]!.AsObject();
                var fusion = fused!.Ask("script.state", new JsonObject())["states"]!.AsObject();
                foreach (var (script, kept) in net)
                    foreach (var (key, value) in kept as JsonObject ?? new JsonObject())
                    {
                        string a = value?.ToJsonString() ?? "null", b = fusion[script]?[key]?.ToJsonString() ?? "nothing";
                        if (a != b) return $"`{key}` that {script} keeps is {b} through Fusion and {a} under .NET";
                    }
                return "what the scripts keep differs";
            }
            foreach (string part in new[] { "entities", "names", "random", "meshes", "captures" })
                if (!Same(part)) return part switch
                {
                    "entities" => "which things are alive differs",
                    "names" => "the things' names differ",
                    "random" => "the game's random source has drawn differently",
                    _ => $"the world's {part} differ",
                };
            return "the world's checksum differs";
        }

        static string Named(JsonNode entity) =>
            entity["name"] is JsonNode name ? $"{name.GetValue<string>()} ({entity["id"]})" : entity["id"]!.GetValue<string>();

        static string Value(JsonNode entity, string component) =>
            entity["components"]![component]!.AsObject().First().Value?.ToJsonString() ?? "null";

        /// `project` as it is, or found from the tests' folder and each folder above it.
        static string Found(string project)
        {
            if (Path.IsPathRooted(project) || File.Exists(project)) return Path.GetFullPath(project);
            for (var folder = new DirectoryInfo(AppContext.BaseDirectory); folder != null; folder = folder.Parent)
            {
                string there = Path.Combine(folder.FullName, project);
                if (File.Exists(there)) return there;
            }
            throw new FileNotFoundException($"no `{project}` here ({Directory.GetCurrentDirectory()}) or above the tests' folder ({AppContext.BaseDirectory})", project);
        }
    }

    /// One `frost serve`: the engine's protocol, JSON-RPC 2.0, a line each way.
    sealed class Session : IDisposable
    {
        readonly Process process;
        readonly StringBuilder said = new();
        int asked;

        public Session(string project, bool fusion)
        {
            string frost = Environment.GetEnvironmentVariable("FROST") is { Length: > 0 } named ? named : "frost";
            var start = new ProcessStartInfo(frost)
            {
                RedirectStandardInput = true,
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                UseShellExecute = false,
                StandardOutputEncoding = new UTF8Encoding(false),
                StandardInputEncoding = new UTF8Encoding(false),
            };
            start.ArgumentList.Add("serve");
            start.ArgumentList.Add(project);
            if (fusion) start.ArgumentList.Add("--fusion");
            try
            {
                process = Process.Start(start)!;
            }
            catch (Exception error)
            {
                throw new EngineError($"`{frost}` could not be started ({error.Message}): put `frost` with C# on the PATH, or name it with FROST");
            }
            // What the engine says on standard error: kept, to tell why it stopped.
            process.ErrorDataReceived += (_, line) => { if (line.Data != null) lock (said) said.AppendLine(line.Data); };
            process.BeginErrorReadLine();
        }

        public JsonNode Ask(string command, JsonObject parameters)
        {
            int id = ++asked;
            var request = new JsonObject { ["jsonrpc"] = "2.0", ["id"] = id, ["method"] = command, ["params"] = parameters.DeepClone() };
            try
            {
                process.StandardInput.WriteLine(request.ToJsonString());
                process.StandardInput.Flush();
            }
            catch (IOException)
            {
                throw Stopped();
            }
            while (process.StandardOutput.ReadLine() is string line)
            {
                if (JsonNode.Parse(line) is not JsonObject answer || answer["id"]?.GetValue<int>() != id) continue;
                if (answer["error"] is JsonNode error)
                    throw new EngineError(error["message"]?.GetValue<string>() ?? error.ToJsonString(), error["data"]?["code"]?.GetValue<string>());
                return answer["result"] ?? new JsonObject();
            }
            throw Stopped();
        }

        EngineError Stopped()
        {
            process.WaitForExit(10_000);
            string why;
            lock (said) why = said.ToString().Trim();
            return new EngineError(why.Length > 0 ? why : "`frost serve` stopped and said nothing");
        }

        public void Dispose()
        {
            try { process.StandardInput.Close(); } catch (IOException) { }
            if (!process.WaitForExit(10_000)) process.Kill(entireProcessTree: true);
            process.Dispose();
        }
    }
}
