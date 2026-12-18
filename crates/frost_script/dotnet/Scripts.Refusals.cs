// What every C# script is refused as it is compiled, whether or not a class of it is marked
// `[FusionCompile]`: an analyzer each, compiled into one library with the generator (`Generator.cs`).
// Each is an error on the script's own line, and none looks at a file the engine wrote:
// `SameEverywhere`, `EnginesMark`, `OwnNames`, `SystemsMaths`, `Unreplayable` (in
// `Rules.Unreplayable.cs`), `ByThread` (CW101 to CW106), `Coroutines` (CW108), `PointedTaken` (CW110) and, in `Scripts.Threads.cs`, `Threads` (CW111). None is a script's to
// turn off (`SameEverywhere.Unheard`). And one warning, which refuses nothing: `LeftBehind` (CW109).
using System;
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Diagnostics;
using Microsoft.CodeAnalysis.Operations;

/// A game is the same on every machine, and one conversion of C# is not: a `float` or a
/// `double` turned straight into an `sbyte`, a `byte`, a `short`, a `ushort` or a `char`.
/// For a value out of range .NET 10 keeps the low bits of the whole number and .NET 11
/// stops at the nearest end (300 as a `byte` is 44 on one and 255 on the other, measured
/// on arm64), so a game that does it replays differently from one machine to the next.
/// It is an error on the script's own line (CW101), with the two ways to write it that
/// were measured the same on both: through an `int`, which stops at its ends everywhere.
///
/// So is one into an `nint` or a `nuint`: they have 64 bits on a desktop and a phone and 32
/// in a browser (4294967296 as an `nint` is 2147483647 there, measured).
///
/// The conversion can be written in two places, a cast and the type of a `foreach`
/// variable, and both are looked at. What is left alone: a `checked` one (out of range it
/// throws, on both), a constant in range, and a class marked `[FusionCompile]`, which has none of
/// the five types and is told so in Fusion's own words.
[DiagnosticAnalyzer(LanguageNames.CSharp)]
public sealed class SameEverywhere : DiagnosticAnalyzer
{
    /// What each of these errors is marked with: a script cannot turn it off by a
    /// `#pragma warning disable` or a setting. A rule that keeps a game the same on every
    /// machine is not the script's to silence (`#pragma warning disable CW101` once let
    /// `(byte)300.7` through, 255 on a desktop and 44 in a browser). An attribute would
    /// still silence it, so the generator refuses the attribute (CW107, `Generator.cs`).
    internal static readonly string[] Unheard = { WellKnownDiagnosticTags.NotConfigurable };

    static readonly DiagnosticDescriptor Differs = new DiagnosticDescriptor(
        "CW101", "The same on every machine", "{0}", "Coldwave", DiagnosticSeverity.Error, isEnabledByDefault: true, customTags: SameEverywhere.Unheard);

    public override ImmutableArray<DiagnosticDescriptor> SupportedDiagnostics => ImmutableArray.Create(Differs);

    public override void Initialize(AnalysisContext context)
    {
        context.EnableConcurrentExecution();
        context.ConfigureGeneratedCodeAnalysis(GeneratedCodeAnalysisFlags.None);
        context.RegisterOperationAction(found =>
        {
            var cast = (IConversionOperation)found.Operation;
            if (cast.IsChecked || cast.OperatorMethod != null || InFusion(found.ContainingSymbol)) return;
            if (!Narrows(cast.Operand.Type, cast.Type) || InRange(cast.Operand.ConstantValue, cast.Type)) return;
            string value = Line(cast.Operand.Syntax), to = cast.Type!.ToDisplayString();
            // What is more than a name, a number, a call or a place in a list needs brackets
            // of its own under another cast.
            bool whole = cast.Operand.Syntax is IdentifierNameSyntax || cast.Operand.Syntax is LiteralExpressionSyntax || cast.Operand.Syntax is ParenthesizedExpressionSyntax
                || cast.Operand.Syntax is MemberAccessExpressionSyntax || cast.Operand.Syntax is ElementAccessExpressionSyntax || cast.Operand.Syntax is InvocationExpressionSyntax;
            if (!whole) value = $"({value})";
            string ways = Pointed(cast.Type) ? $"Write `(long){value}`, or `(int){value}`: both are the same everywhere" : Ends(cast.Type) is (long low, long high) && cast.Type!.SpecialType != SpecialType.None
                ? $"Write `({to})(int){value}` to keep the low bits, or `({to})Math.Clamp((int){value}, {low}, {high})` to stop at the nearest end: both are the same everywhere"
                : "Turn it into an `int` first, which is the same everywhere, and that into what is wanted";
            found.ReportDiagnostic(Diagnostic.Create(Differs, cast.Syntax.GetLocation(),
                $"`{Line(cast.Syntax)}` turns a `{cast.Operand.Type!.ToDisplayString()}` straight into a `{to}`, and a value out of range then comes out differently from one .NET and one machine to the next. {ways}"));
        }, OperationKind.Conversion);
        context.RegisterSyntaxNodeAction(found =>
        {
            var loop = (ForEachStatementSyntax)found.Node;
            ForEachStatementInfo each = found.SemanticModel.GetForEachStatementInfo(loop);
            ITypeSymbol? to = found.SemanticModel.GetTypeInfo(loop.Type).Type;
            if (!each.ElementConversion.IsExplicit || InFusion(found.ContainingSymbol) || !Narrows(each.ElementType, to)) return;
            found.ReportDiagnostic(Diagnostic.Create(Differs, loop.Type.GetLocation(),
                $"`{loop.Type} {loop.Identifier}` takes each `{each.ElementType!.ToDisplayString()}` of the loop straight as a `{to!.ToDisplayString()}`, and a value out of range then comes out differently from one .NET and one machine to the next. Take each as it is and turn it into an `int` first inside the loop, which is the same everywhere"));
        }, SyntaxKind.ForEachStatement);
    }

    /// A piece of the script as one line, however it was laid out.
    static string Line(SyntaxNode written) => string.Join(" ", written.ToString().Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries));

    internal static bool InFusion(ISymbol? symbol)
    {
        for (; symbol != null; symbol = symbol.ContainingSymbol)
            if (symbol is INamedTypeSymbol type && type.GetAttributes().Any(a => a.AttributeClass?.Name is "FusionCompileAttribute" or "FifthAttribute" && a.AttributeClass.ContainingNamespace?.Name == "Coldwave")) return true;
        return false;
    }

    /// The number a type is underneath: what a `byte?` or an enum of bytes is converted as.
    static ITypeSymbol? Plain(ITypeSymbol? type)
    {
        if (type is INamedTypeSymbol { OriginalDefinition: { SpecialType: SpecialType.System_Nullable_T } } maybe) type = maybe.TypeArguments[0];
        return type is INamedTypeSymbol { TypeKind: TypeKind.Enum, EnumUnderlyingType: INamedTypeSymbol under } ? under : type;
    }

    /// The ends of one of the five types, as whole numbers.
    static (long Low, long High)? Ends(ITypeSymbol? type) => Plain(type)?.SpecialType switch
    {
        SpecialType.System_SByte => (sbyte.MinValue, sbyte.MaxValue),
        SpecialType.System_Byte => (byte.MinValue, byte.MaxValue),
        SpecialType.System_Int16 => (short.MinValue, short.MaxValue),
        SpecialType.System_UInt16 => (ushort.MinValue, ushort.MaxValue),
        SpecialType.System_Char => (char.MinValue, char.MaxValue),
        _ => null,
    };

    /// The two whole numbers as wide as the machine's addresses.
    static bool Pointed(ITypeSymbol? type) => Plain(type)?.SpecialType is SpecialType.System_IntPtr or SpecialType.System_UIntPtr;

    /// Whether turning one type into the other is the conversion, each part of a tuple by itself.
    static bool Narrows(ITypeSymbol? from, ITypeSymbol? to)
    {
        if (from is INamedTypeSymbol { IsTupleType: true } some && to is INamedTypeSymbol { IsTupleType: true } others && some.TupleElements.Length == others.TupleElements.Length)
            return some.TupleElements.Zip(others.TupleElements, (one, other) => Narrows(one.Type, other.Type)).Any(narrows => narrows);
        return Plain(from)?.SpecialType is SpecialType.System_Single or SpecialType.System_Double && (Ends(to) != null || Pointed(to));
    }

    /// Whether a constant, cut towards zero, is a number the type has: then the compiler
    /// writes that number into the script and nothing is left to a machine.
    static bool InRange(Optional<object?> constant, ITypeSymbol? type)
    {
        if (!constant.HasValue || !(constant.Value is float || constant.Value is double) || !(Ends(type) is (long low, long high))) return false;
        double cut = Math.Truncate(Convert.ToDouble(constant.Value));
        return cut >= low && cut <= high;
    }
}

/// `[Engine]` says that the engine itself carries a method out, and the walk of a
/// `[FusionCompile]` class believes it. So only the engine's own files say it: on a method of a
/// script's it is an error on its line (CW103).
[DiagnosticAnalyzer(LanguageNames.CSharp)]
public sealed class EnginesMark : DiagnosticAnalyzer
{
    static readonly DiagnosticDescriptor Marked = new DiagnosticDescriptor(
        "CW103", "The engine's own mark", "{0}", "Coldwave", DiagnosticSeverity.Error, isEnabledByDefault: true, customTags: SameEverywhere.Unheard);

    public override ImmutableArray<DiagnosticDescriptor> SupportedDiagnostics => ImmutableArray.Create(Marked);

    public override void Initialize(AnalysisContext context)
    {
        context.EnableConcurrentExecution();
        context.ConfigureGeneratedCodeAnalysis(GeneratedCodeAnalysisFlags.None);
        context.RegisterSymbolAction(found =>
        {
            foreach (AttributeData mark in found.Symbol.GetAttributes())
            {
                if (mark.AttributeClass is not { Name: "EngineAttribute", ContainingNamespace: { Name: "Coldwave" } } || mark.ApplicationSyntaxReference == null) continue;
                found.ReportDiagnostic(Diagnostic.Create(Marked, mark.ApplicationSyntaxReference.GetSyntax().GetLocation(),
                    $"`[Engine]` marks what the engine itself carries out, and only the engine's own library may carry it: `{found.Symbol.Name}` is the script's own. Take the mark off"));
            }
        }, SymbolKind.Method);
    }
}

/// A script's own may not take a name of the engine's where C# would then take the
/// script's for the engine's without a word (CW102, on the line of the script's own):
///
/// - a type named as a class of the engine's library: with `using Coldwave;` the script's `Maths`
///   is the one every `Maths.Clamp` in the script means;
/// - a type named as one of the engine's marks (`FusionCompileAttribute`): the script's `[FusionCompile]` is
///   then its own mark, and the class under it is held to nothing;
/// - a type named as a component's columns (`TransformColumns`): the step would take the
///   script's, which the engine cannot fill;
/// - a method on one of the engine's types with the name of the engine's own on it (`Is` on
///   a `Thing`, `Row` on a component's columns): C# calls the nearer one, the script's.
///
/// A type inside another is the script's own business. So is a `Thing` of the script's:
/// wherever it meets the engine's, the compiler stops and names both.
[DiagnosticAnalyzer(LanguageNames.CSharp)]
public sealed class OwnNames : DiagnosticAnalyzer
{
    static readonly DiagnosticDescriptor Hides = new DiagnosticDescriptor(
        "CW102", "A name of the engine's", "{0}", "Coldwave", DiagnosticSeverity.Error, isEnabledByDefault: true, customTags: SameEverywhere.Unheard);

    public override ImmutableArray<DiagnosticDescriptor> SupportedDiagnostics => ImmutableArray.Create(Hides);

    static bool Engines(ISymbol? symbol) => symbol?.ContainingNamespace is { Name: "Coldwave", ContainingNamespace: { IsGlobalNamespace: true } };

    public override void Initialize(AnalysisContext context)
    {
        context.EnableConcurrentExecution();
        context.ConfigureGeneratedCodeAnalysis(GeneratedCodeAnalysisFlags.None);
        var library = new HashSet<string>(Bindings.Library());
        context.RegisterSymbolAction(found =>
        {
            string name = found.Symbol.Name;
            // In `Coldwave` itself the compiler says there are two.
            if (found.Symbol.ContainingType != null || Engines(found.Symbol)) return;
            bool taken = library.Contains(name)
                || ((name.EndsWith("Attribute") || name.EndsWith("Columns")) && found.Compilation.GetTypeByMetadataName("Coldwave." + name) != null);
            if (!taken) return;
            found.ReportDiagnostic(Diagnostic.Create(Hides, found.Symbol.Locations[0],
                $"`{name}` is the name of the engine's own `Coldwave.{name}`, which every script is given: a type of the script's with that name would be taken for it without a word. Give the script's type another name"));
        }, SymbolKind.NamedType);
        context.RegisterSymbolAction(found =>
        {
            var method = (IMethodSymbol)found.Symbol;
            if (!method.IsExtensionMethod || method.Parameters.Length == 0 || !Engines(method.Parameters[0].Type)) return;
            ITypeSymbol on = method.Parameters[0].Type;
            // The engine's own are the compile's, or the unit's against which it is compiled.
            var unit = Owned.UnitOf(found.Compilation)?.GlobalNamespace.GetNamespaceMembers().FirstOrDefault(space => space.Name == "Coldwave");
            var theirs = unit?.GetTypeMembers().SelectMany(type => type.GetMembers(method.Name)) ?? Enumerable.Empty<ISymbol>();
            bool taken = found.Compilation.GetSymbolsWithName(method.Name, SymbolFilter.Member).Concat(theirs).OfType<IMethodSymbol>().Any(other =>
                other.IsExtensionMethod && Engines(other) && !SymbolEqualityComparer.Default.Equals(other, method)
                && SymbolEqualityComparer.Default.Equals(other.Parameters[0].Type, on));
            if (!taken) return;
            found.ReportDiagnostic(Diagnostic.Create(Hides, method.Locations[0],
                $"`{method.Name}` on a `{on.Name}` is the engine's own, which every script is given: a method of the script's with that name on that type would be called in its place without a word. Give the script's method another name"));
        }, SymbolKind.Method);
    }
}

/// A game is the same on every machine, and the system's sine and its kin are not: each
/// system has its own, and they round differently (measured, Linux against macOS, on .NET
/// 10 and 11, arm64 and x64: `Math.Sin` on 51 of 1,024 numbers, `Math.Tan` on 468, by a
/// unit or two of the last place). The engine has its own of each, Luau's very bits, as
/// `Maths.Sin`. So the system's is an error on the script's own line (CW104), in a
/// sentence that names the engine's: the sixteen of a `double` and their `float` forms,
/// under each name C# has for them (`Math`, `MathF`, `double`, `float`), called or taken as
/// a method, and the same reached through a type parameter (`T.Sin(x)` where `T` is a
/// number of `System.Numerics`: it is the system's own for whichever number `T` turns out
/// to be, and was measured to differ as the named ones do). What every machine computes alike stays as it is: `Sqrt`, `Abs`, `Floor`,
/// `Ceiling`, `Round`, `Truncate`, `Min`, `Max`, `Clamp`, `Sign`. A class marked `[FusionCompile]`
/// is told in Fusion's own words.
[DiagnosticAnalyzer(LanguageNames.CSharp)]
public sealed class SystemsMaths : DiagnosticAnalyzer
{
    static readonly DiagnosticDescriptor Differs = new DiagnosticDescriptor(
        "CW104", "The system's maths", "{0}", "Coldwave", DiagnosticSeverity.Error, isEnabledByDefault: true, customTags: SameEverywhere.Unheard);

    /// How often each one's answer differed, of the 1,024 numbers shown for it: the least
    /// of the four Linux runs. The two logarithms differed on none of those and on some of
    /// a million.
    static readonly Dictionary<string, string> Measured = new Dictionary<string, string>
    {
        ["Math.Sin"] = "one in twenty", ["Math.Cos"] = "one in twenty", ["Math.Tan"] = "nearly one in two",
        ["Math.Asin"] = "one in a hundred and fifty", ["Math.Acos"] = "one in twenty", ["Math.Atan"] = "one in twenty",
        ["Math.Atan2"] = "one in a hundred", ["Math.Sinh"] = "one in five", ["Math.Cosh"] = "one in seven",
        ["Math.Tanh"] = "one in seven", ["Math.Exp"] = "one in three hundred", ["Math.Log"] = "fewer than one in a thousand",
        ["Math.Log2"] = "fewer than one in a thousand", ["Math.Log10"] = "one in eight", ["Math.Pow"] = "one in a thousand",
        ["Math.Cbrt"] = "one in two",
        ["MathF.Sin"] = "one in forty", ["MathF.Cos"] = "one in five hundred", ["MathF.Tan"] = "one in thirty",
        ["MathF.Atan2"] = "one in twenty", ["MathF.Exp"] = "one in three hundred", ["MathF.Log"] = "one in five hundred",
        ["MathF.Pow"] = "one in five hundred",
    };

    public override ImmutableArray<DiagnosticDescriptor> SupportedDiagnostics => ImmutableArray.Create(Differs);

    public override void Initialize(AnalysisContext context)
    {
        context.EnableConcurrentExecution();
        context.ConfigureGeneratedCodeAnalysis(GeneratedCodeAnalysisFlags.None);
        context.RegisterOperationAction(found =>
        {
            IMethodSymbol? method = found.Operation switch
            {
                IInvocationOperation called => called.TargetMethod,
                IMethodReferenceOperation taken => taken.Method,
                _ => null,
            };
            ITypeSymbol? through = found.Operation switch
            {
                IInvocationOperation called => called.ConstrainedToType,
                IMethodReferenceOperation taken => taken.ConstrainedToType,
                _ => null,
            };
            // One the engine points at its own (`Handles.cs`, `Redirects`) is the engine's at every
            // call, and taken as a delegate is CW110's to say.
            if (method == null || Bindings.Redirected(method) != null || SameEverywhere.InFusion(found.ContainingSymbol) || !(Said(method, through) is string said)) return;
            found.ReportDiagnostic(Diagnostic.Create(Differs, found.Operation.Syntax.GetLocation(), said));
        }, OperationKind.Invocation, OperationKind.MethodReference);
    }

    /// The sentence for one of the system's, or nothing for anything else.
    static string? Said(IMethodSymbol method, ITypeSymbol? through)
    {
        INamedTypeSymbol? on = method.ContainingType;
        // `T.Sin(x)`: the method is one of an interface of `System.Numerics`, and which
        // number's it is is only known where `T` is given.
        if (on is { TypeKind: TypeKind.Interface, ContainingNamespace: { Name: "Numerics", ContainingNamespace: { Name: "System", ContainingNamespace: { IsGlobalNamespace: true } } } })
        {
            if (!Measured.ContainsKey("Math." + method.Name)) return null;
            string asked = $"{through?.Name ?? on.Name}.{method.Name}";
            return $"`{asked}` is the system's own for whichever number `{through?.Name ?? "it"}` is, as `Math.{method.Name}` is, which gives different answers on different machines (measured: Linux against macOS, {Measured["Math." + method.Name]}); `Maths.{method.Name}` is the engine's own and the same everywhere: take a `double` where this takes any number, and call that";
        }
        if (!(on?.ContainingNamespace is { Name: "System", ContainingNamespace: { IsGlobalNamespace: true } })) return null;
        string? type = on.SpecialType switch
        {
            SpecialType.System_Double => "double",
            SpecialType.System_Single => "float",
            _ => on.Name == "Math" || on.Name == "MathF" ? on.Name : null,
        };
        string name = method.Name;
        if (type == null || !Measured.ContainsKey("Math." + name)) return null;
        // A `float` form that was not measured by itself is the same routine of the
        // system's as the `double` one, a narrower number through it.
        bool narrow = type == "MathF" || type == "float";
        string systems = narrow && Measured.ContainsKey("MathF." + name) ? "MathF." + name : "Math." + name;
        string written = $"{type}.{name}";
        string gives = written == systems ? $"`{written}` gives"
            : narrow == systems.StartsWith("MathF.") ? $"`{written}` is `{systems}`, which gives"
            : $"`{written}` is the system's own as `{systems}` is, which gives";
        string narrowed = narrow ? $": `(float)Maths.{name}(...)` for a `float`" : "";
        return $"{gives} different answers on different machines (measured: Linux against macOS, {Measured[systems]}); `Maths.{name}` is the engine's own and the same everywhere{narrowed}";
    }
}

/// .NET's methods the engine has its own of run the engine's on every route (`Handles.cs`,
/// `Redirects`): a number's bits read by the engine's rule (docs/csharp.md, "A number's
/// bits"). The generator points every call of one at the engine's; what it cannot point is
/// the method taken as a delegate (`Func<double, long> f = BitConverter.DoubleToInt64Bits;`),
/// which would run .NET's own: an error on its line (CW110).
[DiagnosticAnalyzer(LanguageNames.CSharp)]
public sealed class PointedTaken : DiagnosticAnalyzer
{
    static readonly DiagnosticDescriptor Taken = new DiagnosticDescriptor(
        "CW110", "A method the engine has its own of, taken as a delegate", "{0}", "Coldwave", DiagnosticSeverity.Error, isEnabledByDefault: true, customTags: SameEverywhere.Unheard);

    public override ImmutableArray<DiagnosticDescriptor> SupportedDiagnostics => ImmutableArray.Create(Taken);

    public override void Initialize(AnalysisContext context)
    {
        context.EnableConcurrentExecution();
        context.ConfigureGeneratedCodeAnalysis(GeneratedCodeAnalysisFlags.None);
        context.RegisterOperationAction(found =>
        {
            var method = ((IMethodReferenceOperation)found.Operation).Method;
            if (Bindings.Redirected(method) == null) return;
            found.ReportDiagnostic(Diagnostic.Create(Taken, found.Operation.Syntax.GetLocation(),
                $"`{method.ContainingType.Name}.{method.Name}` taken as a delegate would run .NET's own, which is not the same on every machine, where a call of it runs the engine's, which is: call it, in a lambda if a delegate is wanted (`x => {method.ContainingType.Name}.{method.Name}(x)`)"));
        }, OperationKind.MethodReference);
    }
}

/// A script's field is not kept apart for each thread: `[ThreadStatic]` on one is an error
/// on its line (CW106). .NET 11.0.100 loses what a thread keeps for an assembly that can be
/// unloaded, as every script's is, once other threads unload theirs: a field set to true
/// reads false in the next statement, what was written for one lands on another's objects,
/// and the collector then crashes (found 5 Dec 2026, docs/fusion-native.md, "Static
/// fields"). One thread runs a script at a time, so a plain `static` field keeps the same.
/// `ThreadLocal<T>` and `AsyncLocal<T>` are left alone: what they keep is the runtime's
/// own, not the script's assembly's, and they were not seen to fail.
[DiagnosticAnalyzer(LanguageNames.CSharp)]
public sealed class ByThread : DiagnosticAnalyzer
{
    static readonly DiagnosticDescriptor Kept = new DiagnosticDescriptor(
        "CW106", "A field kept by thread", "{0}", "Coldwave", DiagnosticSeverity.Error, isEnabledByDefault: true, customTags: SameEverywhere.Unheard);

    public override ImmutableArray<DiagnosticDescriptor> SupportedDiagnostics => ImmutableArray.Create(Kept);

    public override void Initialize(AnalysisContext context)
    {
        context.EnableConcurrentExecution();
        context.ConfigureGeneratedCodeAnalysis(GeneratedCodeAnalysisFlags.None);
        context.RegisterSymbolAction(found =>
        {
            foreach (AttributeData mark in found.Symbol.GetAttributes())
            {
                if (mark.AttributeClass is not { Name: "ThreadStaticAttribute" } named || named.ContainingNamespace?.ToDisplayString() != "System" || mark.ApplicationSyntaxReference == null) continue;
                found.ReportDiagnostic(Diagnostic.Create(Kept, mark.ApplicationSyntaxReference.GetSyntax().GetLocation(),
                    $"`[ThreadStatic]` keeps `{found.Symbol.Name}` apart for each thread, and .NET 11 loses such a field of a script, whose code can be unloaded, after which its collector crashes. Take the mark off: one thread runs a script, so a plain `static` field keeps the same"));
            }
        }, SymbolKind.Field);
    }
}

/// A coroutine (a method that returns `IEnumerator` and has a `yield` in it) is kept in the
/// world by where it stands and what it will read again (`Fusion.Coroutines.cs`), on every
/// route. What the world cannot keep that way is an error on its line (CW108), with what to
/// write instead: `Fusion.Refusals`. So is a coroutine made anywhere but in
/// `Coroutine.Start(...)`, and anything else started: every coroutine the engine runs is one
/// it knows the slots of. An iterator of a type (`IEnumerable<int>`, `IEnumerator<T>`),
/// which a step makes and uses up, is left alone.
[DiagnosticAnalyzer(LanguageNames.CSharp)]
public sealed class Coroutines : DiagnosticAnalyzer
{
    static readonly DiagnosticDescriptor Waits = new DiagnosticDescriptor(
        "CW108", "A coroutine", "{0}", "Coldwave", DiagnosticSeverity.Error, isEnabledByDefault: true, customTags: SameEverywhere.Unheard);

    public override ImmutableArray<DiagnosticDescriptor> SupportedDiagnostics => ImmutableArray.Create(Waits);

    public override void Initialize(AnalysisContext context)
    {
        context.EnableConcurrentExecution();
        context.ConfigureGeneratedCodeAnalysis(GeneratedCodeAnalysisFlags.None);
        context.RegisterSyntaxNodeAction(found =>
        {
            if (found.SemanticModel.GetDeclaredSymbol(found.Node, found.CancellationToken) is not IMethodSymbol method) return;
            // A job (`async Job`, `lib/Job.cs`) is kept as a coroutine is, and held to the same.
            if (Fusion.IsJobMethod(method))
            {
                foreach (var (where, wrong) in Fusion.CoroutineRefusals(method, found.Node, found.SemanticModel))
                    found.ReportDiagnostic(Diagnostic.Create(Waits, where, wrong));
                return;
            }
            if (!Fusion.IsRoutine(method.ReturnType)) return;
            if (!found.Node.DescendantNodes(node => node == found.Node || node is not (LocalFunctionStatementSyntax or AnonymousFunctionExpressionSyntax)).OfType<YieldStatementSyntax>().Any()) return;
            foreach (var (where, wrong) in Fusion.CoroutineRefusals(method, found.Node, found.SemanticModel))
                found.ReportDiagnostic(Diagnostic.Create(Waits, where, wrong));
        }, SyntaxKind.MethodDeclaration, SyntaxKind.LocalFunctionStatement);
        context.RegisterOperationAction(found =>
        {
            var call = (IInvocationOperation)found.Operation;
            bool start = call.TargetMethod is { Name: "Start", ContainingType: { Name: "Coroutine", ContainingNamespace.Name: "Coldwave" } };
            if (start && !(call.Arguments.Length == 1 && Bare(call.Arguments[0].Value) is IInvocationOperation { TargetMethod: IMethodSymbol made } && Fusion.IsCoroutine(made)))
                found.ReportDiagnostic(Diagnostic.Create(Waits, call.Syntax.GetLocation(),
                    "`Coroutine.Start` is given a call of one of the script's coroutines, as it is written there: `Coroutine.Start(Open(door))`. The engine keeps a coroutine it knows the slots of"));
            if (Fusion.IsCoroutine(call.TargetMethod) && !(Lifted(call).Parent is IArgumentOperation { Parent: IInvocationOperation { TargetMethod: { Name: "Start", ContainingType: { Name: "Coroutine", ContainingNamespace.Name: "Coldwave" } } } }))
                found.ReportDiagnostic(Diagnostic.Create(Waits, call.Syntax.GetLocation(),
                    $"`{call.TargetMethod.Name}` is a coroutine, made here and not started: a coroutine is made in `Coroutine.Start({call.TargetMethod.Name}(...))`, which runs it and keeps it in the world"));
        }, OperationKind.Invocation);
    }

    // What an argument is, under the conversion to `IEnumerator` it may be written with.
    static IOperation Bare(IOperation op) => op is IConversionOperation { IsImplicit: true } turned ? Bare(turned.Operand) : op;
    static IOperation Lifted(IOperation op) => op.Parent is IConversionOperation { IsImplicit: true } turned ? Lifted(turned) : op;
}

/// A static field is the program's, not the game's: scripts compiled ahead of time are
/// loaded once (an exported game's library, a web page's .NET), so a game loaded again
/// there, by a reset, a seek back or a second game, finds each static field as the game
/// before left it, where `frost`, which compiles a script at every load, starts it as
/// written. No test on the game's own folder sees the difference, so the field is
/// warned of on its line (CW109; a warning, the script still runs): one that some method
/// writes and that nothing puts back where a game loaded again starts. What puts it back:
///
/// - `OnRestore`, or a method `OnRestore` calls itself, assigns it or clears it
///   (`cache.Clear()`, `Array.Clear(cache)`, `Array.Fill(cache, 0)`): the cache that is
///   forgotten, which is what a static field is for;
/// - `OnScene` assigns it: it runs for the first scene of every game loaded;
/// - a `Step` assigns or clears it by a statement of its own, or by one of a method it
///   calls by a statement of its own, before it names it in any other way: the field is
///   each step's scratch, and nothing of the step before is read.
///
/// A write is an assignment, `++`, `ref` or `out`, and also one into what the field holds:
/// an element, a member, or a call that changes a collection (`Add`, `Remove`, `Push`…).
/// A field never written after it was made is a table and is left alone. So is every
/// static of a class marked `[FusionCompile]`: those are kept in the world. Nothing of the
/// engine's own is looked at.
[DiagnosticAnalyzer(LanguageNames.CSharp)]
public sealed class LeftBehind : DiagnosticAnalyzer
{
    static readonly DiagnosticDescriptor Left = new DiagnosticDescriptor(
        "CW109", "A static field a game loaded again finds as it was left", "{0}", "Coldwave", DiagnosticSeverity.Warning, isEnabledByDefault: true,
        customTags: new[] { WellKnownDiagnosticTags.NotConfigurable, WellKnownDiagnosticTags.CompilationEnd });

    public override ImmutableArray<DiagnosticDescriptor> SupportedDiagnostics => ImmutableArray.Create(Left);

    /// The calls that change what a collection holds.
    static readonly HashSet<string> Changes = new HashSet<string>
    {
        "Add", "AddRange", "AddFirst", "AddLast", "Append", "AppendLine", "Enqueue", "Dequeue", "Push", "Pop", "Insert", "InsertRange",
        "Remove", "RemoveAt", "RemoveAll", "RemoveRange", "RemoveFirst", "RemoveLast", "RemoveWhere", "TryAdd", "TryPop", "TryDequeue",
        "Set", "SetValue", "Sort", "Reverse", "UnionWith", "ExceptWith", "IntersectWith", "SymmetricExceptWith", "TrimExcess", "EnsureCapacity",
    };

    /// One write: the field, the method it is in, whether it puts the whole field back
    /// (an assignment, a clear), and where in the source it stands.
    readonly struct Write
    {
        public readonly ISymbol Field; public readonly IMethodSymbol In; public readonly bool Whole; public readonly SyntaxNode At;
        public Write(ISymbol field, IMethodSymbol method, bool whole, SyntaxNode at) { Field = field; In = method; Whole = whole; At = at; }
    }

    /// The method a piece of code is in, through the functions written inside it.
    static IMethodSymbol? Method(ISymbol? symbol)
    {
        while (symbol is IMethodSymbol { MethodKind: MethodKind.LocalFunction or MethodKind.AnonymousFunction } inner) symbol = inner.ContainingSymbol;
        return symbol as IMethodSymbol;
    }

    /// The static field (or the static property that is only a field) a write lands in,
    /// and whether it is the field itself that is written and not something it holds.
    static (ISymbol? Field, bool Itself) Static(IOperation? target)
    {
        bool itself = true;
        while (true)
        {
            switch (target)
            {
                case IFieldReferenceOperation field when field.Field.IsStatic: return (Ours(field.Field) ? field.Field : null, itself);
                case IPropertyReferenceOperation property when property.Property.IsStatic: return (Ours(property.Property) && Plain(property.Property) ? property.Property : null, itself);
                case IFieldReferenceOperation field: target = field.Instance; itself = false; continue;
                case IPropertyReferenceOperation property: target = property.Instance; itself = false; continue;
                case IArrayElementReferenceOperation element: target = element.ArrayReference; itself = false; continue;
                case IConversionOperation cast: target = cast.Operand; continue;
                case IParenthesizedOperation inside: target = inside.Operand; continue;
                default: return (null, false);
            }
        }
    }

    /// A property with nothing behind it but the field the compiler makes for it.
    static bool Plain(IPropertySymbol property) =>
        property.SetMethod != null && property.ContainingType.GetMembers().OfType<IFieldSymbol>().Any(field => SymbolEqualityComparer.Default.Equals(field.AssociatedSymbol, property));

    /// A field of the game's own writing that is not kept in the world.
    static bool Ours(ISymbol field)
    {
        if (field.IsImplicitlyDeclared || field is IFieldSymbol { IsConst: true } || !Owned.Sourced(field) || SameEverywhere.InFusion(field)) return false;
        for (INamespaceSymbol? space = field.ContainingNamespace; space != null && !space.IsGlobalNamespace; space = space.ContainingNamespace)
            if (space.Name == "Coldwave" && space.ContainingNamespace.IsGlobalNamespace) return false;
        return true;
    }

    public override void Initialize(AnalysisContext context)
    {
        context.EnableConcurrentExecution();
        context.ConfigureGeneratedCodeAnalysis(GeneratedCodeAnalysisFlags.None);
        context.RegisterCompilationStartAction(start =>
        {
            var writes = new ConcurrentBag<Write>();
            var calls = new ConcurrentBag<(IMethodSymbol From, IMethodSymbol To)>();
            // `puts`: the write gives the field a value that owes nothing to the one it had.
            void Note(IOperation? target, OperationAnalysisContext found, bool puts)
            {
                (ISymbol? field, bool itself) = Static(target);
                // What makes a field (its own line, the type's static constructor) is no write.
                if (field == null || !(Method(found.ContainingSymbol) is IMethodSymbol method) || method.MethodKind == MethodKind.StaticConstructor) return;
                writes.Add(new Write(field, method, puts && itself, found.Operation.Syntax));
            }
            start.RegisterOperationAction(found =>
            {
                switch (found.Operation)
                {
                    case IAssignmentOperation set when set.Target is ITupleOperation parts:
                        foreach (IOperation part in parts.Elements) Note(part, found, true);
                        break;
                    case IAssignmentOperation set: Note(set.Target, found, set is ISimpleAssignmentOperation); break;
                    case IIncrementOrDecrementOperation step: Note(step.Target, found, false); break;
                    case IArgumentOperation given when given.Parameter?.RefKind is RefKind.Ref or RefKind.Out: Note(given.Value, found, given.Parameter.RefKind == RefKind.Out); break;
                    case IInvocationOperation called:
                        if (Method(found.ContainingSymbol) is IMethodSymbol caller && Owned.Sourced(called.TargetMethod.OriginalDefinition))
                            calls.Add((caller, called.TargetMethod.OriginalDefinition));
                        bool arrays = called.TargetMethod.ContainingType is { Name: "Array", ContainingNamespace: { Name: "System" } } && called.TargetMethod.Name is "Clear" or "Fill";
                        if (arrays && called.Arguments.Length > 0) Note(called.Arguments[0].Value, found, true);
                        else if (called.Instance != null && called.TargetMethod.Name == "Clear") Note(called.Instance, found, true);
                        else if (called.Instance != null && Changes.Contains(called.TargetMethod.Name) && Static(called.Instance).Field != null)
                            writes.Add(new Write(Static(called.Instance).Field!, Method(found.ContainingSymbol) ?? called.TargetMethod, false, called.Syntax));
                        break;
                }
            }, OperationKind.SimpleAssignment, OperationKind.CompoundAssignment, OperationKind.CoalesceAssignment, OperationKind.DeconstructionAssignment,
                OperationKind.Increment, OperationKind.Decrement, OperationKind.Argument, OperationKind.Invocation);
            start.RegisterCompilationEndAction(end =>
            {
                var same = SymbolEqualityComparer.Default;
                bool restores(IMethodSymbol method) => method.Name == "OnRestore"
                    || calls.Any(call => call.From.Name == "OnRestore" && same.Equals(call.To, method.OriginalDefinition));
                bool starts(Write write) => write.Whole && (restores(write.In) || write.In.Name == "OnScene" || StepsOwn(write));
                foreach (var field in writes.GroupBy(write => write.Field, same))
                {
                    if (field.Any(starts)) continue;
                    // The same sentence every run, whichever thread found its write first.
                    Write first = field.OrderBy(write => write.At.SyntaxTree.FilePath, StringComparer.Ordinal).ThenBy(write => write.At.SpanStart).First();
                    string name = field.Key!.Name;
                    end.ReportDiagnostic(Diagnostic.Create(Left, field.Key.Locations[0],
                        $"`{name}` is a static field that `{first.In.Name}` writes and `OnRestore` does not put back: scripts compiled ahead of time are loaded once for the program, so a game loaded again in a shipped player (a reset, a seek back, the game started a second time) finds `{name}` as the game before left it, where `frost` starts every load with it as written. Assign or clear it in `public static void OnRestore()` or in a method it calls, or keep what the game must keep in the `[State]` struct"));
                }
            });
        });
    }

    /// Whether a write is a statement of a `Step`'s own, or of a method a `Step` of its
    /// class calls by a statement of its own, that puts the field back before the step
    /// names it in any other way: then nothing a step before left is ever read.
    static bool StepsOwn(Write write)
    {
        string name = write.Field.Name;
        if (!(Alone(write.At, name) is BlockSyntax body) || !(body.Parent is MethodDeclarationSyntax method)) return false;
        if (write.In.Name == "Step") return true;
        foreach (IMethodSymbol step in write.In.ContainingType.GetMembers("Step").OfType<IMethodSymbol>())
            foreach (SyntaxReference written in Owned.Declared(step))
                if (written.GetSyntax() is MethodDeclarationSyntax { Body: BlockSyntax steps })
                    foreach (ExpressionStatementSyntax statement in steps.Statements.OfType<ExpressionStatementSyntax>())
                        if (statement.Expression is InvocationExpressionSyntax { Expression: IdentifierNameSyntax called } && called.Identifier.ValueText == method.Identifier.ValueText)
                            return !Named(steps, name).Any(named => named.SpanStart < statement.SpanStart);
        return false;
    }

    /// The block a write is a statement of, when the statement names the field once and
    /// nothing before it in the block names it.
    static BlockSyntax? Alone(SyntaxNode at, string name) =>
        at.Parent is ExpressionStatementSyntax statement && statement.Parent is BlockSyntax body
            && Named(body, name).Count(named => named.SpanStart < statement.Span.End) == 1 ? body : null;

    static IEnumerable<IdentifierNameSyntax> Named(SyntaxNode within, string name) =>
        within.DescendantNodes().OfType<IdentifierNameSyntax>().Where(named => named.Identifier.ValueText == name);
}
