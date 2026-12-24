// Export-time driver: the same generator and semantic walk used by hosted C#.
// Arguments: compiler folder, references, generator, schema, source list, output, and
// the symbols the script is compiled with, between semicolons; or, for many scripts in one
// process, the compiler folder and `--serve` (`Serve`). It writes `verdict.txt`
// beside the output: `whole`, with the trees in the output, or why the script is not.
using System;
using System.IO;
using System.Linq;
using System.Runtime.Loader;
using System.Threading;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.Text;

public static class FusionExport
{
    public static int Main(string[] args)
    {
        // The compiler's own assemblies are in the SDK, not beside this program.
        string compiler = args[0];
        AssemblyLoadContext.Default.Resolving += (context, name) =>
        {
            string file = Path.Combine(compiler, name.Name + ".dll");
            return File.Exists(file) ? context.LoadFromAssemblyPath(file) : null;
        };
        return args.Length > 1 && args[1] == "--serve" ? Serve(args) : Run(args);
    }

    // One walker for many scripts: `--serve REFERENCES GENERATOR DEFINES FOLDER`, then on
    // standard input a line a batch, the folders of its scripts between tabs, each written as
    // the one-script walk's FOLDER is (`fusion.rs`). Each is walked as if it were FOLDER, so
    // what it makes is the same bytes, written into its own folder: `trees.ir` and
    // `verdict.txt`, or what the compiler said into `said.txt`. The batch's scripts are
    // walked at once, and `done` is written when all are. The references, the generator
    // and the libraries' parsed text are read once for all. It ends when standard input
    // does: with the program that started it.
    static int Serve(string[] args)
    {
        var references = References(args[2]);
        var generator = Generator(args[3]);
        string defines = args[4], folder = args[5];
        var parsed = new System.Collections.Concurrent.ConcurrentDictionary<(string, string), SyntaxTree>();
        string? line;
        while ((line = Console.In.ReadLine()) != null)
        {
            string[] batch = line.Split('\t', StringSplitOptions.RemoveEmptyEntries);
            var cpu = Environment.CpuUsage.TotalTime;
            Array.Clear(took);
            // Libraries met in an earlier batch and not in this one are let go.
            var used = new System.Collections.Concurrent.ConcurrentDictionary<(string, string), bool>();
            System.Threading.Tasks.Parallel.ForEach(batch, job =>
            {
                string said = Path.Combine(job, "said.txt");
                using var log = new StringWriter();
                try
                {
                    string[] sources = File.ReadAllLines(Path.Combine(job, "sources.txt"));
                    // Each source as the one-script walk names it: in FOLDER.
                    string[] named = sources.Select(file => Path.Combine(folder, Path.GetFileName(file))).ToArray();
                    SyntaxTree Tree(int at)
                    {
                        string text = File.ReadAllText(Path.Combine(job, Path.GetFileName(sources[at])));
                        if (at == 0) return CSharpSyntaxTree.ParseText(text, Options(defines), path: named[at]);
                        used[(named[at], text)] = true;
                        return parsed.GetOrAdd((named[at], text), key => CSharpSyntaxTree.ParseText(key.Item2, Options(defines), path: key.Item1));
                    }
                    long began = System.Diagnostics.Stopwatch.GetTimestamp();
                    var trees = Enumerable.Range(0, sources.Length).Select(Tree).ToArray();
                    Took(0, ref began);
                    Walk(references, generator, Path.Combine(job, "schema.txt"), trees, named, Path.Combine(job, "trees.ir"), log);
                }
                catch (Exception e) { log.WriteLine(e.ToString()); }
                File.WriteAllText(said, log.ToString());
            });
            foreach (var key in parsed.Keys.Where(key => !used.ContainsKey(key)).ToList()) parsed.TryRemove(key, out _);
            Took(6, (Environment.CpuUsage.TotalTime - cpu).Ticks);
            Console.Out.WriteLine("done " + string.Join(" ", took.Select(ticks => ticks / 10)));
            Console.Out.Flush();
        }
        return 0;
    }

    // How long each part of the batch's walks took, added up over its scripts, in .NET's ticks
    // (ten a microsecond), in the order `fusion.rs`'s `WALKED` names them.
    static readonly long[] took = new long[7];
    static void Took(int part, long ticks) => Interlocked.Add(ref took[part], ticks);
    static void Took(int part, ref long began)
    {
        long now = System.Diagnostics.Stopwatch.GetTimestamp();
        Took(part, System.Diagnostics.Stopwatch.GetElapsedTime(began, now).Ticks);
        began = now;
    }

    static System.Collections.Generic.List<MetadataReference> References(string list) =>
        File.ReadAllLines(list).Where(l => l.StartsWith("-r:"))
            .Select(l => (MetadataReference)MetadataReference.CreateFromFile(l.Substring(3).Trim('"'))).ToList();

    static Type Generator(string path) =>
        AssemblyLoadContext.Default.LoadFromAssemblyPath(Path.GetFullPath(path)).GetType("Bindings")!;

    // The generator's handles take the place of calls (`Handles.cs`), which the compiler
    // allows only in a namespace it was told of, as the host's own compile tells it.
    // What `frost` compiles a script with and every export's project defines (`sdk.rs`'s
    // `defined`): code under `#if` is the same code here.
    static CSharpParseOptions Options(string defines) =>
        new CSharpParseOptions(LanguageVersion.Latest, preprocessorSymbols: defines.Split(';')).WithFeatures(new[] { new System.Collections.Generic.KeyValuePair<string, string>("InterceptorsNamespaces", "Coldwave.Generated") });

    sealed class Schema : AdditionalText
    {
        readonly string path;
        public Schema(string path) => this.path = path;
        public override string Path => path;
        public override SourceText GetText(CancellationToken cancel = default) => SourceText.From(File.ReadAllText(path));
    }

    /// The game's libraries, as the generator reads them: every source after the script.
    sealed class Libraries : AdditionalText
    {
        readonly string text;
        public Libraries(string[] sources) => text = string.Join("\n", sources.Skip(1).Select(System.IO.Path.GetFullPath));
        public override string Path => "libraries.txt";
        public override SourceText GetText(CancellationToken cancel = default) => SourceText.From(text);
    }

    static int Run(string[] args)
    {
        // The script and its libraries, one source path per line.
        string[] sources = File.ReadAllLines(args[4]);
        var trees = sources.Select(file => CSharpSyntaxTree.ParseText(File.ReadAllText(file), Options(args[6]), path: file)).ToArray();
        return Walk(References(args[1]), Generator(args[2]), args[3], trees, sources, args[5], Console.Error);
    }

    /// Walks one script (`trees[0]`) with its libraries: `sources` are their paths, the
    /// output's folder gets `verdict.txt`. 1 when the compiler refused it, said to `log`.
    static int Walk(System.Collections.Generic.IEnumerable<MetadataReference> references, Type bindings, string schema, SyntaxTree[] trees, string[] sources, string output, TextWriter log)
    {
        long began = System.Diagnostics.Stopwatch.GetTimestamp();
        var options = (CSharpParseOptions)trees[0].Options;
        // The libraries first and the script last, as `frost` compiles a script for .NET
        // (`compiled.rs`): the order the walk numbers classes in and keeps static fields in
        // (`Classes`, `KeptFields`), so the world keeps an object of a library's class with
        // the number .NET gives it.
        Compilation compilation = CSharpCompilation.Create("script", trees.Skip(1).Append(trees[0]), references,
            new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary, allowUnsafe: true));
        // The same generator the engine runs: the columns' structs come from the schema. One
        // driver for every script of the walker, each run handed the next: what the engine's
        // library writes (its files, the same text for every script) is parsed once, and
        // every transform that reads a meaning runs again on each compilation (Roslyn's
        // `PredicateSyntaxStrategy`: "we never consider the input to the transform as
        // cached"), so what it writes is what a new driver writes, byte for byte.
        var texts = new AdditionalText[] { new Schema(schema), new Libraries(sources) };
        GeneratorDriver driver = Driven.Latest(bindings, options).ReplaceAdditionalTexts(System.Collections.Immutable.ImmutableArray.Create(texts));
        Driven.Ran(driver.RunGeneratorsAndUpdateCompilation(compilation, out compilation, out _));
        Took(1, ref began);
        // What the compiler says of the declarations. The bodies are not bound for it again:
        // a script is walked only as a host holds it, which is once its compile under .NET
        // (the same compiler, generator, references, symbols and libraries) had no error
        // (`csharp.rs` keeps a version after its assembly loaded), and binding every body of
        // the script, its libraries and the engine's library once more took a third of the walk.
        var wrong = compilation.GetParseDiagnostics().Concat(compilation.GetDeclarationDiagnostics()).Where(d => d.Severity == DiagnosticSeverity.Error).ToList();
        if (wrong.Count > 0)
        {
            foreach (Diagnostic d in wrong) log.WriteLine(d.ToString());
            return 1;
        }
        Took(2, ref began);
        // Every method of the script and its libraries is tried, marked or not: the script is
        // Fusion's when all of them compile, and otherwise the first that did not says why.
        var walk = new Fusion(auto: true) { Script = trees[0] };
        foreach (SyntaxTree tree in compilation.SyntaxTrees) walk.Walk(compilation.GetSemanticModel(tree));
        Took(3, ref began);
        walk.Finish();
        Took(4, ref began);
        string At(Location where) => $"{Path.GetFileName(where.SourceTree?.FilePath)} line {where.GetLineSpan().StartLinePosition.Line + 1}";
        // The source files are written `source-N-NAME`: the reason names the game's own file.
        string Said(string at) => System.Text.RegularExpressions.Regex.Replace(at, @"^source-\d+-", "");
        var refused = walk.Refused.Select(r => $"{Said(At(r.Where))}: {r.What}")
            .Concat(walk.Verdicts.Where(v => !v.Beginning && !v.Compiled).Select(v => $"`{v.Method.ContainingType.Name}.{v.Method.Name}` ({Said(At(v.Where))}) "
                + (v.Refusals.Count > 0 ? $"has {Said(At(v.Refusals[0].Where))}: {v.Refusals[0].What}" : $"calls `{v.Through?.ContainingType.Name}.{v.Through?.Name}`, which is not compiled")))
            .ToList();
        if (refused.Count == 0 && walk.Steps == "") refused.Add($"{Said(Path.GetFileName(trees[0].FilePath))} has no `Step` Fusion compiles");
        // A put back empties the static fields the world keeps (a marked class's) and makes
        // them again: it would empty the module's own (another class's) beside them.
        var statics = walk.Code.Split('\n').Where(line => line.StartsWith("(static ")).ToList();
        if (refused.Count == 0 && statics.Any(line => line.EndsWith(" own)")) && statics.Any(line => !line.EndsWith(" own)")))
            refused.Add("its static fields are of classes marked `[FusionCompile]`, which the world keeps, and of classes not marked, which it does not: a put back would empty both");
        string verdict = Path.Combine(Path.GetDirectoryName(Path.GetFullPath(output))!, "verdict.txt");
        if (refused.Count > 0)
        {
            // How many of how many, then the first: what the export and `frost check` say.
            int tried = walk.Verdicts.Count(v => !v.Beginning);
            File.WriteAllText(verdict, $"{tried - walk.Verdicts.Count(v => !v.Beginning && !v.Compiled)} of {tried} methods compile; {refused[0]}\n");
            return 0;
        }
        File.WriteAllText(verdict, "whole\n");
        // Which columns the script may write, as the generator found it for every host
        // (`Written.cs`): the same list under .NET and in what Fusion compiled.
        string wants = compilation.GetTypeByMetadataName("Coldwave.Entry")?.GetMembers("Wants").OfType<IFieldSymbol>()
            .FirstOrDefault()?.ConstantValue as string ?? "";
        string writes = string.Concat(wants.Split('\n').Where(line => line.Contains("\twrites"))
            .Select(line => $"(writes {line.Replace("\twrites", "")})\n"));
        File.WriteAllText(output, walk.Code + walk.Steps + writes);
        Took(5, ref began);
        return 0;
    }

    /// The generator's driver the walker's scripts share: the latest run of it, which the
    /// next script starts from (a driver is a value: scripts walked at once each take one).
    static class Driven
    {
        static GeneratorDriver? latest;

        public static GeneratorDriver Latest(Type bindings, CSharpParseOptions options) => Volatile.Read(ref latest)
            ?? CSharpGeneratorDriver.Create(new[] { ((IIncrementalGenerator)Activator.CreateInstance(bindings)!).AsSourceGenerator() }, parseOptions: options);

        public static void Ran(GeneratorDriver driver) => Volatile.Write(ref latest, driver);
    }
}
