// Fusion, a method that gives back a `ref`: `static ref float Wait(ref Tick f, int row, int
// slot)`, which chooses one of a part's columns by a number and gives a row of it.
//
// A `ref` in the trees is a local alone (`fusion/escape.rs`: never what a function gives
// back), so such a method is not compiled as one that gives an address. It is compiled
// when it does nothing but choose: its body is `if`s over its own number parameters and
// `return ref` of a row of a column, the row a number of its parameters too. The place it
// gives is then a function of the numbers it was called with and of nothing else, so
// asking again with the same numbers finds the same place, and the method is two functions
// of the trees: its own name gives the value at the place, and `NAME.put` writes a value
// there. A column does not move or change its length while a step runs, so the place a
// `ref` local was given stays the one found again at each use.
//
// - `Wait(...)` read is the first function.
// - `Wait(...) = x;` finds the place (and stops on the line for a row outside the column,
//   as .NET does before it works `x` out), works `x` out, and writes it.
// - `ref float w = ref Wait(...);` works the numbers out once and keeps them, finds the
//   place (the same stop), and every `w` after is the first function of the kept numbers,
//   every `w = x;` the second.
//
// Anything else such a method does, and any other use of what it gives (`+=`, handed on by
// `ref`), is refused with its reason. See `Fusion.Walk.cs`.
using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    // The method whose second function is being written: the one that writes the place.
    IMethodSymbol? putting;
    // Each `ref` local a method chose the place of: the method's function and what it was given, kept.
    readonly Dictionary<ILocalSymbol, (string Function, string Given)> chosen = new Dictionary<ILocalSymbol, (string, string)>(SymbolEqualityComparer.Default);
    readonly Dictionary<IMethodSymbol, bool> pickers = new Dictionary<IMethodSymbol, bool>(SymbolEqualityComparer.Default);

    const string Picks = "a method that gives back a `ref` and does more than choose a place (Fusion compiles one that is static, takes numbers, columns and bundles, and whose body is only `if`s over its number parameters and `return ref` of a row of a column, the row a number of its parameters: what it gives is then the same place whenever it is asked with the same numbers)";

    // A number worked out of the method's own number parameters and of nothing else.
    static bool Settled(IOperation op) => op.DescendantsAndSelf().All(one => one is ILiteralOperation or IParenthesizedOperation
        || (one is IParameterReferenceOperation { Parameter: { RefKind: RefKind.None } given } && Number(given.Type) != null)
        || one is IBinaryOperation { OperatorMethod: null } || one is IUnaryOperation { OperatorMethod: null }
        || (one is IConversionOperation { OperatorMethod: null } widened && Number(widened.Type) != null));

    // A row of a column of a part the method was handed, by a settled number.
    static bool Row(IOperation? place) => place is IPropertyReferenceOperation { Property: { IsIndexer: true }, Arguments: { Length: 1 } at, Instance: IFieldReferenceOperation { Instance: IOperation part } }
        && IsColumns(part.Type) && Settled(at[0].Value)
        && (part is IParameterReferenceOperation || part is IFieldReferenceOperation { Instance: IParameterReferenceOperation bundle } && IsBundle(bundle.Type));

    static bool ChoosesOnly(IOperation? op) => op switch
    {
        IBlockOperation block => block.Locals.IsEmpty && block.Operations.All(ChoosesOnly),
        IConditionalOperation { Condition: var asked, WhenTrue: var then, WhenFalse: var otherwise } => Settled(asked) && ChoosesOnly(then) && (otherwise == null || ChoosesOnly(otherwise)),
        IReturnOperation { ReturnedValue: var place } => Row(place),
        _ => false,
    };

    // Whether a method gives back the address of a place: it gives back a `ref` and does more
    // than choose one. What it may give is held where it gives it (`GivenPlace`).
    bool Addressed(IMethodSymbol method) => (method.ReturnsByRef || method.ReturnsByRefReadonly) && !Picker(method);

    // What a method that gives back an address gives: an element, an object's field, a static
    // field, a field of a struct in one, a `ref` local bound to one of those, or what another such method gives.
    // A local or a parameter could be the caller's own, which is gone once it returns; a
    // list's element moves when the list grows; a place a method chose is no address.
    string GivenPlace(IOperation returned)
    {
        IOperation place = Unwrapped(returned);
        // A static field is in the module's own memory for as long as the module is.
        bool fixedPlace = place is IFieldReferenceOperation { Instance: null, Field: { IsConst: false, IsReadOnly: false } settled } && Fixed(settled) == null;
        if (!(fixedPlace || InArenaPlace(place)) || place is ILocalReferenceOperation used && chosen.ContainsKey(used.Local))
            return Refuse(returned, "giving back by `ref` what is not an element, an object's field, a static field, a field of a struct in one or what such a method gives (a local or a parameter is gone when the method returns, a list's element moves when the list grows)");
        return $"(ref {Expression(place)})";
    }

    // Whether a method that gives back a `ref` only chooses a place.
    bool Picker(IMethodSymbol method)
    {
        method = method.OriginalDefinition;
        if (pickers.TryGetValue(method, out bool known)) return known;
        bool only = method.ReturnsByRef && method.IsStatic && !method.IsGenericMethod && !Generic(method.ContainingType) && Number(method.ReturnType) != null
            && method.Parameters.All(p => (p.RefKind == RefKind.None && (Number(p.Type) != null || IsColumns(p.Type))) || (p.RefKind != RefKind.Out && IsBundle(p.Type)))
            && Owned.Declared(method).FirstOrDefault()?.GetSyntax() is MethodDeclarationSyntax syntax
            && (syntax.SyntaxTree == model.SyntaxTree ? model : Owned.Model(model.Compilation, syntax.SyntaxTree)).GetOperation(syntax) is IMethodBodyOperation body
            && ChoosesOnly(body.BlockBody ?? body.ExpressionBody);
        return pickers[method] = only;
    }

    // A call of such a method, as what its place is found by: what it is given, each number
    // worked out once, in the order written, and kept in `lets`. None when it is no such call.
    string? Chose(IOperation? op, List<string> lets)
    {
        while (op is IParenthesizedOperation inner) op = inner.Operand;
        if (op is not IInvocationOperation { Instance: null } call || !Ours(call.TargetMethod) || !Picker(call.TargetMethod)) return null;
        IMethodSymbol method = call.TargetMethod;
        if (!Ordered(call.Arguments)) return Refuse(call, "naming what a method is given out of its order");
        var given = new string[method.Parameters.Length];
        foreach (IArgumentOperation argument in call.Arguments)
        {
            IParameterSymbol to = argument.Parameter!;
            if (IsColumns(to.Type) && Part(argument.Value) is string mine) given[to.Ordinal] = $" (cols {mine})";
            else if (IsBundle(to.Type) && Hands(argument.Value) is string bundle) given[to.Ordinal] = bundle;
            else if (Number(to.Type) != null && Value(to.Type) is string kind)
            {
                string aside = Temp("given");
                lets.Add($"(let {line} {aside} {kind} {Expression(argument.Value)})");
                given[to.Ordinal] = $" (local {aside})";
            }
            else return Refuse(argument, $"passing a `{to.Type.ToDisplayString()}` to another method");
        }
        current?.Calls.Add(method.OriginalDefinition);
        return string.Concat(given);
    }

    // `ref float w = ref Wait(...);`: the numbers kept, and the place found once, so that a
    // row outside the column stops the step here, as .NET throws where the `ref` is taken.
    string? ChosenLocal(ILocalSymbol local, IOperation? start)
    {
        var lets = new List<string>();
        if (Chose(start, lets) is not string given) return null;
        string function = Function(((IInvocationOperation)Unwrapped(start!)).TargetMethod);
        chosen[local] = (function, given);
        lets.Add($"(do {line} (call {function}{given}))");
        return string.Join(" ", lets);
    }

    static IOperation Unwrapped(IOperation op)
    {
        while (op is IParenthesizedOperation inner) op = inner.Operand;
        return op;
    }

    // `Wait(...) = x;` and `w = x;` of a `ref` local a method chose the place of.
    bool ChosenSet(IOperation op)
    {
        if (op is not ISimpleAssignmentOperation { IsRef: false } assignment) return false;
        IOperation target = Unwrapped(assignment.Target);
        if (target is ILocalReferenceOperation named && chosen.TryGetValue(named.Local, out var how))
        {
            Line($"(do {line} (call {how.Function}.put{how.Given} {Expression(assignment.Value)}))");
            return true;
        }
        var lets = new List<string>();
        if (Chose(target, lets) is not string given) return false;
        string function = Function(((IInvocationOperation)target).TargetMethod), put = Temp("given");
        foreach (string one in lets) Line(one);
        Line($"(do {line} (call {function}{given}))");
        Line($"(let {line} {put} {Value(assignment.Type) ?? "()"} {Expression(assignment.Value)})");
        Line($"(do {line} (call {function}.put{given} (local {put})))");
        return true;
    }

    // Writing any other way to what such a method gives: refused, none for another place.
    string? ChosenPlace(IOperation op, bool twice)
    {
        op = Unwrapped(op);
        if (op is ILocalReferenceOperation named && chosen.ContainsKey(named.Local))
            return Refuse(op, "writing this way to a `ref` local whose place a method chose (Fusion writes it with `=` alone, as a statement: write `w = w + x;`)");
        if (op is IInvocationOperation { TargetMethod: { ReturnsByRef: true } picked } && !Addressed(picked))
            return Refuse(op, "writing this way to what a method gives back by `ref` (Fusion writes it with `=` alone, as a statement)");
        // `+=` and `++` on what a method gives back as an address would call the method twice.
        IOperation root = op;
        while (root is IFieldReferenceOperation { Instance: IOperation holder } && IsValue(holder.Type)) root = Unwrapped(holder);
        if (twice && root is IInvocationOperation { TargetMethod: var giver } && Addressed(giver))
            return Refuse(op, "reading and writing at once (`+=`, `++`) what a method gives back by `ref` (take it in a `ref` local first)");
        return null;
    }

    // ---- A place handed by `ref`: `Down(ref f.Health.Guard[row], dt)`, `Fight(ref now, ...)`.
    //
    // A method handed a value by `ref` takes the value and gives back what it left in it
    // (`Fusion.More.cs`), which is what .NET does only when nothing else reads or writes the
    // place while the method runs. For a local of the caller that is so by itself. For a
    // row of a column or a static field it is so when the method, and everything it can
    // come to call, never names that column or that field, calls nothing chosen while the
    // step runs (which could), and, for a column, never asks the engine, which reads the
    // world's columns where they are. `Aliased` holds that over the C# of every method
    // reached, and says what stands in the way when it does not hold. The place is found
    // before the call (a row outside the column stops the step there, as .NET throws where
    // the `ref` is taken), read into the call, and written when the method comes back; a
    // method that stops under a `try` gives back what it had written, as for a local.

    // What a place handed by `ref` is: the column or the static field it is of, and
    // whether it is the world's. None for what Fusion hands by `ref` no other way.
    (ISymbol What, bool World)? HandedPlace(IOperation place)
    {
        place = Unwrapped(place);
        if (place is IPropertyReferenceOperation { Property: { IsIndexer: true }, Instance: IFieldReferenceOperation { Field: var column, Instance: IOperation part } } && Part(part) != null) return (column, true);
        if (place is IFieldReferenceOperation { Instance: null, Field: var kept } && IsKept(kept) && Compiles(kept.ContainingType)) return (kept, false);
        // A field of what the script keeps, lent to the step by `ref`: only a method that is
        // handed it too, and names the field, can reach it, which the walk below looks for.
        if (place is IFieldReferenceOperation { Instance: IParameterReferenceOperation { Parameter: { RefKind: RefKind.Ref } lent }, Field: var field } && IsState(lent.Type) && Value(field.Type) != null) return (field, false);
        // So is a field of a struct in it, named whole or through a `ref` local bound to it.
        if (place is IFieldReferenceOperation { Field: var inner } && KeptPlace(place) != null && Value(inner.Type) != null) return (inner, false);
        return null;
    }

    IOperation? BodyOf(ISymbol declared)
    {
        if (Owned.Declared(declared).FirstOrDefault()?.GetSyntax() is not SyntaxNode syntax) return null;
        return (syntax.SyntaxTree == model.SyntaxTree ? model : Owned.Model(model.Compilation, syntax.SyntaxTree)).GetOperation(syntax);
    }

    // What a method runs: its body; and for a constructor, the values its class's fields and
    // properties are given where they are declared too (one written by C# has those alone).
    // None for a method with no C# to read.
    IEnumerable<IOperation>? Ran(IMethodSymbol method)
    {
        bool made = method.MethodKind == MethodKind.Constructor && !method.IsStatic;
        IOperation? body = made && method.IsImplicitlyDeclared ? null : BodyOf(method);
        if (body == null && !(made && method.IsImplicitlyDeclared)) return null;
        IEnumerable<IOperation> ran = body?.DescendantsAndSelf() ?? Enumerable.Empty<IOperation>();
        if (!made) return ran;
        // A constructor that names none above it runs its class's above's with nothing given first.
        if (body is not IConstructorBodyOperation { Initializer: not null } && method.ContainingType.BaseType is { } above && Owned.Sourced(above))
        {
            if (above.InstanceConstructors.FirstOrDefault(c => c.Parameters.Length == 0) is not IMethodSymbol first || Ran(first) is not IEnumerable<IOperation> before) return null;
            ran = before.Concat(ran);
        }
        foreach (SyntaxReference at in Owned.Declared(method.ContainingType))
            foreach (EqualsValueClauseSyntax given in at.GetSyntax().DescendantNodes().OfType<EqualsValueClauseSyntax>())
                if ((given.Parent is VariableDeclaratorSyntax { Parent.Parent: FieldDeclarationSyntax field } ? field.Modifiers : given.Parent is PropertyDeclarationSyntax property ? property.Modifiers : default(SyntaxTokenList?)) is SyntaxTokenList modifiers
                    && !modifiers.Any(m => m.Text is "static" or "const"))
                    ran = ran.Concat((given.SyntaxTree == model.SyntaxTree ? model : Owned.Model(model.Compilation, given.SyntaxTree)).GetOperation(given)?.DescendantsAndSelf() ?? Enumerable.Empty<IOperation>());
        return ran;
    }

    static bool Pure(IMethodSymbol method) => method.ContainingType is { Name: "Math" or "MathF", ContainingNamespace: { Name: "System", ContainingNamespace: { IsGlobalNamespace: true } } }
        || (method.ContainingType.SpecialType != SpecialType.None && method.ContainingType.SpecialType != SpecialType.System_Object);

    // One of .NET's own methods that calls nothing of the script's and nothing of the engine's.
    static bool Plain(IMethodSymbol method)
    {
        bool own = false;
        for (INamespaceSymbol? space = method.ContainingNamespace; space != null && !space.IsGlobalNamespace; space = space.ContainingNamespace)
            own = space.Name == "System" && space.ContainingNamespace.IsGlobalNamespace;
        return own && method.Parameters.All(p => p.Type.TypeKind != TypeKind.Delegate && p.Type.TypeKind != TypeKind.Interface)
            && method.TypeArguments.All(Simple) && (method.ContainingType?.TypeArguments.All(Simple) ?? true);
    }

    // The engine's calls that read a world's column (`fusion_room.rs`, `READS`): a thing's
    // field, where it is (to place, to project, to hear a sound at), the ground under it.
    static bool Reads(IMethodSymbol call) => (call.ContainingType.Name, call.Name) is ("World", "Get" or "GetBool" or "GetString" or "Placed" or "Bone")
        or ("Sound", "Play") or ("Ground", "At") or ("Screen", "Project" or "Ray");

    // A dictionary's method, but for comparing values, calls nothing but its keys' comparing,
    // which for every key Fusion's dictionary takes (`Keys`: whole numbers, strings, things
    // and tuples of them) is .NET's own or a thing's two numbers (`Generator.cs`).
    static bool Keyed(IMethodSymbol method) => method.ContainingType is { Name: "Dictionary", Arity: 2, ContainingNamespace: { Name: "Generic", ContainingNamespace: { Name: "Collections", ContainingNamespace: { Name: "System", ContainingNamespace.IsGlobalNamespace: true } } } } dictionary
        && method.Name != "ContainsValue" && Keys(dictionary.TypeArguments[0])
        && method.Parameters.All(p => p.Type.TypeKind is not (TypeKind.Delegate or TypeKind.Interface));

    static bool Simple(ITypeSymbol type) => type.SpecialType != SpecialType.None || type.TypeKind == TypeKind.Enum || (type is IArrayTypeSymbol array && Simple(array.ElementType));

    // Why the place could be reached another way while `callee` runs; none when it cannot.
    string? Aliased(IMethodSymbol callee, IOperation place)
    {
        if (HandedPlace(place) is not var (what, world))
            return "passing by `ref` what is not a local, a row of a column or a static field (an element or an object's field could be reached another way while the method runs)";
        // A field of what the script keeps is reached only through the struct itself, which C#
        // lets no lambda take and no field hold: only a method handed the struct by `ref` in
        // this same call reaches it, which the call refuses (`Fusion.More.cs`).
        if (!world && what is IFieldSymbol { IsStatic: false }) return null;
        string named = world ? $"the column `{what.Name}`" : $"the static field `{what.Name}`";
        return Reaches(callee, world,
            op => op is IFieldReferenceOperation { Field: var field } && SymbolEqualityComparer.Default.Equals(field.OriginalDefinition, what.OriginalDefinition) ? $"names {named} itself" : null,
            (at, does) => $"passing {named} by `ref` to `{callee.Name}`, where `{at.Name}` {does} (the method is given the value and gives back what it left in it, which is .NET's result only when nothing else can reach the place while it runs)");
    }

    // Why something `callee` runs, or anything it can come to call, could reach a place:
    // what `touches` finds in the C# of a method reached, a call chosen while the step runs,
    // a method with no C# to read, or, for the world's columns, a call of the engine's that
    // reads them. None when nothing can.
    string? Reaches(IMethodSymbol callee, bool world, Func<IOperation, string?> touches, Func<IMethodSymbol, string, string> Because)
    {
        // The engine's own library for C# is C# too (`lib/`), written into the script: what
        // is found inside it is said of the call of the script's that went into it.
        static bool Library(IMethodSymbol method) => Owned.Engines(method);
        var seen = new HashSet<ISymbol>(SymbolEqualityComparer.Default);
        var next = new Queue<(IMethodSymbol Method, IMethodSymbol From, IMethodSymbol? Through)>();
        next.Enqueue((callee.OriginalDefinition, callee, null));
        while (next.Count > 0)
        {
            var (one, from, through) = next.Dequeue();
            if (!seen.Add(one)) continue;
            string Why(IMethodSymbol at, string does) => through == null ? Because(at, does)
                : Because(from, $"calls `{through.ContainingType.Name}.{through.Name}`, {(world ? "which asks the engine, and the engine reads the world's columns where they are" : "which calls what is chosen while the step runs")}");
            if (Ran(one) is not IEnumerable<IOperation> ran) return Why(one, "has no C# Fusion can read");
            foreach (IOperation op in ran)
            {
                IMethodSymbol? called = null;
                if (touches(op) is string touched) return Why(one, touched);
                switch (op)
                {
                    case IUsingOperation or IUsingDeclarationOperation or IDynamicInvocationOperation or IEventReferenceOperation:
                    case IDeconstructionAssignmentOperation { Value: { Type: not INamedTypeSymbol { IsTupleType: true } } }:
                        return Why(one, "calls what is not written out (a `using`, a taking apart of what is not a tuple)");
                    case IInterpolationOperation { Expression: var written } when Number(written.Type) == null && !IsText(written.Type):
                        return Why(one, "writes an object as text, which calls a method chosen while the step runs");
                    case IInvocationOperation { TargetMethod: { MethodKind: MethodKind.LocalFunction } }:
                        break;
                    case IInvocationOperation call:
                        called = call.TargetMethod;
                        // On a struct, a number or an object of a sealed class (a string, a
                        // `StringBuilder`), which method a virtual call runs is known: the
                        // type's own override, or the one it has from above.
                        if (called.MethodKind != MethodKind.DelegateInvoke && called.ContainingType.TypeKind != TypeKind.Interface
                            && call.Instance?.Type is INamedTypeSymbol { IsValueType: true } or INamedTypeSymbol { IsSealed: true })
                        {
                            called = Overriding(call.Instance.Type, called);
                            break;
                        }
                        // `System.Random`'s, made with a seed, are Fusion's own (`frost.random`): they touch the generator alone.
                        if (IsRandom(called.ContainingType) && IsRandom(call.Instance?.Type)) break;
                        // A read-only collection's method is that of what every value of it is (`Fusion.ReadOnly.cs`).
                        if (called.ContainingType.TypeKind == TypeKind.Interface && Behind(call.Instance?.Type) is INamedTypeSymbol shown
                            && shown.GetMembers(called.Name).OfType<IMethodSymbol>().FirstOrDefault(m => m.Parameters.Length == called.Parameters.Length) is IMethodSymbol own)
                        {
                            called = own;
                            break;
                        }
                        if (called.MethodKind == MethodKind.DelegateInvoke || called.IsVirtual || called.IsAbstract || called.IsOverride || called.ContainingType.TypeKind == TypeKind.Interface)
                            return Why(one, $"calls `{called.Name}`, which is chosen while the step runs");
                        break;
                    // What it runs: its constructor, and what its fields are given where they are declared.
                    case IObjectCreationOperation { Constructor: IMethodSymbol made, Type: INamedTypeSymbol type } when Owned.Sourced(type):
                        if (made.IsImplicitlyDeclared) next.Enqueue((made.OriginalDefinition, through == null ? one : from, through));
                        else called = made;
                        break;
                    case IPropertyReferenceOperation { Property: var property } when Owned.Sourced(property) && !Automatic(property) && !IsColumns(property.ContainingType):
                        if (property.IsVirtual || property.IsAbstract || property.IsOverride || property.ContainingType.TypeKind == TypeKind.Interface)
                            return Why(one, $"reads or writes `{property.Name}`, which is chosen while the step runs");
                        foreach (IMethodSymbol? accessor in new[] { property.GetMethod, property.SetMethod })
                            if (accessor != null) next.Enqueue((accessor.OriginalDefinition, through == null ? one : from, through ?? (Library(accessor) ? accessor : null)));
                        break;
                    // A method named as a delegate may be called by whoever is given it.
                    case IMethodReferenceOperation { Method: var handed }: called = handed; break;
                    case IBinaryOperation { OperatorMethod: IMethodSymbol by }: called = by; break;
                    case IUnaryOperation { OperatorMethod: IMethodSymbol by }: called = by; break;
                    case IConversionOperation { OperatorMethod: IMethodSymbol by }: called = by; break;
                    case ICompoundAssignmentOperation { OperatorMethod: IMethodSymbol by }: called = by; break;
                    case IIncrementOrDecrementOperation { OperatorMethod: IMethodSymbol by }: called = by; break;
                }
                if (called == null || Pure(called)) continue;
                // A dictionary's is known by its keys' type, which its definition has not.
                bool keyed = Keyed(called);
                called = (called.ReducedFrom ?? called).OriginalDefinition;
                // A call of the engine's (`Fusion.Engine.cs`) calls nothing of the script's, and
                // reads the world's columns only where it says so: the place, for a column.
                if (IsLibrary(called))
                {
                    if (world && Reads(called)) return Why(one, $"calls `{called.ContainingType.Name}.{called.Name}`, which reads the world's columns where they are");
                    continue;
                }
                bool read = Owned.Sourced(called) && !called.IsExtern && !called.IsPartialDefinition && !IsEngine(called);
                if (read) next.Enqueue((called, through == null ? one : from, through ?? (Library(called) ? called : null)));
                // What has no C# here is .NET's own or the engine's. Neither can name a static
                // field of the script's, unless it is given something of the script's to call
                // back (a delegate, an object behind an interface). .NET's own cannot read the
                // world's columns either, unless it calls the script back: one given no
                // delegate, of types that are numbers and strings alone (whose comparing is
                // .NET's own too), cannot.
                else if (!Plain(called) && !keyed && (world || called.Parameters.Any(p => p.Type.TypeKind is TypeKind.Delegate or TypeKind.Interface))) return Why(one, $"calls `{called.ContainingType.Name}.{called.Name}`, which may ask the engine or call the script back, and the engine reads the world's columns where they are");
            }
        }
        return null;
    }

    // An element of an array handed by `in` (`OnEvent(ref g, in events[i])`) is read by the
    // method where it is under .NET; Fusion finds the place in its turn and hands the value
    // found there when the call is made. That is .NET's result when nothing the method runs,
    // nor anything it can come to call, can write an element of an array of that type while
    // it runs: by the type, so it holds whichever array the method may hold. None when so.
    string? Unwritten(IMethodSymbol callee, IOperation place, IOperation? instance)
    {
        while (Bare(place) is IFieldReferenceOperation { Instance: IOperation holder } && IsValue(holder.Type)) place = holder;
        if (Bare(place) is not IArrayElementReferenceOperation { ArrayReference.Type: IArrayTypeSymbol { ElementType: ITypeSymbol element } }) return null;
        string Because(IMethodSymbol at, string does) => $"handing an element of a `{element.ToDisplayString()}[]` by `in` to `{callee.Name}`, where `{at.Name}` {does} (.NET's method reads the element where it is, and Fusion hands it what was there at the call, which is the same only when nothing can write an element of that type while it runs)";
        if (instance != null && SymbolEqualityComparer.Default.Equals(instance.Type, element) && Changes(callee)) return Because(callee, $"changes the `{element.ToDisplayString()}` it is called on");
        return Reaches(callee, false, op => Writes(op, element), Because);
    }

    // Whether `op` can write an element of an array of `element`, or of a type a generic
    // method is given (which could be it): the element, or a field of it, as the place of a
    // write, handed by `ref` or `out`, taken by `ref`, or a struct's method or property called
    // on it; the array handed to a method with no C# to read, or turned into another type.
    static string? Writes(IOperation op, ITypeSymbol element)
    {
        bool Of(ITypeSymbol? type) => type is IArrayTypeSymbol array && (SymbolEqualityComparer.Default.Equals(array.ElementType, element) || array.ElementType is ITypeParameterSymbol);
        string writes = $"writes an element of a `{element.ToDisplayString()}[]`";
        switch (op)
        {
            case IArrayElementReferenceOperation at when Of(at.ArrayReference.Type):
                IOperation place = at;
                while (place.Type is { IsValueType: true } && place.Parent is IFieldReferenceOperation field && field.Instance == place) place = field;
                IOperation? up = place.Parent;
                while (up is ITupleOperation) up = up.Parent;
                return up switch
                {
                    IAssignmentOperation assigned when assigned.Target == place || assigned is IDeconstructionAssignmentOperation => writes,
                    IIncrementOrDecrementOperation => writes,
                    IArgumentOperation { Parameter.RefKind: RefKind.Ref or RefKind.Out } => writes,
                    IInvocationOperation { Instance: var on, TargetMethod.IsReadOnly: false } when on == place && place.Type is { IsValueType: true } => writes,
                    IPropertyReferenceOperation { Instance: var on } when on == place && place.Type is { IsValueType: true } => writes,
                    _ when place.Syntax.Parent is RefExpressionSyntax => writes,
                    _ => null,
                };
            case IForEachLoopOperation { Collection: var over, LoopControlVariable: IVariableDeclaratorOperation { Symbol.RefKind: not RefKind.None } } when Of(Bare(over).Type):
                return writes;
            case IConversionOperation { Operand.Type: var from, Type: var to } when Of(from) && !SymbolEqualityComparer.Default.Equals(from, to):
                return $"turns a `{element.ToDisplayString()}[]` into a `{to?.ToDisplayString()}`, through which an element could be written";
            case IArgumentOperation { Value.Type: var given, Parent: IInvocationOperation { TargetMethod: var called } } when Of(given) && !Owned.Sourced(called)
                && !(called.ContainingType.SpecialType == SpecialType.System_Array && called.Name is "IndexOf" or "LastIndexOf"):
                return $"hands a `{element.ToDisplayString()}[]` to `{called.ContainingType.Name}.{called.Name}`, which could write an element";
        }
        return null;
    }
}
