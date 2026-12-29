// Fusion, what is refused: the analyzer that runs the walk as a script is compiled and keeps
// only its refusals (CW100), and the words each refusal is said in. See `Fusion.Walk.cs`.
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Threading;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Diagnostics;
using Microsoft.CodeAnalysis.Operations;
using Microsoft.CodeAnalysis.Text;

[DiagnosticAnalyzer(LanguageNames.CSharp)]
public sealed class Subset : DiagnosticAnalyzer
{
    static readonly DiagnosticDescriptor Refused = new DiagnosticDescriptor(
        "CW100", "Fusion", "{0}", "Coldwave", DiagnosticSeverity.Error, isEnabledByDefault: true);

    public override ImmutableArray<DiagnosticDescriptor> SupportedDiagnostics => ImmutableArray.Create(Refused);

    public override void Initialize(AnalysisContext context)
    {
        context.EnableConcurrentExecution();
        context.ConfigureGeneratedCodeAnalysis(GeneratedCodeAnalysisFlags.None);
        context.RegisterSemanticModelAction(found =>
        {
            SyntaxTree tree = found.SemanticModel.SyntaxTree;
            // A library's file walked for another script, or before a save of this one, as it
            // is now: what it was refused then (`Verdicts`).
            string? key = Verdicts.Key(found.SemanticModel.Compilation, tree, found.Options, found.CancellationToken);
            if (key != null && Verdicts.Known.TryGetValue(key, out var known))
            {
                foreach (var (span, what) in known) found.ReportDiagnostic(Diagnostic.Create(Refused, Location.Create(tree, span), what));
                return;
            }
            var walk = new Fusion();
            walk.Walk(found.SemanticModel);
            walk.Elsewhere();
            walk.Finish();
            // A generic's instance may be walked from a file that uses it: what it has outside
            // Fusion is said in the file that has it, when that file is walked.
            var mine = walk.Refused.Where(r => r.Where.SourceTree == tree).ToList();
            if (key != null) Verdicts.Keep(key, mine.Select(r => (r.Where.SourceSpan, r.What)).ToArray());
            foreach (var refused in mine) found.ReportDiagnostic(Diagnostic.Create(Refused, refused.Where, refused.What));
        });
    }
}

/// What a game's library file was refused, kept by everything it is a function of, so that a
/// save walks the script and not again each library it is compiled with: the compiler's
/// server keeps this analyzer between compiles (measured: the walk of the script and four
/// libraries was 46 ms of a save's compile). A library file is compiled with the script, and
/// a script can change what its names mean (an extension method nearer to the call, a part of
/// a partial class, a type that hides another), so a verdict is kept only while no name the
/// file says is a type, a namespace or an extension method another file of the compilation
/// declares (the engine's library and what the schema writes aside, which are the same text
/// for the same key), and never when one says something of the whole compilation (a `global
/// using`, an attribute of the assembly or the module).
static class Verdicts
{
    internal static readonly ConcurrentDictionary<string, (TextSpan Span, string What)[]> Known = new ConcurrentDictionary<string, (TextSpan, string)[]>();

    /// What one compilation says of every library file: the libraries, the names its other
    /// files declare, and the text all keys start with; Open when nothing is kept.
    sealed class Scope
    {
        public readonly HashSet<string> Libraries = new HashSet<string>(System.StringComparer.Ordinal);
        public readonly HashSet<string> Declared = new HashSet<string>(System.StringComparer.Ordinal);
        public bool Open;
        public string Common = "";
    }

    static readonly ConditionalWeakTable<Compilation, Scope> scopes = new ConditionalWeakTable<Compilation, Scope>();

    internal static void Keep(string key, (TextSpan, string)[] refused)
    {
        // A bound on what one server keeps for every game it compiles.
        if (Known.Count >= 4096) Known.Clear();
        Known[key] = refused;
    }

    /// What `tree`'s refusals are kept by, or null when they are not to be kept.
    internal static string? Key(Compilation compilation, SyntaxTree tree, AnalyzerOptions options, CancellationToken cancel)
    {
        Scope scope = scopes.GetValue(compilation, of => Made(of, options, cancel));
        if (scope.Open || !scope.Libraries.Contains(Whole(tree.FilePath))) return null;
        foreach (SyntaxToken token in tree.GetRoot(cancel).DescendantTokens())
            if (token.IsKind(SyntaxKind.IdentifierToken) && scope.Declared.Contains(token.ValueText)) return null;
        using var sha = System.Security.Cryptography.SHA256.Create();
        byte[] said = System.Text.Encoding.UTF8.GetBytes(scope.Common + "\u0000" + Whole(tree.FilePath));
        return System.Convert.ToBase64String(sha.ComputeHash(said));
    }

    static string Whole(string path)
    {
        try { return System.IO.Path.GetFullPath(path).Replace('\\', '/'); }
        catch (System.Exception) { return path.Replace('\\', '/'); }
    }

    static Scope Made(Compilation compilation, AnalyzerOptions options, CancellationToken cancel)
    {
        var scope = new Scope();
        var common = new System.Text.StringBuilder();
        foreach (AdditionalText file in options.AdditionalFiles)
        {
            string name = System.IO.Path.GetFileName(file.Path);
            string text = file.GetText(cancel)?.ToString() ?? "";
            if (name == "libraries.txt")
                foreach (string line in text.Split('\n').Select(line => line.Trim()).Where(line => line != ""))
                    scope.Libraries.Add(Whole(System.IO.Path.Combine(System.IO.Path.GetDirectoryName(file.Path) ?? "", line)));
            // The schema, which the columns' structs are written from.
            if (name == "schema.txt") common.Append("schema\u0000").Append(text).Append('\u0000');
        }
        // How every file is read and compiled, and against what.
        var parse = compilation.SyntaxTrees.FirstOrDefault()?.Options as CSharpParseOptions;
        common.Append(parse?.LanguageVersion).Append('\u0000').Append(string.Join(";", parse?.PreprocessorSymbolNames ?? Enumerable.Empty<string>()));
        common.Append('\u0000').Append(string.Join(";", parse?.Features.Select(pair => pair.Key + "=" + pair.Value) ?? Enumerable.Empty<string>()));
        common.Append('\u0000').Append(compilation.Options.OptimizationLevel).Append(compilation.Options is CSharpCompilationOptions { AllowUnsafe: true });
        common.Append('\u0000').Append(compilation.AssemblyName);
        foreach (MetadataReference reference in compilation.References) common.Append('\u0000').Append(reference.Display);
        // The engine's library and what is written from the schema are the same text for the
        // same engine and schema (this assembly, and `schema.txt` above).
        var fixedNames = new HashSet<string>(Bindings.Library().Select(name => $"Coldwave.{name}").Concat(new[] { "Coldwave.Marks", "Coldwave.Columns" }).Select(Owned.File));
        foreach (SyntaxTree tree in compilation.SyntaxTrees)
        {
            if (scope.Libraries.Contains(Whole(tree.FilePath)))
            {
                common.Append("\u0000library\u0000").Append(Whole(tree.FilePath)).Append('\u0000').Append(tree.GetText(cancel).ToString());
                continue;
            }
            if (fixedNames.Contains(System.IO.Path.GetFileName(tree.FilePath))) continue;
            foreach (SyntaxNode node in tree.GetRoot(cancel).DescendantNodes())
            {
                // The engine's own marks of the assembly (`Handles.cs`) are every compile's.
                bool game = !Owned.Written(tree);
                if (game && (node is UsingDirectiveSyntax { GlobalKeyword.RawKind: not 0 } || node is AttributeListSyntax { Target: { } target } && target.Identifier.Text is "assembly" or "module"))
                    scope.Open = true;
                // A library's file reaches what another file declares by a name: a type's or a
                // namespace's, or an extension method's, which a call finds with no type named.
                // A member of a type is reached through the type, whose name it then says.
                SyntaxToken? named = node switch
                {
                    BaseTypeDeclarationSyntax type => type.Identifier,
                    DelegateDeclarationSyntax type => type.Identifier,
                    MethodDeclarationSyntax method when method.ParameterList.Parameters.FirstOrDefault()?.Modifiers.Any(SyntaxKind.ThisKeyword) == true => method.Identifier,
                    _ => null,
                };
                if (named is SyntaxToken token) scope.Declared.Add(token.ValueText);
                // A namespace the script declares; what the engine writes for one script is in
                // namespaces every compile has (`Coldwave`, and the compiler's own for its marks).
                if (node is BaseNamespaceDeclarationSyntax declared && game)
                    foreach (string part in declared.Name.ToString().Split('.')) scope.Declared.Add(part.Trim());
            }
        }
        scope.Common = common.ToString();
        return scope;
    }
}

public sealed partial class Fusion
{
    /// What was outside the subset, in the order it was met: where, and the sentence.
    public readonly List<(Location Where, string What)> Refused = new List<(Location, string)>();

    // Once for a place: `count++` reads and writes the same thing.
    // What a class without the mark has outside Fusion is its method's verdict and no error.
    void Refuse(Location where, string what)
    {
        if (current != null && !current.Refusals.Contains((where, what))) current.Refusals.Add((where, what));
        if (current is { Marked: false }) return;
        if (!Refused.Contains((where, what))) Refused.Add((where, what));
    }

    string Refuse(IOperation op, string what)
    {
        Refuse(op.Syntax.GetLocation(), $"{what} is not in Fusion, the part of C# that runs with no .NET under it: `{First(op.Syntax)}`");
        return "()";
    }

    static string First(SyntaxNode node) => node.ToString().Split('\n')[0].Trim();

    // What an operation outside the subset is called in the sentence that refuses it.
    static string Named(IOperation op) => op.Kind switch
    {
        // A read-only collection that is not one kind in the whole program (`Fusion.ReadOnly.cs`).
        _ when (Unshown(op.Type) ?? Unshown((op as IMemberReferenceOperation)?.Instance?.Type) ?? Unshown((op as IInvocationOperation)?.Instance?.Type)) is string why => $"a value of type {why}",
        OperationKind.Throw => "`throw`",
        OperationKind.Try => "`try`",
        OperationKind.Using or OperationKind.UsingDeclaration => "`using`",
        OperationKind.Lock => "`lock`",
        OperationKind.Switch or OperationKind.SwitchExpression => "`switch`",
        OperationKind.Loop when op is IForEachLoopOperation => "`foreach`",
        OperationKind.Loop => "this loop",
        OperationKind.LocalFunction => "a function inside a method",
        OperationKind.AnonymousFunction => "a lambda",
        OperationKind.Await => "`await`",
        OperationKind.ArrayCreation => "making an array of this type",
        OperationKind.ObjectCreation => $"making a `{op.Type?.ToDisplayString()}`",
        OperationKind.Literal when op.Type?.SpecialType == SpecialType.System_String => "a string",
        OperationKind.InterpolatedString => "a string",
        // What the engine's library has under the same name (`lib/Maths.cs`) is named.
        OperationKind.Invocation when op is IInvocationOperation { TargetMethod: { Name: "Min" or "Max" or "Clamp" or "Sign", ContainingType: { Name: "Math" or "MathF", ContainingNamespace: { Name: "System" } } } } has
            => $"calling `{has.TargetMethod.ContainingType.Name}.{has.TargetMethod.Name}` (`Maths.{has.TargetMethod.Name}` is the engine's own, and the same everywhere)",
        OperationKind.Invocation when op is IInvocationOperation { TargetMethod: { ContainingType: { Name: "Math" or "MathF", ContainingNamespace: { Name: "System" } } } } maths
            => $"calling `{maths.TargetMethod.ContainingType.Name}.{maths.TargetMethod.Name}` (the system's own, which differs from one system to the next; what Fusion has of `Math` and `MathF` is the same everywhere: `Sqrt`, `Abs`, `Min`, `Max`, `Clamp`, `Sign`, `CopySign`, `Floor`, `Ceiling`, `Truncate`, `Round`, `FusedMultiplyAdd`, `Sin` and its kin)",
        OperationKind.Invocation when op is IInvocationOperation call => $"calling `{call.TargetMethod.ContainingType?.ToDisplayString()}.{call.TargetMethod.Name}` (a `[FusionCompile]` class calls only methods of `[FusionCompile]` classes)",
        OperationKind.FieldReference when op is IFieldReferenceOperation { Field: { IsStatic: true } } kept && InArena(kept.Field.Type)
            => $"the static field `{kept.Field.Name}`, a `{kept.Field.Type.ToDisplayString()}`: it would keep what a step made past the step, and that lives in the step's arena (what a script keeps is in the `[State]` struct, and holds numbers)",
        OperationKind.FieldReference when op is IFieldReferenceOperation { Field: { IsStatic: true } } field => $"the static field `{field.Field.Name}` (what a script keeps is in the `[State]` struct)",
        OperationKind.PropertyReference when op is IPropertyReferenceOperation property => $"the property `{property.Property.Name}`",
        OperationKind.Conversion when op is IConversionOperation conversion => $"turning a `{conversion.Operand.Type?.ToDisplayString()}` into a `{conversion.Type?.ToDisplayString()}`",
        _ => $"this ({op.Kind})",
    };

    const string Checked = "arithmetic inside `checked` (it would have to throw)";
}
