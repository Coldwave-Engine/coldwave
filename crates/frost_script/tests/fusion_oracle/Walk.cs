// Test driver of the repository walk: it gives a script to the walk the engine
// itself refuses by (crates/frost_script/dotnet/Fusion.*.cs, compiled into this program from
// those same files) and writes down the trees the walk produced: the script's own methods,
// then what the engine's generator wrote for it that is `[FusionCompile]` too (a part's `Row`,
// `Thing` and `Slot`).
//
//   dotnet Walk.dll COMPILER_FOLDER references.rsp Coldwave.Generator.dll schema.txt script.cs out.ir [--while] [--auto]
//
// `--auto` tries every method, marked or not, and prints each one's verdict: its file, line
// and name, then `compiled` (and `alone` when it can be called by itself) or what stopped it;
// with `--functions` its name in the trees follows.
// `--kinds` is the audit's (`kinds.txt`): every kind of operation the compiler has
// (`kind NAME`), each kind met in a method of the script's that compiled (`met NAME
// file.cs Class.Method`, the first such method of each file), and the kind of the
// operation at each place something was refused (`refused NAME file.cs`). An operation the
// compiler has no kind for is named after its syntax (`None/StackAllocArrayCreationExpression`).
using System;
using System.IO;
using System.Linq;
using System.Runtime.Loader;
using System.Threading;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.Operations;
using Microsoft.CodeAnalysis.Text;

public static class Program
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
        return Run(args);
    }

    sealed class Schema : AdditionalText
    {
        readonly string path;
        public Schema(string path) => this.path = path;
        public override string Path => path;
        public override SourceText GetText(CancellationToken cancel = default) => SourceText.From(File.ReadAllText(path));
    }

    static string Kind(IOperation op) => op.Kind == OperationKind.None ? "None/" + op.Syntax.Kind() : op.Kind.ToString();

    // A class's beginning has no line of its own among the verdicts (no script names it), so
    // a method that calls one that did not compile says what stopped it: its first refusal,
    // or what it calls that did not compile.
    static string Begins(Fusion walk, IMethodSymbol? through)
    {
        var begins = walk.Verdicts.FirstOrDefault(v => v.Beginning && SymbolEqualityComparer.Default.Equals(v.Method, through));
        if (begins == null) return "";
        if (begins.Refusals.Count == 0)
            return begins.Through == null ? "" : $" (it calls `{begins.Through.ContainingType.Name}.{begins.Through.Name}`, which is not compiled)";
        var at = begins.Refusals[0].Where.GetLineSpan();
        return $" ({Path.GetFileName(at.Path)} line {at.StartLinePosition.Line + 1}: {begins.Refusals[0].What})";
    }

    static void Kinds(Fusion walk, Compilation compilation)
    {
        // Each kind once, by the name the compiler writes it with (a few have two names).
        foreach (string name in Enum.GetValues(typeof(OperationKind)).Cast<OperationKind>().Select(kind => kind.ToString()).Distinct()) Console.WriteLine($"kind {name}");
        var met = new System.Collections.Generic.HashSet<string>();
        foreach (var verdict in walk.Verdicts.Where(v => v.Compiled && !v.Beginning))
        {
            SyntaxNode? syntax = verdict.Method.OriginalDefinition.DeclaringSyntaxReferences.FirstOrDefault()?.GetSyntax();
            if (syntax == null || syntax.SyntaxTree.FilePath.EndsWith(".g.cs")) continue;
            IOperation? body = compilation.GetSemanticModel(syntax.SyntaxTree).GetOperation(syntax);
            string file = Path.GetFileName(syntax.SyntaxTree.FilePath);
            foreach (IOperation op in body?.DescendantsAndSelf() ?? Enumerable.Empty<IOperation>())
                if (met.Add(file + " " + Kind(op))) Console.WriteLine($"met {Kind(op)} {file} {verdict.Method.ContainingType.Name}.{verdict.Method.Name}");
        }
        var refusals = walk.Refused.Select(r => r.Where).Concat(walk.Verdicts.SelectMany(v => v.Refusals.Select(r => r.Where))).Distinct();
        foreach (Location where in refusals)
        {
            if (where.SourceTree == null || where.SourceTree.FilePath.EndsWith(".g.cs")) continue;
            SemanticModel model = compilation.GetSemanticModel(where.SourceTree);
            // The operation of the node the refusal names: the outermost one of exactly its span.
            IOperation? at = where.SourceTree.GetRoot().FindNode(where.SourceSpan, getInnermostNodeForTie: false).AncestorsAndSelf()
                .Where(node => node.Span == where.SourceSpan).Select(node => model.GetOperation(node)).LastOrDefault(op => op != null);
            if (at != null) Console.WriteLine($"refused {Kind(at)} {Path.GetFileName(where.SourceTree.FilePath)}");
        }
    }

    static int Run(string[] args)
    {
        var references = File.ReadAllLines(args[1]).Where(l => l.StartsWith("-r:"))
            .Select(l => (MetadataReference)MetadataReference.CreateFromFile(l.Substring(3).Trim('"')));
        // The generator's handles take the place of calls: that needs its namespace named.
        // The symbols the SDK defines for a script (`walk.sh` asks MSBuild), as the export's walk has them.
        string[] defined = File.ReadAllText(Path.Combine(AppContext.BaseDirectory, "defined.txt")).Trim().Split(';');
        var options = new CSharpParseOptions(LanguageVersion.Latest, preprocessorSymbols: defined).WithFeatures(new[] { new System.Collections.Generic.KeyValuePair<string, string>("InterceptorsNamespaces", "Coldwave.Generated") });
        // One script, or several with `+` between them: a game and the library it uses.
        var trees = args[4].Split('+').Select(file => CSharpSyntaxTree.ParseText(SourceText.From(File.ReadAllText(file), System.Text.Encoding.UTF8), options, path: file)).ToArray();
        Compilation compilation = CSharpCompilation.Create("script", trees, references,
            new CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary, allowUnsafe: true));
        // The same generator the engine runs: the columns' structs come from the schema.
        Type bindings = AssemblyLoadContext.Default.LoadFromAssemblyPath(Path.GetFullPath(args[2])).GetType("Bindings")!;
        var generator = ((IIncrementalGenerator)Activator.CreateInstance(bindings)!).AsSourceGenerator();
        CSharpGeneratorDriver.Create(new[] { generator }, new AdditionalText[] { new Schema(args[3]) }, options)
            .RunGeneratorsAndUpdateCompilation(compilation, out compilation, out _);
        var wrong = compilation.GetDiagnostics().Where(d => d.Severity == DiagnosticSeverity.Error).ToList();
        if (wrong.Count > 0)
        {
            foreach (Diagnostic d in wrong) Console.Error.WriteLine(d.ToString());
            return 1;
        }
        var walk = new Fusion(plain: args.Contains("--while"), auto: args.Contains("--auto"), engine: args.Contains("--engine"));
        foreach (SyntaxTree tree in compilation.SyntaxTrees) walk.Walk(compilation.GetSemanticModel(tree));
        walk.Finish();
        if (args.Contains("--auto"))
            foreach (var verdict in walk.Verdicts.Where(v => !v.Beginning))
            {
                var span = verdict.Where.GetLineSpan();
                string said = verdict.Compiled ? (verdict.Alone ? "compiled alone" : "compiled")
                    : verdict.Refusals.Count > 0 ? $"line {verdict.Refusals[0].Where.GetLineSpan().StartLinePosition.Line + 1}: {verdict.Refusals[0].What}"
                    : $"calls `{verdict.Through?.ContainingType.Name}.{verdict.Through?.Name}`, which is not compiled{Begins(walk, verdict.Through)}";
                // `--functions` adds what the method is called in the trees, for whoever puts
                // the trees through the emitter and counts what came out (`reach.rs`).
                string function = args.Contains("--functions") ? "\t" + verdict.Function : "";
                Console.WriteLine($"{Path.GetFileName(span.Path)}\t{span.StartLinePosition.Line + 1}\t{verdict.Method.ContainingType.Name}.{verdict.Method.Name}\t{said}{function}");
            }
        if (args.Contains("--kinds")) Kinds(walk, compilation);
        if (walk.Refused.Count > 0)
        {
            foreach (var refused in walk.Refused)
                Console.Error.WriteLine($"{Path.GetFileName(refused.Where.SourceTree?.FilePath)} line {refused.Where.GetLineSpan().StartLinePosition.Line + 1}: {refused.What}");
            return 1;
        }
        File.WriteAllText(args[5], walk.Code + walk.Steps);
        if (args.Length > 6 && args[6] == "--run")
        {
            // With its lines, so that a runner can say the line .NET throws on, as the host does.
            using var bytes = new MemoryStream();
            using var lines = new MemoryStream();
            var emitted = compilation.Emit(bytes, lines, options: new Microsoft.CodeAnalysis.Emit.EmitOptions(debugInformationFormat: Microsoft.CodeAnalysis.Emit.DebugInformationFormat.PortablePdb));
            if (!emitted.Success)
            {
                foreach (var diagnostic in emitted.Diagnostics) Console.Error.WriteLine(diagnostic);
                return 1;
            }
            var assembly = AssemblyLoadContext.Default.LoadFromStream(new MemoryStream(bytes.ToArray()), new MemoryStream(lines.ToArray()));
            return (int)assembly.GetType("RunAll")!.GetMethod("Main")!.Invoke(null, null)!;
        }
        return 0;
    }
}
