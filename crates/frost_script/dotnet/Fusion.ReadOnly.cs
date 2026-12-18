// Fusion, `IReadOnlyList<T>` and `IReadOnlyDictionary<K, V>`: a value of either is whatever
// was turned into it, and .NET finds out which as it runs. Fusion finds it out before, from
// the whole program (a closed world): for each of these types, every place a value is turned
// into it is looked at, in every file compiled with the script, and when every one turns the
// same kind of thing into it (a `T[]`, a `List<T>`, a `Dictionary<K, V>` of exactly its
// types), the type is that kind wherever it is written (`Bind`), so `Count`, `xs[i]`, `foreach`,
// `TryGetValue` and the rest are the array's, the list's or the dictionary's own, and nothing
// is asked as the step runs. Where one place turns another kind into it (a list here and an
// array there, a class of the script's that is one, .NET's own `ReadOnlyCollection`, a value
// handed in by .NET or the engine, or taken by a pattern from an `object`), the type stays an
// interface, and what uses it is refused with the place that made it so.
using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;

public sealed partial class Fusion
{
    // For each closed type of the two, the kind every value of it is, or why it is no one kind;
    // and the compilation that was proven. One walk runs on one thread.
    [ThreadStatic] static Dictionary<ITypeSymbol, (ITypeSymbol? Kind, string? Why)>? shown;
    [ThreadStatic] static Compilation? shownOf;

    static bool IsReadOnly(ITypeSymbol? type) => type is INamedTypeSymbol { Name: "IReadOnlyList", Arity: 1 } or INamedTypeSymbol { Name: "IReadOnlyDictionary", Arity: 2 }
        && type.ContainingNamespace?.ToDisplayString() == "System.Collections.Generic";

    /// What every value of a read-only collection type is, proven over the whole program; none
    /// for another type, or for one given more than one kind.
    static ITypeSymbol? Behind(ITypeSymbol? type) => IsReadOnly(type) && !Open(type) && Shown(type!) is { Kind: ITypeSymbol kind } ? kind : null;

    /// Why a read-only collection type is no one kind; none when it is one, or is not one.
    static string? Unshown(ITypeSymbol? type) => IsReadOnly(type) && !Open(type) ? Shown(type!).Why : null;

    static (ITypeSymbol? Kind, string? Why) Shown(ITypeSymbol type)
    {
        if (binder == null) return (null, null);
        if (!ReferenceEquals(shownOf, binder)) (shown, shownOf) = (Prove(binder), binder);
        type = type.WithNullableAnnotation(NullableAnnotation.None);
        if (shown!.TryGetValue(type, out var found)) return found;
        // A type no value is ever turned into holds nothing but `null`: any kind is it.
        return (Shapes(type)[0], null);
    }

    // The kinds a value of the type may be: an array or a list of its items, a dictionary of its pairs.
    static ITypeSymbol[] Shapes(ITypeSymbol type)
    {
        var named = (INamedTypeSymbol)type;
        if (named.Arity == 2) return new ITypeSymbol[] { binder!.GetTypeByMetadataName("System.Collections.Generic.Dictionary`2")!.Construct(named.TypeArguments[0], named.TypeArguments[1]) };
        return new ITypeSymbol[] { binder!.CreateArrayTypeSymbol(named.TypeArguments[0]), binder!.GetTypeByMetadataName("System.Collections.Generic.List`1")!.Construct(named.TypeArguments[0]) };
    }

    // Every place of the program a value is turned into one of the two types, and what it is.
    static Dictionary<ITypeSymbol, (ITypeSymbol? Kind, string? Why)> Prove(Compilation compilation)
    {
        // What each closed type is given, and what one of a type parameter is (`IReadOnlyList<T>`
        // in a generic), which any closed type of the same interface may be.
        var given = new Dictionary<ITypeSymbol, List<(ITypeSymbol? From, string? Said, Location Where)>>(SymbolEqualityComparer.Default);
        var open = new Dictionary<ITypeSymbol, List<(ITypeSymbol? From, string? Said, ITypeSymbol To, Location Where)>>(SymbolEqualityComparer.Default);
        void Give(ITypeSymbol to, ITypeSymbol? from, Location where, string? said = null)
        {
            if (to is INamedTypeSymbol { IsTupleType: true } tuple && from is INamedTypeSymbol { IsTupleType: true } parts && parts.TupleElements.Length == tuple.TupleElements.Length)
            {
                for (int at = 0; at < tuple.TupleElements.Length; at++)
                    if (!SymbolEqualityComparer.Default.Equals(tuple.TupleElements[at].Type, parts.TupleElements[at].Type)) Give(tuple.TupleElements[at].Type, parts.TupleElements[at].Type, where);
                return;
            }
            // A conversion of something that holds one, from something that does not hold
            // the same (an array of arrays as an array of lists, through covariance): what it
            // holds came from somewhere this does not follow.
            if (!IsReadOnly(to))
            {
                foreach (ITypeSymbol inside in Within(to))
                    if (!Within(from).Contains(inside, SymbolEqualityComparer.Default)) Give(inside, binder!.ObjectType, where, "what is in a value of another type, turned into one");
                return;
            }
            to = to.WithNullableAnnotation(NullableAnnotation.None);
            if (Open(to))
            {
                if (!open.TryGetValue(to.OriginalDefinition, out var them)) open[to.OriginalDefinition] = them = new List<(ITypeSymbol?, string?, ITypeSymbol, Location)>();
                them.Add((from, said, to, where));
                return;
            }
            if (!given.TryGetValue(to, out var list)) given[to] = list = new List<(ITypeSymbol?, string?, Location)>();
            list.Add((from, said, where));
        }
        foreach (SyntaxTree tree in compilation.SyntaxTrees)
        {
            SemanticModel model = compilation.GetSemanticModel(tree);
            foreach (SyntaxNode node in tree.GetRoot().DescendantNodes())
            {
                switch (node)
                {
                    // `[1, 2]` made for the interface is a type .NET makes for it, none of the three.
                    case CollectionExpressionSyntax made when IsReadOnly(model.GetTypeInfo(made).ConvertedType):
                        Give(model.GetTypeInfo(made).ConvertedType!, compilation.ObjectType, made.GetLocation(), "a collection expression (.NET makes a type of its own for it)");
                        continue;
                    case CastExpressionSyntax cast:
                        Give(model.GetTypeInfo(cast).Type!, model.GetTypeInfo(cast.Expression).Type, cast.GetLocation());
                        break;
                    case BinaryExpressionSyntax { RawKind: (int)SyntaxKind.AsExpression } taken:
                        Give(model.GetTypeInfo(taken.Right).Type!, model.GetTypeInfo(taken.Left).Type, taken.GetLocation());
                        break;
                    // A pattern takes it from what is matched, which could be anything.
                    case DeclarationPatternSyntax or TypePatternSyntax or RecursivePatternSyntax:
                        TypeSyntax? named = node switch { DeclarationPatternSyntax d => d.Type, TypePatternSyntax t => t.Type, RecursivePatternSyntax r => r.Type, _ => null };
                        if (named != null && model.GetTypeInfo(named).Type is ITypeSymbol matched) Give(matched, compilation.ObjectType, node.GetLocation(), "what a pattern takes from a value of another type");
                        break;
                    case ForEachStatementSyntax each when model.GetForEachStatementInfo(each) is { ElementType: ITypeSymbol item } && model.GetDeclaredSymbol(each) is ILocalSymbol local
                        && !SymbolEqualityComparer.Default.Equals(item, local.Type):
                        Give(local.Type, item, each.Identifier.GetLocation());
                        break;
                    // A method of the script's that .NET or the engine calls: what it is handed is theirs.
                    case BaseMethodDeclarationSyntax declared when model.GetDeclaredSymbol(declared) is IMethodSymbol method && Outside(method):
                        foreach (IParameterSymbol parameter in method.Parameters) Give(parameter.Type, compilation.ObjectType, declared.GetLocation(), "what .NET or the engine hands to a method of the script's");
                        break;
                }
                if (node is not ExpressionSyntax expression) continue;
                TypeInfo info = model.GetTypeInfo(expression);
                if (info.ConvertedType is ITypeSymbol to && info.Type is ITypeSymbol from && !SymbolEqualityComparer.Default.Equals(from, to))
                    Give(to, from, expression.GetLocation(), expression is ArrayCreationExpressionSyntax or ImplicitArrayCreationExpressionSyntax ? Fresh : null);
                // What .NET or the engine hands out of its own: a member that says it gives one.
                if (expression is SimpleNameSyntax or ElementAccessExpressionSyntax && model.GetSymbolInfo(expression).Symbol is ISymbol member && !Owned.Sourced(member))
                    foreach (ITypeSymbol handed in Handed(member)) Give(handed, compilation.ObjectType, expression.GetLocation(), $"what `{member.Name}`, of .NET's or the engine's, hands out");
            }
        }
        var proven = new Dictionary<ITypeSymbol, (ITypeSymbol?, string?)>(SymbolEqualityComparer.Default);
        foreach (ITypeSymbol type in given.Keys.Concat(open.Keys.SelectMany(definition => given.Keys.Where(closed => SymbolEqualityComparer.Default.Equals(closed.OriginalDefinition, definition)))).Distinct(SymbolEqualityComparer.Default))
        {
            var sources = given.TryGetValue(type, out var some) ? some.ToList() : new List<(ITypeSymbol? From, string? Said, Location Where)>();
            if (open.TryGetValue(type.OriginalDefinition, out var generic))
                foreach (var (from, said, to, where) in generic)
                    sources.Add((Like(from, to, type), said, where));
            proven[type] = Judge(type, sources);
        }
        return proven;
    }

    // What is said of an array made where it is turned into the type, which nothing else holds.
    const string Fresh = "an array just made";

    // The kind every source is, or the first that differs. An array just made is a list of
    // its items as well as an array: where one is turned into a type that is given lists
    // too, it is a list of its items there (nothing else holds the array to tell).
    static (ITypeSymbol? Kind, string? Why) Judge(ITypeSymbol type, List<(ITypeSymbol? From, string? Said, Location Where)> sources)
    {
        ITypeSymbol[] kinds = Shapes(type);
        static string A(ITypeSymbol of) => (of.ToDisplayString()[0] is 'a' or 'e' or 'i' or 'o' or 'u' ? "an `" : "a `") + of.ToDisplayString() + "`";
        static string At(Location where) => $"{System.IO.Path.GetFileName(where.SourceTree?.FilePath)} line {where.GetLineSpan().StartLinePosition.Line + 1}";
        bool listed = sources.Any(s => s.From != null && s.Said == null && kinds.Length > 1 && SymbolEqualityComparer.Default.Equals(kinds[1], s.From.WithNullableAnnotation(NullableAnnotation.None)));
        ITypeSymbol? kind = null;
        string firstAt = "";
        foreach (var (from, said, where) in sources)
        {
            if (from == null) continue;
            string at = $"{(said == null || said == Fresh ? A(from) : said)} at {At(where)}";
            ITypeSymbol? one = said is null or Fresh ? kinds.FirstOrDefault(k => SymbolEqualityComparer.Default.Equals(k, from.WithNullableAnnotation(NullableAnnotation.None))) : null;
            if (one != null && said == Fresh && listed) one = kinds[1];
            if (one == null)
                return (null, $"`{type.ToDisplayString()}` (it is given {at}; Fusion has one only where every value given to it, in the whole program, is an array, or every one a `List`, or a `Dictionary`, of its own types)");
            if (kind != null && !SymbolEqualityComparer.Default.Equals(kind, one))
                return (null, $"`{type.ToDisplayString()}` (it is given {firstAt} and {at}; Fusion has one only where every value given to it, in the whole program, is of one kind, or is an array made where it is given)");
            if (kind == null) (kind, firstAt) = (one, at);
        }
        return (kind ?? kinds[0], null);
    }

    // What a value turned into a type of type parameters is, where those are the closed type's
    // own: `T[]` into `IReadOnlyList<T>` is an `int[]` for `IReadOnlyList<int>`. Anything whose
    // parameters do not line up so is not one of the kinds (and so is refused).
    static ITypeSymbol? Like(ITypeSymbol? from, ITypeSymbol to, ITypeSymbol closed)
    {
        if (from == null) return null;
        var arguments = ((INamedTypeSymbol)to).TypeArguments;
        var wanted = ((INamedTypeSymbol)closed).TypeArguments;
        ITypeSymbol Put(ITypeSymbol t)
        {
            for (int at = 0; at < arguments.Length; at++)
                if (SymbolEqualityComparer.Default.Equals(t, arguments[at])) return wanted[at];
            return t;
        }
        return from switch
        {
            IArrayTypeSymbol { Rank: 1 } array => binder!.CreateArrayTypeSymbol(Put(array.ElementType)),
            INamedTypeSymbol { IsGenericType: true } named when !Open(Put(named.TypeArguments[0])) => named.OriginalDefinition.Construct(named.TypeArguments.Select(Put).ToArray()),
            _ => from,
        };
    }

    // The read-only collection types a type has in it, itself too.
    static IEnumerable<ITypeSymbol> Within(ITypeSymbol? type)
    {
        if (type == null) yield break;
        if (IsReadOnly(type)) yield return type;
        IEnumerable<ITypeSymbol> parts = type switch
        {
            IArrayTypeSymbol array => new[] { array.ElementType },
            INamedTypeSymbol named => named.TypeArguments,
            _ => Array.Empty<ITypeSymbol>(),
        };
        foreach (ITypeSymbol part in parts)
            foreach (ITypeSymbol inner in Within(part)) yield return inner;
    }

    // The types of what a member of .NET's or the engine's hands out, where its own
    // declaration names one of the two (a `List<IReadOnlyList<T>>`'s indexer gives back what
    // it was given, which is followed where it was given).
    static IEnumerable<ITypeSymbol> Handed(ISymbol member)
    {
        (ITypeSymbol? Own, ITypeSymbol? Made)[] pairs = member switch
        {
            IMethodSymbol method => method.Parameters.Where(p => p.RefKind is RefKind.Out or RefKind.Ref).Select(p => ((ITypeSymbol?)p.OriginalDefinition.Type, (ITypeSymbol?)p.Type))
                .Append((method.OriginalDefinition.ReturnType, method.ReturnType)).ToArray(),
            IPropertySymbol property => new[] { ((ITypeSymbol?)property.OriginalDefinition.Type, (ITypeSymbol?)property.Type) },
            IFieldSymbol field => new[] { ((ITypeSymbol?)field.OriginalDefinition.Type, (ITypeSymbol?)field.Type) },
            _ => Array.Empty<(ITypeSymbol?, ITypeSymbol?)>(),
        };
        return pairs.Where(pair => Within(pair.Own).Any()).SelectMany(pair => Within(pair.Made));
    }

    // A method of the script's that is called from outside it: one that overrides or makes
    // good a member of .NET's or the engine's.
    static bool Outside(IMethodSymbol method)
    {
        if (method.OverriddenMethod is IMethodSymbol over && !Owned.Sourced(over)) return true;
        if (method.ExplicitInterfaceImplementations.Any(m => !Owned.Sourced(m))) return true;
        return method.ContainingType?.AllInterfaces.Where(face => !Owned.Sourced(face))
            .SelectMany(face => face.GetMembers().OfType<IMethodSymbol>())
            .Any(m => SymbolEqualityComparer.Default.Equals(method.ContainingType.FindImplementationForInterfaceMember(m), method)) ?? false;
    }
}
