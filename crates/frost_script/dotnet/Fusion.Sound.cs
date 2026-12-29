// Fusion, held to .NET where C# says more than the trees did: a name in the trees for one
// type and one method only, and what a call is given worked out in the order C# works it
// out, before the call checks what it is called on. See `Fusion.Walk.cs`.
//
// - **Names.** A type is named in the trees by its own name, and a method by its class's
//   and its own in small letters. Two types of the script whose names are the same but for
//   capitals (in two namespaces, inside two classes, `A` and `a`) are each named whole
//   instead, every namespace and class they are in with `:` before each (`:A:Tag`), in the
//   letters they are written in. Two methods that still come to one name (`M` and `m` of one
//   class) are refused: the engine would keep one of them for both.
// - **Order.** C# works out what a call is on, then what it is given, in the order written,
//   and only then finds that what it is on is null. The trees work a call's values out
//   where they stand, so where one of them could change something (it calls, writes or
//   makes: not `Idle`), each is worked out first and kept, in the order written, and the
//   call is made of what was kept.
using System.Collections.Generic;
using System.Linq;
using System.Runtime.CompilerServices;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    // For each compilation, the names more than one of its types has, in small letters and
    // with how many type parameters: found once.
    static readonly ConditionalWeakTable<Compilation, HashSet<string>> shared = new ConditionalWeakTable<Compilation, HashSet<string>>();

    static string Alike(INamedTypeSymbol type)
    {
        int arity = 0;
        for (INamedTypeSymbol? at = type; at != null; at = at.ContainingType) arity += at.Arity;
        return type.Name.ToLowerInvariant() + "`" + arity.ToString(System.Globalization.CultureInfo.InvariantCulture);
    }

    // What the trees call a number, a text and a coroutine (`src/fusion/read.rs`, `kind`): a
    // type of the script's named so is named whole, as one that shares its name is.
    static readonly HashSet<string> own = new HashSet<string>
    {
        "i32", "u32", "i64", "u64", "f32", "f64", "bool", "char", "u8", "str", "f32x4", "i32x4", "u32x4", "f64x2", "i64x2", "coroutine",
    };

    // The classes of the file the engine writes for the static fields (`Fusion.Kept.cs`) are
    // not counted: the trees never have them, and that file is not there yet when its own mark
    // of the fields' names is worked out, so a script's `Part` or `Sink` is named as itself.
    static HashSet<string> Twice(Compilation compilation)
    {
        var count = new Dictionary<string, int>();
        foreach (INamedTypeSymbol type in compilation.GetSymbolsWithName(_ => true, SymbolFilter.Type).OfType<INamedTypeSymbol>())
            if (!Owned.WrittenAs(type, "Coldwave.Statics"))
                count[Alike(type)] = (count.TryGetValue(Alike(type), out int had) ? had : 0) + (own.Contains(type.Name) ? 2 : 1);
        return new HashSet<string>(count.Where(one => one.Value > 1).Select(one => one.Key));
    }

    // Whether a type of the script shares its name with another type, or has one of the trees'
    // own: it is then named whole.
    static bool Whole(ITypeSymbol type) => binder != null && type.OriginalDefinition is INamedTypeSymbol named
        && Owned.Games(named)
        && shared.GetValue(binder, Twice).Contains(Alike(named));

    // A type's name in the trees, without its type arguments.
    static string Named(ITypeSymbol type)
    {
        if (!Whole(type)) return type.Name;
        string name = "";
        for (ISymbol? at = type; at != null && !(at is INamespaceSymbol { IsGlobalNamespace: true }); at = at.ContainingSymbol) name = ":" + at.Name + name;
        return name;
    }

    // A `byte`, or an `enum` kept in one: a `uint` that never passes 255, so what arithmetic
    // gives of one is cut to its low eight bits, as C# keeps the low eight.
    static bool Small(ITypeSymbol? type) => (Bind(type) is INamedTypeSymbol { TypeKind: TypeKind.Enum, EnumUnderlyingType: ITypeSymbol under } ? under : Bind(type))?.SpecialType == SpecialType.System_Byte;
    static string Cut(ITypeSymbol? type, string value) => Small(type) ? $"(bin and u32 {value} (u32 255))" : value;

    // Whether a number is a constant of a `case` or a pattern: equal to it, and for the
    // constant that is not a number, not a number either (C# matches the two, `==` does not).
    string Same(string type, string value, IOperation constant, ITypeSymbol of)
        => constant.ConstantValue.Value is double.NaN or float.NaN ? $"(bin ne {type} {value} {value})" : $"(bin eq {type} {value} {Converted(constant, of)})";

    // Two methods the trees would name alike: neither is compiled, and each says so.
    void Namesakes()
    {
        foreach (var alike in Verdicts.GroupBy(v => v.Function).Where(g => g.Select(v => v.Method).Distinct<IMethodSymbol>(SymbolEqualityComparer.Default).Count() > 1).ToList())
            foreach (Verdict one in alike)
            {
                Verdict other = alike.First(v => !SymbolEqualityComparer.Default.Equals(v.Method, one.Method));
                current = one;
                Refuse(one.Where, $"`{one.Method.ContainingType.Name}.{one.Method.Name}` and `{other.Method.ContainingType.Name}.{other.Method.Name}` have one name, `{one.Function}`, once written in small letters with `_` between a class and its method, and one of them would run for both (rename one): it is not in Fusion, the part of C# that runs with no .NET under it");
                current = null;
            }
    }

    // How many rows a part has, or how long one of its columns is: the same all step long.
    static bool Rows(IOperation op) => (op is IFieldReferenceOperation { Field: { Name: "Rows" }, Instance: IOperation owner } && IsColumns(owner.Type))
        || (op is IPropertyReferenceOperation { Property: { Name: "Length" }, Instance: IOperation column } && IsColumn(column));

    // Whether what a counted loop goes up to reads only what no method called meanwhile can
    // change unseen: constants, names, fields of structs so named (what the script keeps is
    // one), how long an array or a span so named is, and plain arithmetic of those.
    static bool Steady(IOperation? op) => op switch
    {
        not null when Rows(op) => true,
        { ConstantValue: { HasValue: true } } => true,
        // A name a function inside the method may write (`Fusion.Delegate.cs`) is not one.
        ILocalReferenceOperation { Local: { RefKind: RefKind.None } } or IParameterReferenceOperation => boxedNow == null || !boxedNow.Contains(Named(op, out _)!),
        IInstanceReferenceOperation self => self.Type is { IsValueType: true },
        IParenthesizedOperation inner => Steady(inner.Operand),
        IConversionOperation { OperatorMethod: null } conversion => Steady(conversion.Operand),
        IUnaryOperation { OperatorMethod: null } unary => Steady(unary.Operand),
        IBinaryOperation { OperatorMethod: null } binary => Steady(binary.LeftOperand) && Steady(binary.RightOperand),
        IFieldReferenceOperation { Instance: null, Field: var settled } => settled.IsReadOnly || settled.IsConst,
        IFieldReferenceOperation { Instance: IOperation holder } => holder.Type is { IsValueType: true } && Steady(holder),
        IPropertyReferenceOperation { Property: { Name: "Length" }, Instance: IOperation of } => (of.Type is IArrayTypeSymbol || Collection(of.Type) == "Span" || IsText(of.Type)) && Steady(of),
        IInvocationOperation { Instance: null } exact when Exact(exact.TargetMethod) != null => exact.Arguments.All(a => Steady(a.Value)),
        _ => false,
    };

    // Whether it only reads: no call, nothing made, nothing written. And whether a
    // statement of a loop's body leaves what such a reading gives as it was: it calls
    // nothing, makes nothing and writes through no `ref`; it may write its method's own
    // names and fields (one the reading names is seen where the loop is looked at), and
    // elements when the reading reads none (`elements`).
    static bool Element(IOperation op) => op is IArrayElementReferenceOperation || (op is IPropertyReferenceOperation { Property: { IsIndexer: true } });
    static bool Reads(IOperation op) => op is ILocalReferenceOperation or IParameterReferenceOperation or IInstanceReferenceOperation or IFieldReferenceOperation
        or ILiteralOperation or IParenthesizedOperation or IArrayElementReferenceOperation or IArgumentOperation or IConversionOperation { OperatorMethod: null }
        or IUnaryOperation { OperatorMethod: null } or IBinaryOperation { OperatorMethod: null }
        || (op is IPropertyReferenceOperation { Instance: IOperation of } property && (Bind(of.Type) is IArrayTypeSymbol || Collection(of.Type) != null || IsText(of.Type)) && (property.Property.IsIndexer || property.Property.Name is "Length" or "Count"));
    static bool Read(IOperation op) => op.DescendantsAndSelf().All(Reads);
    static bool Placed(IOperation target, bool elements) => target is ILocalReferenceOperation { Local: { RefKind: RefKind.None } } or IParameterReferenceOperation or IFieldReferenceOperation
        || (elements && Element(target) && Reads(target));
    static bool Still(IOperation op, bool elements) => op switch
    {
        IInvocationOperation or IObjectCreationOperation or IDeconstructionAssignmentOperation or IAnonymousFunctionOperation or ILocalFunctionOperation => false,
        IAssignmentOperation { Target: var target } => Placed(target, elements),
        IIncrementOrDecrementOperation { Target: var target } => Placed(target, elements),
        IPropertyReferenceOperation => Reads(op),
        _ => true,
    };

    // Whether working this out changes nothing: no call, nothing written, nothing made. It
    // may stop the step (a division by zero, an index past the end), on the line of its own
    // statement: so does a call that finds an object null, and which of the two stops it
    // there cannot be told apart.
    static bool Idle(IOperation op) => op.DescendantsAndSelf().All(one => one is not (IInvocationOperation or IAssignmentOperation or IIncrementOrDecrementOperation or IObjectCreationOperation or IAnonymousFunctionOperation)
        // A property the script works out when read is a call; the system's that Fusion has only read.
        && (one is not IPropertyReferenceOperation property || !Owned.Sourced(property.Property) || Automatic(property.Property)));

    // A place that is checked only when it is written: an array's or a list's element (a
    // span's is found, and checked, first), a field or an automatic property of an object.
    static bool Late(IOperation place) => place switch
    {
        IArrayElementReferenceOperation => true,
        IPropertyReferenceOperation { Property: { IsIndexer: true }, Instance: IOperation of } => Collection(of.Type) == "List",
        IMemberReferenceOperation { Instance: IOperation holder } => holder is not IInstanceReferenceOperation && IsObject(holder.Type),
        _ => false,
    };

    // Whether finding the place an `out` is written to works nothing out: a name, a field of
    // a struct so named, a new local, nothing at all.
    static bool QuietPlace(IOperation op) => op is IDiscardOperation or IDeclarationExpressionOperation or ILocalReferenceOperation or IParameterReferenceOperation
        || (op is IFieldReferenceOperation { Instance: IOperation holder } && holder.Type is { IsValueType: true } && QuietPlace(holder));

    // Whether working `later` out may write a name of the method's own: it assigns it, steps
    // it, hands it by `ref` or `out`, or calls anything while a function inside the method
    // shares the name (`Fusion.Delegate.cs`).
    static bool Writes(IOperation later, ISymbol name) => (boxedNow != null && boxedNow.Contains(name) && !Idle(later)) || later.DescendantsAndSelf().Any(op => op switch
    {
        IDeconstructionAssignmentOperation apart => apart.Target.DescendantsAndSelf().Any(one => SymbolEqualityComparer.Default.Equals(Mine(one), name)),
        IAssignmentOperation assignment => SymbolEqualityComparer.Default.Equals(Mine(assignment.Target), name),
        IIncrementOrDecrementOperation step => SymbolEqualityComparer.Default.Equals(Mine(step.Target), name),
        IArgumentOperation { Parameter: { RefKind: RefKind.Ref or RefKind.Out } } handed => SymbolEqualityComparer.Default.Equals(Mine(handed.Value), name),
        _ => false,
    });

    // Whether a name read to find a place (the index of `a[i]`, the array, the object of a
    // field) may be written before the place is: by the value of the assignment the place
    // is the target of, or by what else a taking apart writes and is given. C# finds the
    // place first, so the name is then read first and kept (`Once`).
    static bool Stirred(IOperation name)
    {
        ISymbol? symbol = name is ILocalReferenceOperation local ? local.Local : (name as IParameterReferenceOperation)?.Parameter;
        if (symbol == null) return false;
        for (IOperation below = name; below.Parent is IOperation at; below = at)
            switch (at)
            {
                case IDeconstructionAssignmentOperation apart:
                    return apart.Target == below && (Writes(apart.Value, symbol)
                        || apart.Target.DescendantsAndSelf().Any(one => one != name && one is ILocalReferenceOperation or IParameterReferenceOperation && one.Parent is ITupleOperation or IDeclarationExpressionOperation && SymbolEqualityComparer.Default.Equals(Mine(one), symbol))
                        || apart.Target.DescendantsAndSelf().Any(one => one is IFieldReferenceOperation && one.Parent is ITupleOperation && SymbolEqualityComparer.Default.Equals(Mine(one), symbol)));
                case IAssignmentOperation assignment:
                    return assignment.Target == below && Writes(assignment.Value, symbol);
                case IIncrementOrDecrementOperation or IExpressionStatementOperation or IBlockOperation:
                    return false;
            }
        return false;
    }

    // Whether a place is found by a name that may be written before the place is.
    static bool Stirring(IOperation place) => place.DescendantsAndSelf().Any(Stirred);

    // The methods an operation itself runs, beyond what is written as a call: a property's
    // getter and setter, an operator of the script's (of `+=` and `++` too), a conversion,
    // a constructor, and the `Dispose` a `using` calls where it ends.
    IEnumerable<IMethodSymbol> Ran(IOperation op)
    {
        IEnumerable<ITypeSymbol?> Used(IOperation? resources) => resources is IVariableDeclarationGroupOperation group
            ? group.Declarations.SelectMany(declaration => declaration.Declarators).Select(declarator => (ITypeSymbol?)declarator.Symbol.Type)
            : new[] { resources?.Type };
        IEnumerable<IMethodSymbol?> all = op switch
        {
            IInvocationOperation call => new[] { call.TargetMethod },
            IObjectCreationOperation made => new[] { made.Constructor },
            IPropertyReferenceOperation read => new[] { read.Property.GetMethod, read.Property.SetMethod },
            IBinaryOperation binary => new[] { binary.OperatorMethod },
            ICompoundAssignmentOperation compound => new[] { compound.OperatorMethod },
            IIncrementOrDecrementOperation step => new[] { step.OperatorMethod },
            IUnaryOperation unary => new[] { unary.OperatorMethod },
            IConversionOperation conversion => new[] { conversion.OperatorMethod },
            IUsingOperation used => Used(used.Resources).Select(type => type == null ? null : Disposes(type)),
            IUsingDeclarationOperation used => Used(used.DeclarationGroup).Select(type => type == null ? null : Disposes(type)),
            _ => System.Array.Empty<IMethodSymbol?>(),
        };
        return all.OfType<IMethodSymbol>();
    }

    // What runs when an object of a class of the script's is made besides the constructor
    // named: the values its fields and properties are declared with, its own and those of
    // the classes above, and a constructor of each class above.
    IEnumerable<IOperation> Begun(INamedTypeSymbol? made)
    {
        for (INamedTypeSymbol? type = made; type != null && Scripted(type); type = type.BaseType)
            foreach (ISymbol member in type.GetMembers())
                foreach (SyntaxReference reference in Owned.Declared(member))
                {
                    SyntaxNode? value = reference.GetSyntax() switch
                    {
                        VariableDeclaratorSyntax field when member is IFieldSymbol { IsStatic: false } => field.Initializer?.Value,
                        PropertyDeclarationSyntax property when member is IPropertySymbol { IsStatic: false } => property.Initializer?.Value,
                        ConstructorDeclarationSyntax above when member is IMethodSymbol { IsStatic: false } && !SymbolEqualityComparer.Default.Equals(type, made) => above,
                        _ => null,
                    };
                    if (value != null && Model(value).GetOperation(value) is IOperation runs) yield return runs;
                }
    }

    // The methods that may run where `called` is called: itself, or for a method chosen
    // while the step runs, the one each type of the script's runs in its place.
    IEnumerable<IMethodSymbol> Bodies(IMethodSymbol called)
    {
        if (!Overridable(called) && called.ContainingType.TypeKind != TypeKind.Interface) return new[] { called };
        return model.Compilation.GetSymbolsWithName(_ => true, SymbolFilter.Type).OfType<INamedTypeSymbol>()
            .Where(type => type.TypeKind is TypeKind.Class or TypeKind.Struct).Select(type => Runs(type, called)).OfType<IMethodSymbol>()
            .Select(runs => runs.OriginalDefinition).Distinct<IMethodSymbol>(SymbolEqualityComparer.Default).ToList();
    }

    // Every function the script makes a delegate of, by the delegate's type without its
    // type arguments: a lambda's body, or the method named. None for a type one of whose
    // delegates is made of what is not known here (another delegate).
    Dictionary<ISymbol, List<(ITypeSymbol Of, IAnonymousFunctionOperation? Lambda, IMethodSymbol? Method)>?>? targets;
    Compilation? targetsIn;

    List<(ITypeSymbol Of, IAnonymousFunctionOperation? Lambda, IMethodSymbol? Method)>? Targets(ITypeSymbol? type)
    {
        if (targets == null || targetsIn != model.Compilation)
        {
            (targets, targetsIn) = (new Dictionary<ISymbol, List<(ITypeSymbol, IAnonymousFunctionOperation?, IMethodSymbol?)>?>(SymbolEqualityComparer.Default), model.Compilation);
            foreach (SyntaxTree tree in model.Compilation.SyntaxTrees)
                foreach (SyntaxNode node in tree.GetRoot().DescendantNodes(into => into is not (BaseMethodDeclarationSyntax or AccessorDeclarationSyntax or ArrowExpressionClauseSyntax or EqualsValueClauseSyntax)))
                {
                    if (node is not (BaseMethodDeclarationSyntax or AccessorDeclarationSyntax or ArrowExpressionClauseSyntax or EqualsValueClauseSyntax)) continue;
                    if (Model(node).GetOperation(node) is not IOperation root) continue;
                    foreach (IDelegateCreationOperation made in root.DescendantsAndSelf().OfType<IDelegateCreationOperation>())
                    {
                        if (made.Type?.OriginalDefinition is not ISymbol of) continue;
                        (ITypeSymbol, IAnonymousFunctionOperation?, IMethodSymbol?)? one = made.Target switch
                        {
                            IAnonymousFunctionOperation lambda => (made.Type, lambda, null),
                            IMethodReferenceOperation named => (made.Type, null, named.Method),
                            _ => null,
                        };
                        if (!targets.TryGetValue(of, out var known)) targets[of] = known = new List<(ITypeSymbol, IAnonymousFunctionOperation?, IMethodSymbol?)>();
                        if (one == null) targets[of] = null;
                        else known?.Add(one.Value);
                    }
                }
        }
        if (type?.OriginalDefinition is not ISymbol asked || !targets.TryGetValue(asked, out var found)) return new List<(ITypeSymbol, IAnonymousFunctionOperation?, IMethodSymbol?)>();
        // Of the same type arguments, where both are known: a `Func<int, bool>` is no `Func<Card, bool>`.
        static bool Open(ITypeSymbol of) => of is ITypeParameterSymbol || (of is INamedTypeSymbol named && named.TypeArguments.Any(Open));
        return found?.Where(one => Open(type) || Open(one.Of) || SymbolEqualityComparer.Default.Equals(Bind(one.Of), Bind(type))).ToList();
    }

    // What makes a list longer or shorter, or gives it another array.
    static readonly HashSet<string> Resizing = new HashSet<string> { "Add", "AddRange", "Insert", "InsertRange", "Remove", "RemoveAt", "RemoveAll", "RemoveRange", "Clear", "TrimExcess", "EnsureCapacity" };

    // The first thing in `body`, or in what it may call, that may make a list of `element`s
    // longer or shorter. A method a list asks of its items while it searches, sorts or
    // takes out (`FindIndex`, `Sort`, `RemoveAll`) must not: .NET goes on in the array the
    // list had, to the count it had or has, and what it then finds depends on how much
    // room the list had, which Fusion's lists do not keep as .NET's do.
    // Which list is not known here, so any list of the same items counts. Giving an
    // element another value, `Sort` and `Reverse` leave the array where it is, and are as
    // .NET's.
    IOperation? Resizes(IOperation body, ITypeSymbol element, HashSet<ISymbol> seen)
    {
        foreach (IOperation op in body.DescendantsAndSelf())
        {
            if (op is IInvocationOperation { Instance: IOperation on } call && Collection(on.Type) == "List" && Resizing.Contains(call.TargetMethod.Name)
                && (ElementOf(on.Type) is not ITypeSymbol of || of is ITypeParameterSymbol || element is ITypeParameterSymbol || SymbolEqualityComparer.Default.Equals(of, Bind(element)))) return op;
            foreach (IMethodSymbol ran in Ran(op))
            {
                if (ran.MethodKind == MethodKind.DelegateInvoke)
                {
                    if (Targets(ran.ContainingType) is not { } functions) return op;
                    if (functions.Any(one => Asked(one, element, seen))) return op;
                    continue;
                }
                if (Resized(ran, element, seen)) return op;
            }
            if (op is IObjectCreationOperation { Type: INamedTypeSymbol made } && Begun(made).Any(begun => Resizes(begun, element, seen) != null)) return op;
        }
        return null;
    }

    bool Asked((ITypeSymbol Of, IAnonymousFunctionOperation? Lambda, IMethodSymbol? Method) one, ITypeSymbol element, HashSet<ISymbol> seen)
        => one.Lambda != null ? seen.Add(one.Lambda.Symbol) && Resizes(one.Lambda.Body, element, seen) != null : Resized(one.Method!, element, seen);

    bool Resized(IMethodSymbol called, ITypeSymbol element, HashSet<ISymbol> seen)
    {
        foreach (IMethodSymbol runs in Bodies(called.OriginalDefinition))
        {
            if (!seen.Add(runs)) continue;
            foreach (SyntaxReference reference in Owned.Declared(runs))
                if (Model(reference.GetSyntax()).GetOperation(reference.GetSyntax()) is IOperation inner && Resizes(inner, element, seen) != null) return true;
        }
        return false;
    }

    // Why a method handed to a list's search or sort may not be: it may make a list of
    // the same items longer or shorter. None when it cannot.
    string? Disturbs(IInvocationOperation call, ITypeSymbol element, IEnumerable<IOperation> handed)
    {
        var seen = new HashSet<ISymbol>(SymbolEqualityComparer.Default);
        IOperation? found = null;
        foreach (IOperation given in handed)
        {
            IOperation value = given;
            while (value is IConversionOperation { OperatorMethod: null } conversion) value = conversion.Operand;
            if (Known(given) is IMethodSymbol known) found = Resized(known, element, seen) ? given : null;
            else if (value is IDelegateCreationOperation { Target: IAnonymousFunctionOperation lambda }) found = Resizes(lambda.Body, element, seen);
            else if (value is IDelegateCreationOperation { Target: IMethodReferenceOperation named }) found = Resized(named.Method, element, seen) ? given : null;
            else if (Targets(given.Type) is not { } functions) found = given;
            else found = functions.Any(one => Asked(one, element, seen)) ? given : null;
            if (found != null) break;
        }
        return found == null ? null : Refuse(found, $"what `List.{call.TargetMethod.Name}` asks of its items adding to or taking from a list of the same items while it does (.NET goes on in the array the list had, and what it finds there depends on how much room the list had, which Fusion's lists do not keep as .NET's do: change the list after `{call.TargetMethod.Name}` has given its answer)");
    }

    // A value worked out now and kept: the local that holds it.
    string Kept(IOperation op, List<string> before, string? kind = null)
    {
        string aside = Temp("kept");
        before.Add($"(let {line} {aside} {kind ?? Value(op.Type) ?? Refuse(op, $"a value of type `{op.Type?.ToDisplayString()}`")} {Expression(op)})");
        return $"(local {aside})";
    }

    // The place an `out` is written to, found now as C# finds it before the call: its
    // address kept, when finding it works something out (an element's index, an object).
    string KeptPlace(IOperation place, List<string> before)
    {
        if (QuietPlace(place)) return Place(place, false);
        bool row = place is IPropertyReferenceOperation { Property: { IsIndexer: true }, Instance: IFieldReferenceOperation { Instance: IOperation owner } } && Part(owner) != null;
        if (!(row || InArenaPlace(place)) || Value(place.Type) is not string kind) return Refuse(place, "giving back through `out` to this (its place is found before the call, and only an element, an object's field or a row of a column has one to keep)");
        string aside = Temp("out");
        before.Add($"(let {line} {aside} {kind}& (ref {Expression(place)}))");
        return $"(local {aside})";
    }
}
