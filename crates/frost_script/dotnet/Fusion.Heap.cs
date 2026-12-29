// Fusion, what a step makes: arrays, `Span<T>` and `stackalloc`, `List<T>`, the script's
// classes, and structs whose methods change them. Everything a step makes comes from the
// step's arena, which the next step starts empty (`fusion/emit/heap.rs` lays it out), so
// nothing made in a step may outlive it. The walk says so of each method here, and the
// engine holds it again over the trees (`fusion/escape.rs`):
//
// - nothing made in a step is kept in the `[State]` struct, a static field or a column;
// - no step, and no method called from outside, takes or gives one;
// - a delegate holds one (what its lambda captured), and is held as an object is;
// - no address becomes a number: two objects are never compared for being the same one.
//
// In the trees, an array of T is `T[]`, a span `T[:]`, a list `T[+]`, a `ref` local `T&`,
// and a class is named as a struct is, declared `(class NAME (FIELD TYPE) ...)`.
// `List<T>`, `Span<T>` and arrays are written once for each type they are of: the trees
// carry the type, and the engine lays each out (one copy per type used). The script's own
// generic methods and types are made once for each list of types too, by the walk
// (`Fusion.Generic.cs`). See `Fusion.Walk.cs`.
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    // A class of the script whose objects a step can make: not static, not a record, with no
    // class above it but `object` or another such class. It may be abstract and have virtual
    // methods: which one a call runs is chosen as `Fusion.Virtual.cs` says. One with type
    // parameters is a class once each is bound (`Fusion.Generic.cs`), and is the plain kind:
    // the classes a value can be are numbered from the script's declarations, where an
    // instance of a generic is not, so it has no class above or below it, nothing virtual
    // and none of the script's interfaces.
    static bool IsObject(ITypeSymbol? type) => Bind(type) is INamedTypeSymbol { TypeKind: TypeKind.Class, IsStatic: false, IsRecord: false } named
        && !Open(named) && Owned.Sourced(named)
        && (named.BaseType?.SpecialType == SpecialType.System_Object || (!Generic(named) && !Generic(named.BaseType) && IsObject(named.BaseType)))
        && !(Generic(named) && !Plain(named)) && !IsColumns(type)
        && (Owned.GamesOrDotnets(named) || IsFusedDictionary(named) || IsFusedTable(named) || IsFusedSorted(named) || IsFusedGrid(named));

    // A class every call of which is to one method: not abstract, nothing virtual, none of
    // the script's interfaces.
    static bool Plain(INamedTypeSymbol type) => !type.IsAbstract && !type.GetMembers().Any(m => m.IsVirtual || m.IsAbstract || m.IsOverride) && !type.AllInterfaces.Any(IsFace);

    // Which of the system's three a generic type is: `List`, `Span` (and `ReadOnlySpan`), or none.
    // A `Stack` is a list, used from its end (`Fusion.Stack.cs`).
    static string? Collection(ITypeSymbol? type) => (Bind(type) as INamedTypeSymbol)?.ConstructedFrom.ToDisplayString() switch
    {
        "System.Collections.Generic.List<T>" or "System.Collections.Generic.Stack<T>" => "List",
        "System.Span<T>" or "System.ReadOnlySpan<T>" => "Span",
        _ => null,
    };

    // What an array, a span or a list is of.
    static ITypeSymbol? ElementOf(ITypeSymbol? type) => Bind(type) switch
    {
        IArrayTypeSymbol array => Bind(array.ElementType),
        INamedTypeSymbol named when Collection(named) != null => Bind(named.TypeArguments[0]),
        _ => null,
    };

    // Whether a value of this type is an address into the step's arena.
    static bool InArena(ITypeSymbol? type) => Bind(type) is IArrayTypeSymbol || IsFrame(type) || Collection(type) != null || IsObject(type) || IsFace(type) || IsRandom(type) || IsText(type);

    // `System.Random`, made with a seed: .NET's own numbers for that seed, worked out the
    // way .NET works them out (`dotnet-random/random.ir`, which the engine adds to a module
    // that calls it), so a game is the same game under both.
    static bool IsRandom(ITypeSymbol? type) => Bind(type)?.ToDisplayString() == "System.Random";

    // Whether a value of this type is, or holds, one: a struct or a tuple with one in it.
    bool Holds(ITypeSymbol? type, int depth = 0) => type != null && depth < 8
        && (InArena(type) || IsDelegate(type) || ((IsValue(type) || Bind(type) is INamedTypeSymbol { IsTupleType: true } || Nullable(type)) && Parts(type).Any(p => Holds(p.Type, depth + 1))));

    // The trees' type of an array, a span, a list or an object; none for any other.
    string? Arena(ITypeSymbol? type)
    {
        type = Bind(type);
        if (IsRandom(type)) return "frost.Random";
        if (IsText(type)) return "str";
        if (type is IArrayTypeSymbol { Rank: 1 } array) return Value(array.ElementType) is string of ? of + "[]" : null;
        if (Collection(type) is string kind && type is INamedTypeSymbol { TypeArguments: { Length: 1 } arguments } && !(arguments[0].IsRefLikeType))
            return Value(arguments[0]) is string of ? of + (kind == "List" ? "[+]" : "[:]") : null;
        // A coroutine, as `IEnumerator`: an object of one of the classes the walk writes for
        // the script's coroutines (`Fusion.Coroutines.cs`).
        if (IsFrame(type)) return Routine;
        if (IsFace(type))
        {
            Uses((INamedTypeSymbol)type!);
            return Named(type!);
        }
        if (!IsObject(type) || (auto && !Sound(type!))) return null;
        Uses((INamedTypeSymbol)type!);
        return Spelled(type!);
    }

    // A field's name in the trees: an automatic property's field is named as the property.
    static string FieldName(IFieldSymbol field) => field.AssociatedSymbol?.Name ?? field.Name;

    // Whether a property is one with a field of its own and nothing written for it.
    static bool Automatic(IPropertySymbol property) => property.ContainingType.GetMembers().OfType<IFieldSymbol>()
        .Any(f => SymbolEqualityComparer.Default.Equals(f.AssociatedSymbol, property));

    // Whether this is a place in the step's arena: an element, an object's field, or a field
    // of a struct that is in one. A `ref` may only point there.
    bool InArenaPlace(IOperation op) => op switch
    {
        IArrayElementReferenceOperation element => element.Indices.Length == 1 || Standing(element),
        IPropertyReferenceOperation { Property: { IsIndexer: true } } indexer => Collection(indexer.Instance?.Type) == "Span" && !IsColumn(indexer.Instance),
        // A field of what the script keeps, lent to the step: it is where it is while the step runs.
        IFieldReferenceOperation { Instance: IParameterReferenceOperation { Parameter: { RefKind: RefKind.Ref } lent } } when IsState(lent.Type) => true,
        IFieldReferenceOperation { Instance: IOperation holder } => IsObject(holder.Type) || (IsValue(holder.Type) && InArenaPlace(holder)),
        IPropertyReferenceOperation { Instance: IOperation holder, Property: { IsIndexer: false } property } => Automatic(property) && (IsObject(holder.Type) || (IsValue(holder.Type) && InArenaPlace(holder))),
        ILocalReferenceOperation { Local: { RefKind: not RefKind.None } } => true,
        IInvocationOperation { TargetMethod: var giver } => Addressed(giver),
        _ => false,
    };

    // A part's column (`body.X`): a span the engine lends, which is not the arena's.
    static bool IsColumn(IOperation? op) => op is IFieldReferenceOperation { Instance: IOperation owner } && IsColumns(owner.Type);

    // An element or an object's field that is read and written (`+=`, `++`): its array,
    // list or object and its index are set aside first unless they are names, as C# works
    // them out once.
    string? Aside(IOperation op)
    {
        switch (op)
        {
            case IArrayElementReferenceOperation element when element.Indices.Length == 1:
                return $"(index {Once(element.ArrayReference)} {Once(element.Indices[0])})";
            case IArrayElementReferenceOperation { Indices.Length: 2 } grid when IsGrid(grid.ArrayReference.Type):
                return GridPlace(grid);
            case IPropertyReferenceOperation { Property: { IsIndexer: true }, Instance: IOperation of, Arguments: { Length: 1 } given } when Collection(of.Type) != null && !IsColumn(of):
                return $"(index {Once(of)} {Once(given[0].Value)})";
            case IFieldReferenceOperation { Instance: IOperation holder, Field: var field } when IsObject(holder.Type):
                return $"(field {Once(holder)} {FieldName(field)})";
            case IPropertyReferenceOperation { Instance: IOperation holder, Property: { IsIndexer: false } property } when IsObject(holder.Type) && Automatic(property):
                return $"(field {Once(holder)} {property.Name})";
            // A field of a struct that is itself such a place (`pts[F()].X`), where finding the
            // struct works something out or reads a name that may be written first: found once.
            case IFieldReferenceOperation { Instance: IOperation within, Field: var part } when IsValue(within.Type) && (!Idle(within) || Stirring(within)) && Aside(within) is string found:
                return $"(field {found} {FieldName(part)})";
            default:
                return null;
        }
    }

    // A name is read where it stands, unless what is worked out between finding the place
    // and writing it may give the name another value (`a[i] = (i = 1)`): then it is set aside.
    string Once(IOperation op)
    {
        if ((op is ILocalReferenceOperation or IParameterReferenceOperation && !Stirred(op)) || op is IInstanceReferenceOperation || op.ConstantValue.HasValue) return Expression(op);
        string aside = Temp("once");
        Hold($"(let {line} {aside} {Value(op.Type) ?? Refuse(op, $"a value of type `{op.Type?.ToDisplayString()}`")} {Expression(op)})");
        return $"(local {aside})";
    }

    // Where what a place is found by is set aside: before the statement, or, for a place
    // read and written inside an expression (`k > 5 && a[F()]++ > 0`), at its own turn in
    // that expression (`Held`), so that nothing of it runs before what comes first or when
    // a `&&` or a `?:` does not reach it.
    List<string>? held;
    void Hold(string let)
    {
        if (held != null) held.Add(let);
        else Line(let);
    }

    // What is worked out inside an expression with the lets it sets aside, each a word of
    // the `seq` it is put in, before the rest of it.
    (string Lets, T Made) Holding<T>(System.Func<T> make)
    {
        List<string>? was = held;
        held = new List<string>();
        try
        {
            T made = make();
            return (string.Concat(held.Select(let => let + " ")), made);
        }
        finally { held = was; }
    }

    // What the walk says when something made in a step would outlive it.
    /// A list a `[State]` struct may keep: of `bool`, `int`, `uint`, `float` or `double`, as under .NET.
    static bool KeptList(ITypeSymbol type) => type is INamedTypeSymbol { Name: "List", TypeArguments.Length: 1 } list
        && list.ContainingNamespace?.ToDisplayString() == "System.Collections.Generic"
        && list.TypeArguments[0].SpecialType is SpecialType.System_Boolean or SpecialType.System_Int32 or SpecialType.System_UInt32 or SpecialType.System_Single or SpecialType.System_Double;

    static string Outlives(string what) => $"{what}, which lives in the step's arena and is gone when the step ends";

    // Whether a struct's method changes the struct: it writes `this` or one of its fields, or
    // calls one that does. A constructor of a struct always does. It is then given the
    // struct's value and gives back its new value beside what it returns, which the caller
    // writes back where the struct is.
    readonly Dictionary<IMethodSymbol, bool> changes = new Dictionary<IMethodSymbol, bool>(SymbolEqualityComparer.Default);
    bool Changes(IMethodSymbol? method)
    {
        if (method == null || method.IsStatic || Nested(method) || method.ContainingType.TypeKind != TypeKind.Struct || !IsValue(method.ContainingType)) return false;
        if (method.MethodKind == MethodKind.Constructor) return true;
        if (method.IsReadOnly || method.ContainingType.IsReadOnly) return false;
        if (changes.TryGetValue(method, out bool known)) return known;
        changes[method] = false;
        SyntaxNode? syntax = Owned.Declared(method).FirstOrDefault()?.GetSyntax();
        IOperation? body = syntax == null ? null : (syntax.SyntaxTree == model.SyntaxTree ? model : Owned.Model(model.Compilation, syntax.SyntaxTree)).GetOperation(syntax);
        bool found = body?.Descendants().Any(op => op switch
        {
            IAssignmentOperation assignment => Alters(assignment.Target),
            IIncrementOrDecrementOperation step => Alters(step.Target),
            IInvocationOperation { Instance: IInstanceReferenceOperation } call => Changes(call.TargetMethod),
            _ => false,
        }) ?? false;
        return changes[method] = found;
    }

    // Whether writing `to` changes the struct whose method this is: a place in it, or a
    // property of such a place whose `set` is code that changes what it is on.
    bool Alters(IOperation to) => to is IPropertyReferenceOperation { Property: { IsIndexer: false, SetMethod: IMethodSymbol setter } property, Instance: IOperation on } && Ours(setter) && !Automatic(property)
        ? Rooted(on) && Changes(setter.OriginalDefinition) : Rooted(to);

    // Whether a place is `this`, or a field of it, however deep.
    static bool Rooted(IOperation? op)
    {
        for (IOperation? root = op; root != null; root = (root as IMemberReferenceOperation)?.Instance)
            if (root is IInstanceReferenceOperation) return true;
        return false;
    }

    // Where a struct whose method changes it is, to write it back: none when C# works on a
    // copy (what a method or a property gives, a `readonly` field), and the place's address
    // first when it is in the arena, so that what finds it is worked out once.
    (string Self, string? Back) Receiver(IOperation instance, List<string> before)
    {
        bool copy = instance switch
        {
            IFieldReferenceOperation { Field: { IsReadOnly: true } } => true,
            IParameterReferenceOperation { Parameter: { RefKind: RefKind.In } } => true,
            IPropertyReferenceOperation { Property: var property } => !property.IsIndexer ? !Automatic(property) : Collection(((IPropertyReferenceOperation)instance).Instance?.Type) != "Span",
            ILocalReferenceOperation or IParameterReferenceOperation or IFieldReferenceOperation or IArrayElementReferenceOperation or IInstanceReferenceOperation => false,
            _ => true,
        };
        if (copy) return (Expression(instance), null);
        if (InArenaPlace(instance) && instance is not ILocalReferenceOperation)
        {
            string where = Temp("self");
            before.Add($"(let {line} {where} {Value(instance.Type)}& (ref {Expression(instance)}))");
            return ($"(local {where})", $"(local {where})");
        }
        string place = Place(instance, false);
        return (place, place);
    }

    // The fields given values where they are declared, as `(set ...)` of them in `self`: what a
    // constructor does first.
    // Those of a generic's instance are written with its types bound (`Fusion.Generic.cs`).
    List<string> Initializers(ITypeSymbol type, string self)
    {
        var outer = binding;
        // Named inside another instance (`new Shelf<T>()` in `Rack<int>`), its types are that one's.
        type = Bind(type)!;
        if (Generic(type)) binding = BoundTypes(type);
        try { return Initialized(type, self).ToList(); }
        finally { binding = outer; }
    }

    IEnumerable<string> Initialized(ITypeSymbol type, string self)
    {
        foreach (SyntaxReference reference in Owned.Declared(type.OriginalDefinition))
            foreach (MemberDeclarationSyntax member in ((TypeDeclarationSyntax)reference.GetSyntax()).Members)
            // Each field of one declaration (`int X = 7, Y = 8;`), in the order written.
            foreach ((SyntaxNode Where, EqualsValueClauseSyntax Value, string Name) one in member switch
            {
                FieldDeclarationSyntax field when !field.Modifiers.Any(m => m.Text is "static" or "const")
                    => field.Declaration.Variables.Where(v => v.Initializer != null).Select(v => ((SyntaxNode)v, v.Initializer!, v.Identifier.Text)),
                PropertyDeclarationSyntax { Initializer: EqualsValueClauseSyntax propertyValue } property when !property.Modifiers.Any(m => m.Text == "static")
                    => new[] { ((SyntaxNode)property, propertyValue, property.Identifier.Text) },
                _ => Enumerable.Empty<(SyntaxNode, EqualsValueClauseSyntax, string)>(),
            })
            {
                SemanticModel at = one.Where.SyntaxTree == model.SyntaxTree ? model : Owned.Model(model.Compilation, one.Where.SyntaxTree);
                if (at.GetOperation(one.Value) is not ISymbolInitializerOperation { Value: IOperation value }) continue;
                int outer = line;
                line = On(one.Where.GetLocation());
                yield return $"(set {line} (field {self} {one.Name}) {Expression(value)})";
                line = outer;
            }
    }

    // `new C(...)` of one of the script's classes: an object of zeros from the arena, its
    // fields' own values, its constructor, then what the braces after it set.
    string Made(IObjectCreationOperation made, string kind)
    {
        string held = Temp("made");
        string self = $"(local {held})";
        var parts = new List<string> { $"(let {line} {held} {kind} (newobject {kind}))" };
        // Its class's number first: a constructor above may call the class's own override.
        if (Numbered(made.Type)) parts.Add($"(set {line} (field {self} class.id) (i32 {Number(Id((INamedTypeSymbol)made.Type!))}))");
        if (made.Constructor is not { IsImplicitlyDeclared: false } constructor) parts.AddRange(Making((INamedTypeSymbol)made.Type!, self));
        else parts.Add($"(do {line} {Call(made, constructor, null, made.Arguments, self)})");
        foreach (IOperation each in made.Initializer?.Initializers ?? ImmutableArray<IOperation>.Empty)
        {
            if (each is ISimpleAssignmentOperation { Target: IPropertyReferenceOperation { Property: var virtually } } && Overridable(virtually) && virtually.SetMethod != null)
                return Refuse(each, "writing a virtual property (which property runs is chosen while the step runs)");
            if (each is ISimpleAssignmentOperation { Target: IMemberReferenceOperation { Instance: IInstanceReferenceOperation } member } assignment && member is IFieldReferenceOperation or IPropertyReferenceOperation)
                parts.Add($"(set {line} (field {self} {(member is IFieldReferenceOperation field ? FieldName(field.Field) : ((IPropertyReferenceOperation)member).Property.Name)}) {Expression(assignment.Value)})");
            else return Refuse(each, "this way of filling an object");
        }
        return $"(seq {kind} ({string.Join(" ", parts)}) {self})";
    }

    // `new T[n]` and `new T[] { a, b }`: zeros from the arena, then the values in order.
    string NewArray(IArrayCreationOperation made)
    {
        if (made.DimensionSizes.Length != 1 || Arena(made.Type) is not string kind) return Refuse(made, "an array of more than one dimension, or of this type");
        string element = kind.Substring(0, kind.Length - 2);
        string length = Expression(made.DimensionSizes[0]);
        if (made.Initializer == null) return $"(newarray {element} {length})";
        string held = Temp("array");
        var parts = new List<string> { $"(let {line} {held} {kind} (newarray {element} {length}))" };
        for (int at = 0; at < made.Initializer.ElementValues.Length; at++)
            parts.Add($"(set {line} (index (local {held}) (i32 {at})) {Expression(made.Initializer.ElementValues[at])})");
        return $"(seq {kind} ({string.Join(" ", parts)}) (local {held}))";
    }

    // `stackalloc T[n]` and `stackalloc T[] { a, b }`, which C# gives no operation of its own.
    string? Stackalloc(IOperation op)
    {
        if (op.Kind != OperationKind.None || op.Syntax is not (StackAllocArrayCreationExpressionSyntax or ImplicitStackAllocArrayCreationExpressionSyntax)) return null;
        if (ElementOf(op.Type) is not ITypeSymbol of || Value(of) is not string element) return Refuse(op, "`stackalloc` of this type");
        var given = op.ChildOperations.ToList();
        InitializerExpressionSyntax? values = (op.Syntax as StackAllocArrayCreationExpressionSyntax)?.Initializer ?? (op.Syntax as ImplicitStackAllocArrayCreationExpressionSyntax)?.Initializer;
        if (values == null) return given.Count == 1 ? $"(stackalloc {element} {Expression(given[0])})" : Refuse(op, "this `stackalloc`");
        // With values: the first is their count, then each in order.
        string held = Temp("span");
        var parts = new List<string> { $"(let {line} {held} {element}[:] (stackalloc {element} (i32 {values.Expressions.Count})))" };
        for (int at = 0; at < values.Expressions.Count; at++)
            parts.Add($"(set {line} (index (local {held}) (i32 {at})) {Expression(given[given.Count - values.Expressions.Count + at])})");
        return $"(seq {element}[:] ({string.Join(" ", parts)}) (local {held}))";
    }

    // The value of an argument, under the conversion C# writes to `Array` or `IEnumerable`.
    static IOperation Bare(IOperation op) => op is IArgumentOperation argument ? Bare(argument.Value)
        : op is IConversionOperation { OperatorMethod: null, IsImplicit: true } conversion && conversion.Operand.Type is IArrayTypeSymbol ? conversion.Operand : op;

    // Expressions of arrays, spans, lists and objects; none for anything else.
    string? Heap(IOperation op)
    {
        switch (op)
        {
            case IArrayCreationOperation made:
                return NewArray(made);
            case IObjectCreationOperation made when IsObject(made.Type) && Arena(made.Type) is string kind:
                return Made(made, kind);
            case IObjectCreationOperation made when IsRandom(made.Type) && Arena(made.Type) != null:
                return made.Arguments.Length == 1 && Number(made.Arguments[0].Value.Type) == "i32" && made.Initializer == null
                    ? $"(call frost.random.new {Expression(made.Arguments[0].Value)})"
                    : Refuse(op, "a `Random` with no seed (it would be another game each time it is played)");
            case IObjectCreationOperation made when IsBuilder(made.Type) && Arena(made.Type) != null:
                return BuilderMade(made);
            // `new List<T>()`, `new List<T>(capacity)`, and `{ a, b }` after either.
            case IObjectCreationOperation made when Collection(made.Type) == "List" && Arena(made.Type) is string kind:
                // `new List<T>(other)` of a list or an array of its own type: a list of as
                // many, then each item added in order; .NET throws for one that is null.
                if (made.Arguments.Length == 1 && made.Initializer == null && (made.Arguments[0].Value is IConversionOperation { OperatorMethod: null, IsImplicit: true } widened ? widened.Operand : made.Arguments[0].Value) is IOperation from
                    && !IsStack(from.Type) && ((Collection(from.Type) == "List" && SymbolEqualityComparer.Default.Equals(ElementOf(from.Type), ElementOf(made.Type))) || (from.Type is IArrayTypeSymbol { Rank: 1 } array && SymbolEqualityComparer.Default.Equals(Bind(array.ElementType), ElementOf(made.Type))))
                    && Arena(from.Type) is string source && Lib("FusedList", ElementOf(made.Type)!) is INamedTypeSymbol fused)
                {
                    return Copied(from, source, kind, fused);
                }
                if (made.Arguments.Length > 1 || made.Arguments.Any(a => Number(a.Value.Type) != "i32")) return Refuse(op, "this way of making a `List`");
                string list = $"(newlist {kind.Substring(0, kind.Length - 3)} {(made.Arguments.Length == 0 ? "(i32 0)" : Expression(made.Arguments[0].Value))})";
                if (made.Initializer == null || made.Initializer.Initializers.Length == 0) return list;
                string filled = Temp("list");
                var adds = new List<string> { $"(let {line} {filled} {kind} {list})" };
                foreach (IOperation each in made.Initializer.Initializers)
                {
                    if (each is not IInvocationOperation { TargetMethod: { Name: "Add" }, Arguments: { Length: 1 } add }) return Refuse(each, "this way of filling a `List`");
                    adds.Add($"(do {line} (list.add (local {filled}) {Expression(add[0].Value)}))");
                }
                return $"(seq {kind} ({string.Join(" ", adds)}) (local {filled}))";
            case IObjectCreationOperation made when Collection(made.Type) == "Span" && Arena(made.Type) != null && made.Arguments.Length is 1 or 3 && Bare(made.Arguments[0]).Type is IArrayTypeSymbol:
                string spanned = $"(span {Expression(Bare(made.Arguments[0]))})";
                return made.Arguments.Length == 1 ? spanned : $"(slice {spanned} {Expression(made.Arguments[1].Value)} {Expression(made.Arguments[2].Value)})";
            case IArrayElementReferenceOperation element when element.Indices.Length == 1 && Number(element.Indices[0].Type) == "i32":
                return $"(index {Expression(element.ArrayReference)} {Expression(element.Indices[0])})";
            case IPropertyReferenceOperation { Property: { IsIndexer: true }, Arguments: { Length: 1 } given, Instance: IOperation of } when (Collection(of.Type) != null || Behind(of.Type) is IArrayTypeSymbol) && Number(given[0].Value.Type) == "i32":
                return $"(index {Expression(of)} {Expression(given[0].Value)})";
            case IPropertyReferenceOperation { Property: { Name: "Length" }, Instance: IOperation of } when of.Type is IArrayTypeSymbol || Collection(of.Type) == "Span":
                return $"(length {Expression(of)})";
            // The `Count` of an array that is every `IReadOnlyList<T>` (`Fusion.ReadOnly.cs`).
            case IPropertyReferenceOperation { Property: { Name: "Count" }, Instance: IOperation of } when Behind(of.Type) is IArrayTypeSymbol:
                return $"(length {Expression(of)})";
            // A list's `Count`, and a builder's `Length`, which is its list's.
            case IPropertyReferenceOperation { Property: { Name: var counted }, Instance: IOperation of } when Collection(of.Type) == "List" && counted == (IsBuilder(of.Type) ? "Length" : "Count"):
                return $"(length {Expression(of)})";
            // An automatic property of an object or a struct is its field.
            case IPropertyReferenceOperation { Property: { IsIndexer: false, IsStatic: false } property, Instance: IOperation holder } when (IsObject(holder.Type) || IsValue(holder.Type)) && Automatic(property):
                return $"(field {Expression(holder)} {property.Name})";
            case IFieldReferenceOperation { Instance: IOperation holder, Field: { IsStatic: false } field } when IsObject(holder.Type):
                return $"(field {Expression(holder)} {FieldName(field)})";
            case IInstanceReferenceOperation self when IsObject(self.Type):
                return "(local this)";
            case IConditionalAccessInstanceOperation when accessed != null:
                return accessed;
            // An array as a span, and nothing as an empty one.
            case IConversionOperation { OperatorMethod: null } asSpan when Collection(asSpan.Type) == "Span" && asSpan.Operand.Type is IArrayTypeSymbol && Arena(asSpan.Type) != null:
                return $"(span {Expression(asSpan.Operand)})";
            case IConversionOperation { OperatorMethod: null } same when Collection(same.Type) == "Span" && Collection(same.Operand.Type) == "Span" && Arena(same.Type) == Arena(same.Operand.Type):
                return Stackalloc(same.Operand) ?? Expression(same.Operand);
            // An array just made, turned into a read-only list that is a `List` everywhere
            // (`Fusion.ReadOnly.cs`): its items in a list, which nothing else can tell from it.
            case IConversionOperation { OperatorMethod: null, Operand: IArrayCreationOperation made } listed when Behind(listed.Type) != null && Collection(listed.Type) == "List"
                && Arena(listed.Type) is string kind && Arena(made.Type) is string items && Lib("FusedList", ElementOf(listed.Type)!) is INamedTypeSymbol library:
                return Copied(made, items, kind, library);
            case IConversionOperation none when InArena(none.Type) && Absent(none.Operand) && Arena(none.Type) is string kind:
                return $"(null {kind})";
            case IConversionOperation { OperatorMethod: null } same when InArena(same.Type) && Arena(same.Type) is string kind && kind == Arena(same.Operand.Type):
                return Expression(same.Operand);
            case IDefaultValueOperation zero when Collection(zero.Type) == "Span" || InArena(zero.Type):
                return Zero(zero.Type!);
            case IInvocationOperation call when Collected(call) is string done:
                return done;
            default:
                return Stackalloc(op) ?? Delegated(op) ?? Classed(op);
        }
    }

    // A list of as many as `from` (a list or an array of its items), then each added in order;
    // .NET throws for one that is null.
    string Copied(IOperation from, string source, string kind, INamedTypeSymbol fused)
    {
        string other = Temp("list"), copy = Temp("list");
        string add = Fn(fused, "AddRange", m => m.Parameters[1].Type is IArrayTypeSymbol == from.Type is IArrayTypeSymbol);
        return $"(seq {kind} ((let {line} {other} {source} {Expression(from)}) {StopIf($"(isnull (local {other}))")} (let {line} {copy} {kind} (newlist {kind.Substring(0, kind.Length - 3)} (length (local {other})))) (do {line} (call {add} (local {copy}) (local {other})))) (local {copy}))";
    }

    // What `accessed?.` stands for while the part after the `?` is written.
    string? accessed;

    // What a list, a span and the system's `Array` do.
    string? Collected(IInvocationOperation call)
    {
        IMethodSymbol method = call.TargetMethod;
        var given = call.Arguments.Select(a => Bare(a)).ToList();
        string Of(IOperation op) => Expression(op);
        if (call.Instance is IOperation list && Collection(list.Type) == "List" && Arena(list.Type) != null)
            return method.Name switch
            {
                "Add" when given.Count == 1 => $"(list.add {Of(list)} {Of(given[0])})",
                "Clear" when given.Count == 0 => $"(list.clear {Of(list)})",
                "RemoveAt" when given.Count == 1 => $"(list.removeat {Of(list)} {Of(given[0])})",
                "IndexOf" or "Contains" when given.Count == 1 && Sought(list, given[0], method.Name == "Contains") is string sought => sought,
                _ => Refuse(call, $"`List.{method.Name}` of these ({HasList}; `IndexOf` and `Contains` are of whole numbers, strings and objects of the script's classes)"),
            };
        if (call.Instance is IOperation dice && IsRandom(dice.Type) && Arena(dice.Type) != null && given.All(g => Number(g.Type) == "i32"))
            return (method.Name, given.Count) switch
            {
                ("Next", 0) => $"(call frost.random.next (nonnull {Of(dice)}))",
                ("Next", 1) => $"(call frost.random.next_max (nonnull {Of(dice)}) {Of(given[0])})",
                ("Next", 2) => $"(call frost.random.next_range (nonnull {Of(dice)}) {Of(given[0])} {Of(given[1])})",
                ("NextDouble", 0) => $"(call frost.random.sample (nonnull {Of(dice)}))",
                _ => Refuse(call, $"`Random.{method.Name}` (Fusion has `Next` and `NextDouble` of a `Random` made with a seed)"),
            };
        if (call.Instance is IOperation span && Collection(span.Type) == "Span" && Arena(span.Type) != null)
            return method.Name switch
            {
                "Slice" when given.Count is 1 or 2 => $"(slice {Of(span)}{string.Concat(given.Select(g => " " + Of(g)))})",
                _ => Refuse(call, $"`Span.{method.Name}` (a span in Fusion has `Slice`, `Length`, its elements and `foreach`)"),
            };
        // `array.AsSpan()`, `array.AsSpan(start)` and `array.AsSpan(start, length)`.
        if (method.Name == "AsSpan" && method.ContainingType.ToDisplayString() == "System.MemoryExtensions" && given.Count is >= 1 and <= 3 && given[0].Type is IArrayTypeSymbol && given.Skip(1).All(g => Number(g.Type) == "i32"))
        {
            string spanned = $"(span {Of(given[0])})";
            return given.Count == 1 ? spanned : $"(slice {spanned}{string.Concat(given.Skip(1).Select(g => " " + Of(g)))})";
        }
        if (method.ContainingType.ToDisplayString() != "System.Array" || !method.IsStatic) return null;
        if (method.Name == "IndexOf" && given.Count == 2 && given[0].Type is IArrayTypeSymbol && Arena(given[0].Type) != null && Sought(given[0], given[1], false) is string index) return index;
        bool same = given.Count > 0 && given[0].Type is IArrayTypeSymbol first && given.Where(g => g.Type is IArrayTypeSymbol).All(g => SymbolEqualityComparer.Default.Equals(g.Type, first)) && Arena(first) != null;
        if (!same) return Refuse(call, $"`Array.{method.Name}` of these ({HasArray})");
        bool whole = given.All(g => g.Type is IArrayTypeSymbol || Number(g.Type) == "i32");
        return (method.Name, given.Count, whole) switch
        {
            ("Copy", 3, true) => $"(array.copy {Of(given[0])} (i32 0) {Of(given[1])} (i32 0) {Of(given[2])})",
            ("Copy", 5, true) => $"(array.copy {Of(given[0])} {Of(given[1])} {Of(given[2])} {Of(given[3])} {Of(given[4])})",
            ("Clear", 3, true) => $"(array.clear {Of(given[0])} {Of(given[1])} {Of(given[2])})",
            ("Clear", 1, true) => ArrayClear(given[0]),
            _ => Refuse(call, $"`Array.{method.Name}` of these ({HasArray})"),
        };
    }

    // `Array.Clear(array)`: the array worked out once.
    string ArrayClear(IOperation array)
    {
        string held = Temp("array");
        return $"(seq () ((let {line} {held} {Arena(array.Type)} {Expression(array)}) (do {line} (array.clear (local {held}) (i32 0) (length (local {held}))))))";
    }

    // `x == null`, `x != null` of an object, an array or a list; two of them compared for
    // being the same one are refused.
    string? Compared(IBinaryOperation test)
    {
        if (test.OperatorMethod != null || test.OperatorKind is not (BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals)) return null;
        // Of two objects, C# compares them as `object`s.
        static IOperation Of(IOperation op) => op is IConversionOperation { OperatorMethod: null, IsImplicit: true } conversion && InArena(conversion.Operand.Type) ? conversion.Operand : op;
        IOperation left = Of(test.LeftOperand), right = Of(test.RightOperand);
        if (!InArena(left.Type) && !InArena(right.Type)) return null;
        IOperation? thing = Absent(right) ? left : Absent(left) ? right : null;
        if (thing == null)
        {
            // Two objects of the script's own classes are the same one when they are at one
            // address: no address becomes a number (`same` gives only the truth), an object
            // is made where it lasts and never copied while a step runs (`lasting.rs`), the
            // collector moves every name for one object together, and what keeps the static
            // fields by value keeps two names for one object as one (`kept.rs`), on both
            // routes. An object of no fields takes no room in the arena, so two of them could
            // be at one address: those are refused.
            if (Own(left.Type) && Own(right.Type))
            {
                string same = $"(same {Expression(left)} {Expression(right)})";
                return test.OperatorKind == BinaryOperatorKind.Equals ? same : $"(not bool {same})";
            }
            return Refuse(test, "comparing two objects for being the same one (where an object is in the step's arena is not a number Fusion gives out)");
        }
        string none = $"(isnull {Expression(thing)})";
        return test.OperatorKind == BinaryOperatorKind.Equals ? none : $"(not bool {none})";
    }

    // An object of a class the script declared (not one of the engine's own, nor a
    // delegate, a string, an array or a list) that always takes room where it is made.
    bool Own(ITypeSymbol? type) => IsObject(type) && Bind(type) is INamedTypeSymbol named
        && Owned.GamesOrDotnets(named)
        && (ObjectFields(named).Count > 0 || Numbered(named));

    // `foreach` over an array, a span or a list.
    // What a `foreach` goes over, as what is in the arena: a list, an array, a span, a string.
    IOperation Over(IOperation collection) => collection is IConversionOperation { OperatorMethod: null, IsImplicit: true } conversion && ElementOf(conversion.Operand.Type) != null ? conversion.Operand : collection;

    // A string is gone over as its characters.
    ITypeSymbol? EachOf(ITypeSymbol? type) => IsText(type) ? model.Compilation.GetSpecialType(SpecialType.System_Char) : ElementOf(type);

    bool Each(IForEachLoopOperation loop)
    {
        if (loop.IsAsynchronous) return false;
        IOperation asked = loop.Collection is IConversionOperation { OperatorMethod: null, IsImplicit: true } given ? given.Operand : loop.Collection;
        if (asked is IInvocationOperation { TargetMethod: { Name: "Concat", ContainingType: var linq } } joined
            && linq.ToDisplayString() == "System.Linq.Enumerable" && joined.Arguments.Length == 2)
            return Joined(loop, joined);
        if (Each(loop, asked)) return true;
        IOperation over = Over(loop.Collection);
        if (EachOf(over.Type) is not ITypeSymbol element || Arena(over.Type) == null || Value(element) is not string) return false;
        if (IsStack(over.Type)) return EachPushed(loop, element, over);
        return Each(loop, element, Expression(over));
    }

    // `foreach (x in a.Concat(b))`: .NET works out `a` and `b` and finds either none before
    // it goes over anything, then goes over all of `a` and then all of `b`, each as its own
    // `foreach` (a list changed while it is gone over is found; `b` is gone over only from
    // where `a` ends). So it is two loops of one body, over the two held. A `break` would
    // have to leave both, and a function inside the body would be written twice: refused.
    bool Joined(IForEachLoopOperation loop, IInvocationOperation joined)
    {
        if (loop.Body.DescendantsAndSelf().Any(op => op is IBranchOperation { BranchKind: BranchKind.Break } leave && SymbolEqualityComparer.Default.Equals(leave.Target, loop.ExitLabel)))
        {
            Refuse(loop, "a `break` out of a `foreach` over `Concat` (it would leave two loops)");
            return true;
        }
        if (loop.Body.DescendantsAndSelf().Any(op => op is IAnonymousFunctionOperation or ILocalFunctionOperation))
        {
            Refuse(loop, "a function inside the body of a `foreach` over `Concat`");
            return true;
        }
        var held = new List<string>();
        ITypeSymbol? element = null;
        foreach (IArgumentOperation part in joined.Arguments)
        {
            IOperation over = Over(part.Value);
            if (EachOf(over.Type) is not ITypeSymbol one || Arena(over.Type) is not string kind || Value(one) is not string || IsStack(over.Type))
            {
                Refuse(part, "a `Concat` of what is not a list, an array or a string");
                return true;
            }
            element ??= one;
            string name = Temp("joined");
            Line($"(let {line} {name} {kind} {Expression(over)})");
            held.Add(name);
        }
        foreach (string name in held) Line($"(if {line} (isnull (local {name})) ((stop {line})) ())");
        foreach (string name in held) Each(loop, element!, $"(local {name})");
        return true;
    }

    bool Each(IForEachLoopOperation loop, ITypeSymbol element, string over)
    {
        string kind = Value(element)!;
        string name;
        var first = new List<string>();
        switch (loop.LoopControlVariable)
        {
            case IVariableDeclaratorOperation { Symbol: var local } when SymbolEqualityComparer.Default.Equals(Bind(local.Type), element) && local.RefKind == RefKind.None:
                name = local.Name;
                break;
            // `foreach (var (x, y) in pairs)`: each pair taken apart as it comes.
            case IDeclarationExpressionOperation { Expression: ITupleOperation into } when element is INamedTypeSymbol { IsTupleType: true }:
                name = Temp("each");
                for (int at = 0; at < into.Elements.Length; at++)
                {
                    if (into.Elements[at] is IDiscardOperation) continue;
                    if (into.Elements[at] is not ILocalReferenceOperation part || Value(part.Type) is not string partKind) { Refuse(loop, "taking apart what a `foreach` goes over this way"); return true; }
                    first.Add($"(let {line} {part.Local.Name} {partKind} (field (local {name}) Item{at + 1}))");
                }
                break;
            default:
                Refuse(loop, "a `foreach` whose name is not of the elements' own type");
                return true;
        }
        Line($"(each {line} {name} {kind} {over}");
        depth++;
        foreach (string one in first) Line(one);
        depth--;
        loops++;
        Block(loop.Body);
        loops--;
        Line(")");
        return true;
    }

    // `thing?.Method(...)` as a statement: nothing when the thing is none.
    bool Accessed(IConditionalAccessOperation access)
    {
        if (!InArena(access.Operation.Type) || Arena(access.Operation.Type) is not string kind || accessed != null) return false;
        string held = Temp("maybe");
        Line($"(let {line} {held} {kind} {Expression(access.Operation)})");
        Line($"(if {line} (not bool (isnull (local {held})))");
        Line(" (");
        accessed = $"(local {held})";
        depth++;
        Effect(access.WhenNotNull);
        depth--;
        accessed = null;
        Line(" )");
        Line(" ())");
        return true;
    }

    // A `ref` local: the address of an element, of an object's field, or of a row of a
    // part's column, whose index is checked as a row is where the `ref` is taken.
    string RefLocal(IVariableDeclarationGroupOperation group, ILocalSymbol local, IOperation? start)
    {
        bool row = start is IPropertyReferenceOperation { Property: { IsIndexer: true }, Instance: IFieldReferenceOperation { Instance: IOperation owner } } && Part(owner) != null;
        if (start is IArrayElementReferenceOperation { Indices.Length: 2 } grid && !Standing(grid))
            return Refuse(group, "a `ref` to an element of an array of two ranks named where it could become another array, or with an index that changes something (name the array in a local first)");
        if (start == null || !(row || InArenaPlace(start)) || Value(local.Type) is not string kind)
            return Refuse(group, "a `ref` local that is not an element, an object's field or a row of a column (only those have a place a `ref` can point to)");
        return $"(let {line} {local.Name} {kind}& (ref {Expression(start)}))";
    }
}
