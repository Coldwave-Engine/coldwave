// Whose code a symbol is: the engine's or the game's own. The one place that decides it,
// for every check the compile and Fusion's walk make; no other file reads a symbol's
// declarations or a file's name for it (a test holds that, `csharp/inventory_tests.rs`).
//
// The engine's is what the generator wrote into the compile (a file named `.g.cs`, which no
// script may be), or, where `frost` compiles a script against the engine's library compiled
// once for the game (`FROST_USES_UNIT`, `csharp/unit.rs`), what that library declares: a
// symbol read from metadata whose assembly is the unit, `Coldwave.Unit`. The game's own is
// what it declares in its own files. A game cannot make anything of its look like the
// engine's: whatever a game writes is source of the compile's own assembly, never metadata,
// and the only assembly references a compile has are the ones `frost` gives it (.NET's and
// the unit), so the unit's name in a compile is the reference `frost` passed as the unit.
// Under Fusion's walk and every export nothing is metadata of the unit, and each answer is
// what it was before the unit was.
using System.Collections.Immutable;
using System.Linq;
using Microsoft.CodeAnalysis;

static class Owned
{
    /// The engine's library compiled once for the game, as its assembly is named.
    internal const string Unit = "Coldwave.Unit";

    /// Where a symbol is declared: in the compile's own files, the engine's or the game's; for
    /// the unit's, in the library's own text bound beside the compile (`Beside`); none for
    /// .NET's own.
    internal static ImmutableArray<SyntaxReference> Declared(ISymbol symbol)
    {
        if (!InUnit(symbol) || Beside(symbol.ContainingAssembly) is not Compilation beside) return symbol.DeclaringSyntaxReferences;
        string id = DocumentationCommentId.CreateDeclarationId(symbol.OriginalDefinition) ?? "";
        return id == "" ? ImmutableArray<SyntaxReference>.Empty
            : declared.GetOrAdd((beside, id), key => DocumentationCommentId.GetFirstSymbolForDeclarationId(key.Id, key.Beside)?.DeclaringSyntaxReferences ?? ImmutableArray<SyntaxReference>.Empty);
    }

    static readonly System.Collections.Concurrent.ConcurrentDictionary<(Compilation Beside, string Id), ImmutableArray<SyntaxReference>> declared = new();

    /// The engine's library as the unit was compiled from it: its files (the generator's
    /// resources, `Bindings.Library`) and its marks (`Bindings.Marks`) parsed with the symbols the unit was compiled with (its
    /// `Coldwave.Defines`) and bound against the assemblies the unit was, the unit among them
    /// for what the generator wrote beside the files. Made once for a unit, in the compiler's
    /// server. Null for an assembly that is not a unit.
    internal static Compilation? Beside(IAssemblySymbol? unit)
    {
        if (unit is not { Identity.Name: Unit } || unit.GetMetadata() is not AssemblyMetadata metadata) return null;
        // By the unit's own module's version: the same unit is one compile beside, however many
        // times its metadata is read.
        return besides.GetOrAdd(metadata.GetModules()[0].GetModuleVersionId(), _ =>
        {
            string defines = unit.GetAttributes().Where(a => a.AttributeClass?.Name == "AssemblyMetadataAttribute" && a.ConstructorArguments.Length == 2
                && a.ConstructorArguments[0].Value as string == "Coldwave.Defines").Select(a => a.ConstructorArguments[1].Value as string).FirstOrDefault() ?? "";
            var options = new Microsoft.CodeAnalysis.CSharp.CSharpParseOptions(Microsoft.CodeAnalysis.CSharp.LanguageVersion.Latest, preprocessorSymbols: defines.Split(';'));
            var trees = Bindings.Library().Select(name =>
            {
                using var text = new System.IO.StreamReader(typeof(Bindings).Assembly.GetManifestResourceStream($"Coldwave.Lib.{name}.cs")!);
                return Microsoft.CodeAnalysis.CSharp.CSharpSyntaxTree.ParseText("#nullable enable annotations\n" + text.ReadToEnd(), options, path: File($"Coldwave.{name}"));
            }).Append(Microsoft.CodeAnalysis.CSharp.CSharpSyntaxTree.ParseText(Bindings.Marks, options, path: File("Coldwave.Marks")));
            var references = unit.Modules.SelectMany(module => module.ReferencedAssemblySymbols).Prepend(unit)
                .Select(assembly => assembly.GetMetadata()?.GetReference()).Where(reference => reference != null).Select(reference => (MetadataReference)reference!);
            return Microsoft.CodeAnalysis.CSharp.CSharpCompilation.Create("Coldwave.Unit.Beside", trees, references,
                new Microsoft.CodeAnalysis.CSharp.CSharpCompilationOptions(OutputKind.DynamicallyLinkedLibrary, allowUnsafe: true));
        });
    }

    static readonly System.Collections.Concurrent.ConcurrentDictionary<System.Guid, Compilation> besides = new();

    /// The model a tree is bound in: the compile's, or the unit's library beside it.
    internal static SemanticModel Model(Compilation compilation, SyntaxTree tree)
    {
        if (compilation.ContainsSyntaxTree(tree)) return compilation.GetSemanticModel(tree);
        foreach (IAssemblySymbol assembly in compilation.SourceModule.ReferencedAssemblySymbols)
            if (Beside(assembly) is Compilation beside && beside.ContainsSyntaxTree(tree)) return beside.GetSemanticModel(tree);
        return compilation.GetSemanticModel(tree);
    }

    /// The unit a compile is against, if any.
    internal static IAssemblySymbol? UnitOf(Compilation compilation) =>
        compilation.SourceModule.ReferencedAssemblySymbols.FirstOrDefault(assembly => assembly.Identity.Name == Unit);

    /// Whether a file of the compile is one the engine wrote.
    internal static bool Written(SyntaxTree? tree) => tree != null && Written(tree.FilePath);

    /// Whether a file named so is one the engine wrote.
    internal static bool Written(string path) => path.EndsWith(".g.cs", System.StringComparison.Ordinal);

    /// The name of the file the engine writes as `name` (`Coldwave.Statics`).
    internal static string File(string name) => name + ".g.cs";

    /// Whether a symbol is declared in the file the engine writes as `name`.
    internal static bool WrittenAs(ISymbol symbol, string name) =>
        symbol.DeclaringSyntaxReferences.Any(at => at.SyntaxTree.FilePath.EndsWith(File(name), System.StringComparison.Ordinal));

    /// Whether a symbol is the unit's: read from the engine's library compiled once.
    internal static bool InUnit(ISymbol symbol) => symbol.DeclaringSyntaxReferences.Length == 0
        && symbol.ContainingAssembly is { } assembly && assembly.Identity.Name == Unit;

    /// The engine's: declared in files the engine wrote, or the unit's.
    internal static bool Engines(ISymbol symbol) => symbol.DeclaringSyntaxReferences.Length > 0
        ? symbol.DeclaringSyntaxReferences.All(at => Written(at.SyntaxTree))
        : InUnit(symbol);

    /// The engine's, or declared nowhere in the compile and not the unit's: .NET's own.
    internal static bool EnginesOrDotnets(ISymbol symbol) => symbol.DeclaringSyntaxReferences.All(at => Written(at.SyntaxTree));

    /// Declared in a file the engine wrote, or the unit's: any part of it.
    internal static bool PartlyEngines(ISymbol symbol) =>
        symbol.DeclaringSyntaxReferences.Any(at => Written(at.SyntaxTree)) || InUnit(symbol);

    /// The game's own: declared in its files, and in none the engine wrote.
    internal static bool Games(ISymbol symbol) => symbol.DeclaringSyntaxReferences.Length > 0
        && symbol.DeclaringSyntaxReferences.All(at => !Written(at.SyntaxTree));

    /// The game's own or .NET's: in no file the engine wrote, and not the unit's.
    internal static bool GamesOrDotnets(ISymbol symbol) =>
        symbol.DeclaringSyntaxReferences.All(at => !Written(at.SyntaxTree)) && !InUnit(symbol);

    /// The game's or the engine's, as source or the unit: not .NET's own.
    internal static bool Sourced(ISymbol symbol) => symbol.DeclaringSyntaxReferences.Length > 0 || InUnit(symbol);
}
