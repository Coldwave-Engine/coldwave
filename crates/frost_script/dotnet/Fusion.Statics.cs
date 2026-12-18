// Fusion, static fields: what a class keeps from one step to the next outside the `[State]`
// struct. A static field of a class the walk has is a place of the module's statics area
// (`fusion/emit/statics.rs` lays it out), written `(static CLASS.FIELD)` in the trees and
// declared `(static CLASS.FIELD TYPE)`. What a static field holds (an array, a list, an
// object, a string) is made in the persistent heap after the fields, never in the step's
// arena: the engine finds each such `new` over the trees (`fusion/lasting.rs`), so the walk
// says nothing of it. What a class gives its static fields where they are
// declared, and its static constructor, are one function of the trees, named in an
// `(init FUNCTION)` line: the module runs each once, in the order of those lines, before
// the first step, as the .NET host runs every static constructor before it.
//
// .NET runs a class's static constructor when the class is first used, so the order is
// .NET's only when it cannot show. The walk holds that: a class's beginning reads another
// class's static fields only when they are numbers, truths or structs of them, the other
// class then begins first, two classes never read each other's, none writes another's, and
// none asks the engine (there is no world before the first step). See `Fusion.Walk.cs`.
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    // The classes whose static fields the trees have, in the order met, and how many of
    // them have had their beginning written.
    readonly List<INamedTypeSymbol> keeping = new List<INamedTypeSymbol>();
    int begun;
    // Each such class's beginning, for those that have one.
    readonly Dictionary<INamedTypeSymbol, Verdict> beginnings = new Dictionary<INamedTypeSymbol, Verdict>(SymbolEqualityComparer.Default);

    const string NotFusion = "it is not in Fusion, the part of C# that runs with no .NET under it";

    // A static field's name in the trees: its class as the trees spell it, and its own.
    static string StaticName(IFieldSymbol field) => Spelled(field.ContainingType) + "." + field.Name;

    // A static field that is a place: not a constant, and not one folded in as a constant is.
    bool IsKept(IFieldSymbol field) => field.IsStatic && !field.IsConst && field.AssociatedSymbol == null && Fixed(field) == null;

    // Whether the walk writes trees for a class: it is marked, or every class is tried.
    bool Compiles(INamedTypeSymbol type) => IsFusion(type)
        || (auto && Owned.Games(type));

    // What a class's static constructor is to the compiler: its own, or the one made for
    // what its static fields are given where they are declared. None when it has neither.
    static IMethodSymbol? Starter(INamedTypeSymbol type) => type.StaticConstructors.FirstOrDefault();

    // Why a static field of this type cannot be kept; nothing when it can. What a static
    // field holds is in the world, by value, under both routes (`Fusion.Kept.cs`,
    // `fusion/kept.rs`): a dictionary slot by slot, an object of a class above or below
    // another with the number of its class. What neither route could hand out is refused.
    string? Unkept(ITypeSymbol? type) => Unkept(type, new HashSet<ITypeSymbol>(SymbolEqualityComparer.Default));

    // Every type what the field holds is made of is looked at once, however deep
    // (it was looked at eight levels deep and taken past that).
    string? Unkept(ITypeSymbol? type, HashSet<ITypeSymbol> seen)
    {
        if (IsSorted(type) || type is INamedTypeSymbol { Name: "FusedSorted" } && IsFusedSorted(type))
            return $"a `{type!.ToDisplayString()}`: a sorted set is not kept in a static field yet (the world keeps what a static field holds by value from both routes, and has no such way to keep a sorted set)";
        // A set is the engine's own C# under Fusion and .NET's under .NET: the world has its
        // slots from both, as it has a dictionary's, when its items are whole numbers or
        // strings (.NET's order never depends on a string's hash: it is the slots').
        if ((IsSet(type) && !(WholeItem(((INamedTypeSymbol)type!).TypeArguments[0]) || IsText(((INamedTypeSymbol)type!).TypeArguments[0]))) || type is INamedTypeSymbol { Name: "FusedStrings" } && IsFusedSorted(type))
            return $"a `{type!.ToDisplayString()}`: a set of anything but `int`, `long` or `string` is not kept in a static field (the world keeps a set slot by slot, so that it is gone over in .NET's order after it is put back, and has that for a set of whole numbers and one of strings)";
        if (IsSet(type) || (type is INamedTypeSymbol { Arity: 1 } set && IsFusedDictionary(set))) return null;
        if (type is INamedTypeSymbol { Arity: 2 } keyed && (IsDictionary(type) || IsFusedDictionary(keyed)))
            return Unkept(keyed.TypeArguments[0], seen) ?? Unkept(keyed.TypeArguments[1], seen);
        type = Bind(type);
        if (LaneKind(type) != null)
            return $"a `{type!.ToDisplayString()}`: a vector is not kept in a static field yet (the world keeps what a static field holds as numbers from both routes, and has no way to keep a vector's lanes)";
        if (type == null || !seen.Add(type)) return null;
        if (IsRandom(type)) return "a `System.Random`: a random source is not kept in a static field (what .NET's own has drawn cannot be read back out of it to put a game back to an earlier moment; `World.Random` is the game's own)";
        if (ElementOf(type) is ITypeSymbol element) return Unkept(element, seen);
        // An object held as a class above its own, or as an interface, is any of the classes it can be.
        if (IsFace(type) || Numbered(type))
            return Can(type).Append(type).Where(IsObject).SelectMany(one => ObjectFields(one)).Select(f => Unkept(f.Type, seen)).FirstOrDefault(found => found != null);
        if (IsObject(type)) return ObjectFields(type).Select(f => Unkept(f.Type, seen)).FirstOrDefault(found => found != null);
        if (IsValue(type) || type is INamedTypeSymbol { IsTupleType: true } || Nullable(type)) return Parts(type).Select(p => Unkept(p.Type, seen)).FirstOrDefault(found => found != null);
        return null;
    }


    // The classes whose objects these static fields can come to hold as a class above their
    // own or as an interface, each with the number it keeps: the trees say them, so that
    // what keeps the static fields can tell which class an object is (`fusion/kept.rs`).
    List<INamedTypeSymbol> KeptKinds(IEnumerable<ITypeSymbol> held)
    {
        var seen = new HashSet<ITypeSymbol>(SymbolEqualityComparer.Default);
        var kinds = new List<INamedTypeSymbol>();
        void Visit(ITypeSymbol? type)
        {
            if (type is INamedTypeSymbol { Arity: 2 } keyed && (IsDictionary(type) || IsFusedDictionary(keyed)))
            {
                Visit(keyed.TypeArguments[0]);
                Visit(keyed.TypeArguments[1]);
                return;
            }
            type = Bind(type);
            if (type == null || !seen.Add(type)) return;
            if (ElementOf(type) is ITypeSymbol element) Visit(element);
            else if (IsFace(type) || Numbered(type))
                foreach (INamedTypeSymbol one in Can(type).Append(type).OfType<INamedTypeSymbol>().Where(one => IsObject(one)))
                {
                    if (!one.IsAbstract && !kinds.Contains(one, SymbolEqualityComparer.Default) && Value(one) != null) kinds.Add(one);
                    foreach (IFieldSymbol field in ObjectFields(one)) Visit(field.Type);
                }
            else if (IsObject(type)) foreach (IFieldSymbol field in ObjectFields(type)) Visit(field.Type);
            else if (IsValue(type) || type is INamedTypeSymbol { IsTupleType: true } || Nullable(type)) foreach (var part in Parts(type)) Visit(part.Type);
        }
        foreach (ITypeSymbol type in held) Visit(type);
        return kinds.OrderBy(Id).ToList();
    }

    // A static field where it is declared in a marked class: refused there when it cannot be kept.
    void Declared(IFieldSymbol field)
    {
        if (!IsKept(field)) return;
        if (Generic(field.ContainingType))
            Refuse(field.Locations[0], $"the static field `{field.Name}` of a class with type parameters (each list of types would have fields of its own): {NotFusion}");
        else if (Unkept(field.Type) is string why) Refuse(field.Locations[0], $"the static field `{field.Name}`, {why}: {NotFusion}");
        else if (Value(field.Type) == null) Refuse(field.Locations[0], $"the static field `{field.Name}`, a {Spoken(field.Type)}, which is a type Fusion has not: {NotFusion}");
        else Keeps(field.ContainingType);
    }

    void Keeps(INamedTypeSymbol type)
    {
        if (!keeping.Contains(type, SymbolEqualityComparer.Default)) keeping.Add(type);
    }

    // A static field read or written: its place in the statics area.
    string? Static(IOperation op)
    {
        if (op is not IFieldReferenceOperation { Instance: null, Field: var field } || !IsKept(field)) return null;
        INamedTypeSymbol owner = field.ContainingType;
        if (Generic(owner)) return Refuse(op, $"the static field `{field.Name}` of a class with type parameters (each list of types would have fields of its own)");
        if (Unkept(field.Type) is string why) return Refuse(op, $"the static field `{field.Name}`, {why}");
        if (!Compiles(owner))
            return Refuse(op, $"the static field `{field.Name}` of `{owner.Name}`, a class that is not marked `[FusionCompile]` (Fusion keeps the static fields of the classes it compiles, and no other's)");
        if (Value(field.Type) == null) return Refuse(op, $"the static field `{field.Name}`, a {Spoken(field.Type)}, which is a type Fusion has not");
        Keeps(owner);
        // A method that uses a class's static fields runs after the class has begun: when
        // every method is tried, it compiles only if the beginning does.
        if (Starter(owner) is IMethodSymbol starter && !SymbolEqualityComparer.Default.Equals(current?.Method, starter)) current?.Calls.Add(starter);
        return $"(static {StaticName(field)})";
    }

    // The beginnings of the classes met so far, each written once; writing one may meet
    // more classes. Whether any was written.
    bool Beginnings()
    {
        bool any = false;
        for (; begun < keeping.Count; begun++, any = true) Begin(keeping[begun]);
        return any;
    }

    // One class's beginning as a function of the trees: what each static field is given
    // where it is declared, in the order written, then its static constructor.
    void Begin(INamedTypeSymbol type)
    {
        if (Starter(type) is not IMethodSymbol starter) return;
        var (outerModel, outerWritten, outerLine) = (model, written, line);
        var verdict = new Verdict(starter, Function(starter), IsFusion(type), type.Locations[0]) { Beginning = true };
        int start = code.Length;
        current = verdict;
        Line($"(fn {verdict.Function} (params) (returns)");
        depth++;
        var bodies = new List<ConstructorDeclarationSyntax>();
        foreach (SyntaxReference reference in Owned.Declared(type))
        {
            At(reference.SyntaxTree);
            foreach (MemberDeclarationSyntax member in ((TypeDeclarationSyntax)reference.GetSyntax()).Members)
                switch (member)
                {
                    case FieldDeclarationSyntax field when field.Modifiers.Any(m => m.Text == "static"):
                        foreach (VariableDeclaratorSyntax one in field.Declaration.Variables)
                        {
                            if (one.Initializer == null || model.GetDeclaredSymbol(one) is not IFieldSymbol symbol || !IsKept(symbol)) continue;
                            if (model.GetOperation(one.Initializer) is not ISymbolInitializerOperation { Value: IOperation value }) continue;
                            line = written ? 0 : one.GetLocation().GetLineSpan().StartLinePosition.Line + 1;
                            string place = Unkept(symbol.Type) is string why ? Refuse(value, $"the static field `{symbol.Name}`, {why}")
                                : Value(symbol.Type) == null ? Refuse(value, $"the static field `{symbol.Name}`, a {Spoken(symbol.Type)}, which is a type Fusion has not")
                                : $"(static {StaticName(symbol)})";
                            Line($"(set {line} {place} {Expression(value)})");
                        }
                        break;
                    case ConstructorDeclarationSyntax made when made.Modifiers.Any(m => m.Text == "static"):
                        bodies.Add(made);
                        break;
                }
        }
        foreach (ConstructorDeclarationSyntax made in bodies)
        {
            At(made.SyntaxTree);
            line = 0;
            if (model.GetOperation(made) is IConstructorBodyOperation body) Statement(body.BlockBody ?? body.ExpressionBody);
        }
        depth--;
        Line(")");
        current = null;
        verdict.Text = code.ToString(start, code.Length - start);
        code.Length = start;
        Verdicts.Add(verdict);
        beginnings[type] = verdict;
        (model, written, line) = (outerModel, outerWritten, outerLine);
    }

    // What a class's beginning can reach: the static fields it reads and those it writes,
    // and the first thing it asks of the engine.
    sealed class Reach
    {
        public readonly HashSet<IFieldSymbol> Read = new HashSet<IFieldSymbol>(SymbolEqualityComparer.Default);
        public readonly HashSet<IFieldSymbol> Wrote = new HashSet<IFieldSymbol>(SymbolEqualityComparer.Default);
        /// Arrays read only for how long they are (`Other.names.Length`).
        public readonly HashSet<IFieldSymbol> Measured = new HashSet<IFieldSymbol>(SymbolEqualityComparer.Default);
        public IInvocationOperation? Asks;
        /// The other classes whose methods it calls: such a class begins when first
        /// called, under .NET, so it must have begun by then here too.
        public readonly HashSet<INamedTypeSymbol> Calls = new HashSet<INamedTypeSymbol>(SymbolEqualityComparer.Default);
    }

    // Whether a use of a field is the target of a write, or hands the field itself on.
    // A field of a struct in a static field (`Other.at.X = 50`) and a part of a tuple that
    // is given values (`(Other.a, x) = ...`) are writes of the static field too.
    static bool Stored(IOperation op)
    {
        while (op.Parent is IFieldReferenceOperation { Instance: IOperation within } && within == op && op.Type is { IsValueType: true }
            || op.Parent is ITupleOperation) op = op.Parent!;
        if (op.Parent is IDeconstructionAssignmentOperation apart && apart.Target == op) return true;
        return StoredHere(op);
    }

    static bool StoredHere(IOperation op) => op.Parent switch
    {
        IAssignmentOperation assignment => assignment.Target == op,
        IIncrementOrDecrementOperation => true,
        IArgumentOperation { Parameter: { RefKind: RefKind.Ref or RefKind.Out } } => true,
        _ => op.Syntax.Parent is RefExpressionSyntax,
    };

    // The code of a method, a constructor or a property's reader, wherever it is written.
    IEnumerable<IOperation> Bodies(ISymbol? symbol)
    {
        foreach (SyntaxReference reference in (symbol == null ? System.Collections.Immutable.ImmutableArray<SyntaxReference>.Empty : Owned.Declared(symbol)))
        {
            SyntaxNode syntax = reference.GetSyntax();
            SemanticModel at = syntax.SyntaxTree == model.SyntaxTree ? model : Owned.Model(model.Compilation, syntax.SyntaxTree);
            if (at.GetOperation(syntax) is IOperation body) yield return body;
            // What an object's fields are given where they are declared runs with its constructor.
            if (symbol is IMethodSymbol { MethodKind: MethodKind.Constructor, IsStatic: false } made)
                foreach (SyntaxReference type in Owned.Declared(made.ContainingType))
                    foreach (EqualsValueClauseSyntax given in type.GetSyntax().DescendantNodes().OfType<EqualsValueClauseSyntax>().Where(g => g.Parent is VariableDeclaratorSyntax { Parent: { Parent: FieldDeclarationSyntax } } or PropertyDeclarationSyntax))
                    {
                        SemanticModel there = given.SyntaxTree == model.SyntaxTree ? model : Owned.Model(model.Compilation, given.SyntaxTree);
                        if (there.GetOperation(given) is IOperation value) yield return value;
                    }
        }
    }

    // Every method a call may run: the one named, and for a virtual one or an interface's
    // each of the script's that stands in its place.
    IEnumerable<IMethodSymbol> Runs(IMethodSymbol method)
    {
        yield return method.OriginalDefinition;
        if (!(method.IsVirtual || method.IsAbstract || method.IsOverride || method.ContainingType.TypeKind == TypeKind.Interface)) yield break;
        foreach (INamedTypeSymbol type in Classes())
            foreach (IMethodSymbol other in type.GetMembers().OfType<IMethodSymbol>())
                if (other.Name == method.Name || other.ExplicitInterfaceImplementations.Any(e => e.Name == method.Name)) yield return other;
    }

    Reach Reached(INamedTypeSymbol type)
    {
        var reach = new Reach();
        var seen = new HashSet<ISymbol>(SymbolEqualityComparer.Default);
        var next = new Queue<IOperation>();
        void Follow(ISymbol? symbol)
        {
            if (symbol == null || !seen.Add(symbol)) return;
            // What the engine wrote for the script is the engine's own.
            if (Owned.PartlyEngines(symbol)) return;
            foreach (IOperation body in Bodies(symbol)) next.Enqueue(body);
        }
        foreach (SyntaxReference reference in Owned.Declared(type))
        {
            SemanticModel at = reference.SyntaxTree == model.SyntaxTree ? model : Owned.Model(model.Compilation, reference.SyntaxTree);
            foreach (MemberDeclarationSyntax member in ((TypeDeclarationSyntax)reference.GetSyntax()).Members)
                switch (member)
                {
                    case FieldDeclarationSyntax field when field.Modifiers.Any(m => m.Text == "static"):
                        foreach (VariableDeclaratorSyntax one in field.Declaration.Variables)
                            if (one.Initializer != null && at.GetOperation(one.Initializer) is IOperation value) next.Enqueue(value);
                        break;
                    case ConstructorDeclarationSyntax made when made.Modifiers.Any(m => m.Text == "static"):
                        if (at.GetOperation(made) is IOperation body) next.Enqueue(body);
                        break;
                }
        }
        while (next.Count > 0)
            foreach (IOperation op in next.Dequeue().DescendantsAndSelf())
                switch (op)
                {
                    case IFieldReferenceOperation { Field: var field } when IsKept(field):
                        (Stored(op) ? reach.Wrote : op.Parent is IPropertyReferenceOperation { Property.Name: "Length", Instance: var of } && of == op && field.Type is IArrayTypeSymbol ? reach.Measured : reach.Read).Add(field);
                        break;
                    case IInvocationOperation call:
                        if (IsLibrary(call.TargetMethod)) reach.Asks ??= call;
                        foreach (IMethodSymbol run in Runs(call.TargetMethod))
                        {
                            if (run.IsStatic && !SymbolEqualityComparer.Default.Equals(run.ContainingType, type)) reach.Calls.Add(run.ContainingType);
                            Follow(run);
                        }
                        break;
                    // An operator and a conversion of the script's own are calls too.
                    case IBinaryOperation { OperatorMethod: IMethodSymbol with }:
                        Follow(with.OriginalDefinition);
                        break;
                    case IUnaryOperation { OperatorMethod: IMethodSymbol with }:
                        Follow(with.OriginalDefinition);
                        break;
                    case IConversionOperation { OperatorMethod: IMethodSymbol with }:
                        Follow(with.OriginalDefinition);
                        break;
                    case ICompoundAssignmentOperation { OperatorMethod: IMethodSymbol with }:
                        Follow(with.OriginalDefinition);
                        break;
                    case IIncrementOrDecrementOperation { OperatorMethod: IMethodSymbol with }:
                        Follow(with.OriginalDefinition);
                        break;
                    case IObjectCreationOperation { Constructor: IMethodSymbol constructor }:
                        Follow(constructor.OriginalDefinition);
                        break;
                    case IPropertyReferenceOperation { Property: var property }:
                        Follow(property.OriginalDefinition.GetMethod);
                        Follow(property.OriginalDefinition.SetMethod);
                        break;
                }
        return reach;
    }

    // A `static readonly` number given a constant is that constant wherever it is read
    // (`Fixed`), which is what .NET reads too, except in what the class gives a static field
    // declared before it: C# gives them their values in the order written, so that one is
    // worked out while the later field is still 0. The first such field a class's own
    // static fields read too early, through whatever their values reach; none when there is none.
    IFieldSymbol? Early(INamedTypeSymbol type)
    {
        foreach (SyntaxReference reference in Owned.Declared(type))
        {
            SemanticModel at = reference.SyntaxTree == model.SyntaxTree ? model : Owned.Model(model.Compilation, reference.SyntaxTree);
            foreach (FieldDeclarationSyntax field in ((TypeDeclarationSyntax)reference.GetSyntax()).Members.OfType<FieldDeclarationSyntax>().Where(f => f.Modifiers.Any(m => m.Text == "static")))
                foreach (VariableDeclaratorSyntax one in field.Declaration.Variables)
                {
                    if (one.Initializer == null || at.GetOperation(one.Initializer) is not IOperation value) continue;
                    var seen = new HashSet<ISymbol>(SymbolEqualityComparer.Default);
                    var next = new Queue<IOperation>();
                    next.Enqueue(value);
                    void Follow(ISymbol? symbol)
                    {
                        if (symbol == null || !seen.Add(symbol) || Owned.PartlyEngines(symbol)) return;
                        foreach (IOperation body in Bodies(symbol)) next.Enqueue(body);
                    }
                    while (next.Count > 0)
                        foreach (IOperation op in next.Dequeue().DescendantsAndSelf())
                            switch (op)
                            {
                                case IFieldReferenceOperation { Field: var read } when read.IsStatic && SymbolEqualityComparer.Default.Equals(read.ContainingType, type) && Fixed(read) != null
                                    && (read.Locations[0].SourceTree != one.SyntaxTree || read.Locations[0].SourceSpan.Start > one.SpanStart):
                                    return read;
                                case IInvocationOperation call:
                                    foreach (IMethodSymbol run in Runs(call.TargetMethod)) Follow(run);
                                    break;
                                case IObjectCreationOperation { Constructor: IMethodSymbol constructor }:
                                    Follow(constructor.OriginalDefinition);
                                    break;
                                case IPropertyReferenceOperation { Property: var property }:
                                    Follow(property.OriginalDefinition.GetMethod);
                                    break;
                                case IBinaryOperation { OperatorMethod: IMethodSymbol with }:
                                    Follow(with.OriginalDefinition);
                                    break;
                                case IConversionOperation { OperatorMethod: IMethodSymbol with }:
                                    Follow(with.OriginalDefinition);
                                    break;
                            }
                }
        }
        return null;
    }

    // Where a class is declared among the script's: its file's place, then its own in the file.
    (int File, int At) Stands(INamedTypeSymbol type)
    {
        SyntaxReference? first = Owned.Declared(type).FirstOrDefault();
        int file = first == null ? int.MaxValue : model.Compilation.SyntaxTrees.ToList().IndexOf(first.SyntaxTree);
        return (file, first?.Span.Start ?? 0);
    }

    // The classes whose static fields the trees have, in the order declared, and in the
    // order the module begins them: found by `Begun`, written by `Statics`.
    List<INamedTypeSymbol> declaring = new List<INamedTypeSymbol>(), beginning = new List<INamedTypeSymbol>();

    // After the last file, before it is settled which methods compiled: what a class's
    // beginning may not do, and the order the classes begin in. A beginning refused here is
    // one no method that uses the class's static fields compiles past (`Settle`).
    void Begun()
    {
        if (keeping.Count == 0) return;
        var classes = declaring = keeping.OrderBy(Stands).ToList();
        var reached = new Dictionary<INamedTypeSymbol, Reach>(SymbolEqualityComparer.Default);
        var needs = new Dictionary<INamedTypeSymbol, List<INamedTypeSymbol>>(SymbolEqualityComparer.Default);
        foreach (INamedTypeSymbol type in classes)
        {
            needs[type] = new List<INamedTypeSymbol>();
            if (!beginnings.TryGetValue(type, out Verdict? beginning)) continue;
            Reach reach = reached[type] = Reached(type);
            current = beginning;
            Location where = (Starter(type)!.IsImplicitlyDeclared ? type : (ISymbol)Starter(type)!).Locations[0];
            if (Early(type) is IFieldSymbol early)
                Refuse(where, $"`{type.Name}` reads `{early.Name}` as it begins, before `{early.Name}` is given its value (C# gives a class's static fields their values in the order written, so .NET reads 0 there, and Fusion has a `static readonly` number given a constant as that constant everywhere: declare `{early.Name}` first, or make it `const`): {NotFusion}");
            if (reach.Asks != null)
                Refuse(where, $"`{type.Name}` asks the engine as it begins (`{First(reach.Asks.Syntax)}`), and what a class gives its static fields is worked out before the first step, when there is no world to ask (ask in the first step): {NotFusion}");
            if (reach.Wrote.FirstOrDefault(f => !SymbolEqualityComparer.Default.Equals(f.ContainingType, type)) is IFieldSymbol others)
                Refuse(where, $"`{type.Name}` writes `{others.ContainingType.Name}.{others.Name}`, another class's static field, as it begins (which of the two classes begins first would show): {NotFusion}");
            // How long another class's array is may be read: the class begins first (below),
            // no beginning of a third class may write its field, and no step has run, so it
            // is the array its own beginning made, as under .NET, where reading it begins it.
            foreach (IFieldSymbol read in reach.Read.Concat(reach.Wrote).Concat(reach.Measured.Except(reach.Read, SymbolEqualityComparer.Default)).Where(f => !SymbolEqualityComparer.Default.Equals(f.ContainingType, type)))
            {
                if (Holds(read.Type) && (reach.Read.Contains(read) || reach.Wrote.Contains(read)))
                    Refuse(where, $"`{type.Name}` reads `{read.ContainingType.Name}.{read.Name}`, what another class's static field holds, as it begins (which of the two classes begins first would show; a number or a struct of numbers may be read): {NotFusion}");
                if (!needs[type].Contains(read.ContainingType, SymbolEqualityComparer.Default)) needs[type].Add(read.ContainingType);
            }
            // A class whose method the beginning calls has begun by then, under .NET: it
            // begins first here, and two that so need each other are refused below.
            foreach (INamedTypeSymbol called in reach.Calls.Where(called => keeping.Contains(called, SymbolEqualityComparer.Default)))
                if (!needs[type].Contains(called, SymbolEqualityComparer.Default)) needs[type].Add(called);
            current = null;
        }
        // A class begins after every class whose static fields its beginning reads.
        var order = beginning;
        var state = new Dictionary<INamedTypeSymbol, int>(SymbolEqualityComparer.Default);
        void Visit(INamedTypeSymbol type, INamedTypeSymbol? from)
        {
            state.TryGetValue(type, out int at);
            if (at == 2) return;
            if (at == 1)
            {
                current = from != null && beginnings.TryGetValue(from, out Verdict? one) ? one : null;
                Refuse((from ?? type).Locations[0], $"`{from?.Name}` and `{type.Name}` read each other's static fields as they begin (neither can begin first): {NotFusion}");
                current = null;
                return;
            }
            state[type] = 1;
            if (needs.TryGetValue(type, out var before))
                foreach (INamedTypeSymbol other in before.OrderBy(Stands)) Visit(other, type);
            state[type] = 2;
            order.Add(type);
        }
        foreach (INamedTypeSymbol type in classes) Visit(type, null);
    }

    // Last: the static fields the trees have, each declared, and the classes' beginnings in
    // the order the module runs them.
    void Statics()
    {
        // When every method is tried, a class whose beginning did not compile has no trees:
        // for what it has outside Fusion itself, or for a method it calls that did not.
        bool Has(INamedTypeSymbol type) => !beginnings.TryGetValue(type, out Verdict? begins) || (begins.Compiled && begins.Refusals.Count == 0);
        var declared = new List<ITypeSymbol>();
        // The world keeps the static fields of a class marked `[FusionCompile]`, under .NET as
        // here (`Fusion.Kept.cs`), and puts them back with the game; those of a class not
        // marked are the module's `own`, as .NET's are its own, left as they are by a put back.
        foreach (INamedTypeSymbol type in declaring.Where(Has))
            foreach (IFieldSymbol field in type.GetMembers().OfType<IFieldSymbol>().Where(IsKept))
                if (Unkept(field.Type) == null && Value(field.Type) is string kind)
                {
                    Line($"(static {StaticName(field)} {kind}{(IsFusion(type) ? "" : " own")})");
                    declared.Add(field.Type);
                }
        foreach (INamedTypeSymbol kind in KeptKinds(declared)) Line($"(kind {Spelled(kind)} {Number(Id(kind))})");
        foreach (INamedTypeSymbol type in beginning.Where(Has))
            if (beginnings.TryGetValue(type, out Verdict? begins)) Line($"(init {begins.Function})");
    }
}
