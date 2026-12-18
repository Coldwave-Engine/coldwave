// Fusion, further into C#: what the open world's methods (a 3D game in C#) were most often refused for
// that needed no decision (docs/fusion-native.md, "More of the language"). Each is held
// to .NET by `tests/fusion_oracle/more.cs`.
//
// A parameter taken by `in` is a value the method only looks at. C# hands the method the
// place of what it was given, not a copy: so the method sees a change made to that place
// while it runs, and the place is read after everything else the call is given was worked
// out. Fusion hands a copy, which is the same wherever nothing can change the place
// meanwhile: a name of the caller's own (a local, a parameter, a struct's field in one),
// not also handed by `ref` or `out` in the same call, read last; or a value worked out for
// the call, which C# keeps in a place of its own. Anything else is refused.
//
// `a?.b` and `a?[i]` as a value: `a` is worked out once; when it is none (an object that
// is null, a `T?` with no value) what follows the `?` is not worked out at all and the
// value is none; else it is what follows, of `a` (of a `T?`, its value), as a `M?` when
// what follows gives a value that cannot itself be none.
//
// `a = b` and `a += b` used as a value, `list.IndexOf(x)`, `Array.IndexOf(xs, x)` and
// `list.Contains(x)` of whole numbers and strings, and `Quat`'s five calls of the engine.
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    // `a?.b`, `a?[i]`, `a?.M()` used as a value; none when it is not one Fusion has.
    string? Reached(IConditionalAccessOperation access)
    {
        ITypeSymbol? of = access.Operation.Type, gives = access.Type, inner = access.WhenNotNull.Type;
        if (gives == null || inner == null || Value(gives) is not string kind || Value(of) is not string held) return null;
        bool maybe = Nullable(of);
        if (!maybe && !InArena(of)) return null;
        // What follows gives a value that cannot be none: it is wrapped. Else it is the value itself.
        bool wraps = Nullable(gives) && !Nullable(inner);
        if (!wraps && Value(inner) != kind) return null;
        string aside = Temp("maybe");
        string first = $"(let {line} {aside} {held} {Expression(access.Operation)})";
        string? outer = accessed;
        accessed = maybe ? $"(field (local {aside}) Value)" : $"(local {aside})";
        string then = wraps ? $"(new {kind} (Has (bool 1)) (Value {Converted(access.WhenNotNull, ((INamedTypeSymbol)Bind(gives)!).TypeArguments[0])}))" : Expression(access.WhenNotNull);
        accessed = outer;
        string some = maybe ? $"(field (local {aside}) Has)" : $"(not bool (isnull (local {aside})))";
        return $"(seq {kind} ({first}) (if {kind} {some} {then} {Zero(gives)}))";
    }

    // Whether what a call is given is written in the method's own order. What C# fills in
    // for what was left out is a constant, worked out at no time in particular.
    static bool Ordered(ImmutableArray<IArgumentOperation> arguments)
    {
        var written = arguments.Where(a => a.ArgumentKind != ArgumentKind.DefaultValue).Select(a => a.Parameter?.Ordinal ?? -1).ToList();
        return written.Zip(written.Skip(1), (one, next) => one < next).All(rising => rising);
    }

    // `throw new X(...)` of an exception given values Fusion has.
    IObjectCreationOperation? Said(IOperation? exception) => exception switch
    {
        IConversionOperation { OperatorMethod: null } conversion => Said(conversion.Operand),
        IObjectCreationOperation { Initializer: null } made when made.Arguments.All(a => a.Value.ConstantValue.HasValue || Value(a.Value.Type) != null) => made,
        _ => null,
    };

    // Whether it calls, makes and writes nothing but what `a = b = c` itself writes.
    static bool Calm(IOperation op) => Idle(op) || (op is ISimpleAssignmentOperation { IsRef: false } inner && Idle(inner.Target) && Calm(inner.Value));

    // `a = b` and `a += b` used as a value: written, and what was written. C# finds the
    // place, then works the value out, then writes: here the place is found as it is
    // written, which is the same when finding it works nothing out (a name, a struct's
    // field in one), or when neither the place nor the value calls, makes or writes.
    string? Assigned(IAssignmentOperation assignment)
    {
        // `d[key] = value` as a value: the dictionary, the key and the value in the order
        // written, the key added or its value written over, and what was put (`KeyedSet`).
        if (assignment.Target is IPropertyReferenceOperation { Property.IsIndexer: true, Instance: IOperation on, Arguments: { Length: 1 } at } && IsDictionary(on.Type))
        {
            if (assignment is not ISimpleAssignmentOperation { IsRef: false } || Value(assignment.Type) is not string held) return null;
            if (Fused(assignment, on.Type) is not INamedTypeSymbol fused) return "()";
            var first = new List<string>();
            var (dictionary, put) = Asked(on, first, at[0].Value, assignment.Value);
            string value = Temp("given");
            return $"(seq {held} ({string.Concat(first.Select(one => one + " "))}(let {line} {value} {held} {put[1]}) (do {line} (call {Fn(fused, "Insert", 3)} (nonnull {dictionary}) {put[0]} (local {value}) (bool 1)))) (local {value}))";
        }
        if (Value(assignment.Type) is not string kind || !(QuietPlace(assignment.Target) || (Idle(assignment.Target) && Calm(assignment.Value)))) return null;
        switch (assignment)
        {
            case ISimpleAssignmentOperation { IsRef: false }:
                string given = Temp("given");
                // A name the place is found by that the value writes is read first, as C# reads it.
                (string found, string place) = Stirring(assignment.Target) ? Holding(() => Place(assignment.Target, true)) : ("", Place(assignment.Target, false));
                return $"(seq {kind} ({found}(let {line} {given} {kind} {Expression(assignment.Value)}) (set {line} {place} (local {given}))) (local {given}))";
            case ICompoundAssignmentOperation { IsChecked: false, OperatorMethod: null } compound when compound.InConversion.IsIdentity && compound.OutConversion.IsIdentity && Number(compound.Type) != null && QuietPlace(compound.Target):
                string target = Place(compound.Target, false);
                return $"(seq {kind} ((set {line} {target} {Binary(compound, compound.OperatorKind, compound.Target.Type, target, Expression(compound.Value))})) {target})";
            default:
                return null;
        }
    }

    // Where `one` first is in a list or an array, or -1; or whether it is there. .NET
    // compares whole numbers as they are and strings by what they say. A `float` is not
    // taken: .NET finds a not-a-number there, which `==` does not.
    string? Sought(IOperation all, IOperation one, bool whether)
    {
        ITypeSymbol? element = ElementOf(all.Type);
        string? kind = Value(element), held = Value(all.Type);
        // An object of the script's own whose class does not say what equal is: .NET's
        // default comparer then asks whether it is the same one (`Compared`, `Fusion.Heap.cs`).
        bool ofObjects = Own(element) && !Equated(element!);
        if (kind == null || held == null || !(Number(element) is "i32" or "u32" or "i64" or "u64" or "char" || IsText(element) || ofObjects)) return null;
        string list = Temp("sought"), wanted = Temp("sought"), found = Temp("sought"), at = Temp("sought");
        string here = $"(index (local {list}) (local {at}))";
        string same = IsText(element) ? $"(call frost.text.same {here} (local {wanted}))" : ofObjects ? $"(same {here} (local {wanted}))" : $"(bin eq {kind} {here} (local {wanted}))";
        string walk = $"(let {line} {list} {held} {Expression(all)}) (let {line} {wanted} {kind} {Converted(one, element!)}) (let {line} {found} i32 (i32 -1)) (let {line} {at} i32 (i32 0))"
            + $" (while {line} (andalso (bin lt i32 (local {found}) (i32 0)) (bin lt i32 (local {at}) (length (local {list})))) (if {line} {same} ((set {line} (local {found}) (local {at}))) ()) (set {line} (local {at}) (bin add i32 (local {at}) (i32 1))))";
        return whether ? $"(seq bool ({walk}) (bin ge i32 (local {found}) (i32 0)))" : $"(seq i32 ({walk}) (local {found}))";
    }

    // Whether a class, or one above it, says what equal is: its own `Equals` or an
    // `IEquatable<T>`, which .NET's default comparer would ask.
    static bool Equated(ITypeSymbol type)
    {
        if (type.AllInterfaces.Any(i => i.Name == "IEquatable")) return true;
        for (INamedTypeSymbol? at = Bind(type) as INamedTypeSymbol; at != null && at.SpecialType != SpecialType.System_Object; at = at.BaseType)
            if (at.GetMembers("Equals").Any(m => m is IMethodSymbol { IsOverride: true })) return true;
        return false;
    }

    // A parameter taken by `in`: a value the method looks at and cannot write.
    bool Shown(IParameterSymbol parameter) => parameter.RefKind == RefKind.In && !IsState(parameter.Type) && !IsColumns(parameter.Type) && !IsBundle(parameter.Type);


    // Whether what is handed by `in` is a place C# hands on as it is (a name, a field, an
    // element), not a value it works out and keeps for the call.
    static bool Stands(IOperation op) => Bare(op) switch
    {
        ILocalReferenceOperation or IParameterReferenceOperation or IFieldReferenceOperation or IArrayElementReferenceOperation or IInstanceReferenceOperation => true,
        IPropertyReferenceOperation { Property: { ReturnsByRef: true } or { ReturnsByRefReadonly: true } } => true,
        IInvocationOperation { TargetMethod: { ReturnsByRef: true } or { ReturnsByRefReadonly: true } } => true,
        _ => false,
    };

    bool Looked(IArgumentOperation argument) => argument.Parameter is IParameterSymbol to && Shown(to) && Stands(argument.Value);

    // The caller's own name a place is in, when nothing but the caller can reach it: a
    // local or a parameter, or a field of a struct so named.
    static ISymbol? Mine(IOperation op) => Bare(op) switch
    {
        ILocalReferenceOperation { Local: { RefKind: RefKind.None } local } => local,
        IParameterReferenceOperation { Parameter: var parameter } => parameter,
        IFieldReferenceOperation { Instance: IOperation holder } when holder.Type is { IsValueType: true } => Mine(holder),
        _ => null,
    };

    // An element of an array, or a field of a struct in one: handed by `in`, its place is
    // found in its turn, and what is there read when the call is made (`Unwritten`).
    bool InElement(IOperation op)
    {
        while (Bare(op) is IFieldReferenceOperation { Instance: IOperation holder } && IsValue(holder.Type)) op = holder;
        return Bare(op) is IArrayElementReferenceOperation element && (element.Indices.Length == 1 || Standing(element));
    }

    // The path of a place in what the script keeps (`g.Spot.X`), a `ref` local bound to one
    // read as where it is bound; none for any other place.
    string? KeptPath(IOperation op)
    {
        op = Bare(op);
        if (op is IFieldReferenceOperation { Instance: IOperation holder, Field: var field } && (IsValue(holder.Type) || IsState(holder.Type)))
            return KeptPath(holder) is string above ? above + "." + field.Name : null;
        if (op is IParameterReferenceOperation { Parameter: { RefKind: RefKind.Ref } lent } && IsState(lent.Type)) return lent.Name;
        if (op is ILocalReferenceOperation { Local: { RefKind: RefKind.Ref } bound } && Owned.Declared(bound).FirstOrDefault()?.GetSyntax() is VariableDeclaratorSyntax { Initializer.Value: RefExpressionSyntax { Expression: var start } } declared
            && Owned.Model(model.Compilation, declared.SyntaxTree).GetOperation(start) is IOperation found)
            return KeptPath(found);
        return null;
    }

    // Whether two places of what is kept overlap: one is the other, or holds it.
    static bool Overlap(string one, string other) => one == other || one.StartsWith(other + ".") || other.StartsWith(one + ".");

    // What the script keeps, when `op` is a field of it, or a `ref` local bound to one where
    // it is declared (Fusion has no `ref` local given another place later).
    IParameterSymbol? KeptPlace(IOperation op)
    {
        op = Bare(op);
        while (op is IFieldReferenceOperation { Instance: IOperation holder } && IsValue(holder.Type)) op = holder;
        if (op is IFieldReferenceOperation { Instance: IParameterReferenceOperation { Parameter: { RefKind: RefKind.Ref } lent } } && IsState(lent.Type)) return lent;
        if (op is ILocalReferenceOperation { Local: { RefKind: RefKind.Ref } bound } && Owned.Declared(bound).FirstOrDefault()?.GetSyntax() is VariableDeclaratorSyntax { Initializer.Value: RefExpressionSyntax { Expression: var start } } declared
            && Owned.Model(model.Compilation, declared.SyntaxTree).GetOperation(start) is IOperation found)
            return KeptPlace(found);
        return null;
    }

    // Why a place may not be handed by `in`; none when a copy of it is the same.
    string? Shows(IArgumentOperation argument, ImmutableArray<IArgumentOperation> arguments, IMethodSymbol method, IOperation? instance)
    {
        // A constant, and a field never written once its class has begun, is always the same.
        if (Bare(argument.Value) is IFieldReferenceOperation { Instance: null, Field: { IsReadOnly: true } or { IsConst: true } }) return null;
        ISymbol? own = Mine(argument.Value);
        if (own is IParameterSymbol { RefKind: RefKind.Ref } lent && !Handed(lent)) own = null;
        if (own == null && InElement(argument.Value)) return Unwritten(method, argument.Value, instance);
        // A field of what the script keeps, or a `ref` local bound to one: only a method handed
        // what is kept can reach it, so it is the same unless this call hands that too.
        if (own == null && KeptPlace(argument.Value) is IParameterSymbol keeper)
            return arguments.Any(other => Bare(other.Value) is IParameterReferenceOperation whole && SymbolEqualityComparer.Default.Equals(whole.Parameter, keeper))
                ? $"handing by `in` a field of what the script keeps to a call that is handed what is kept too (the method would see the field change as it writes it, and Fusion hands it a copy)" : null;
        if (own == null) return "handing by `in` what is not a local or a value worked out for the call (the method would see an element, an object's field or a static field change while it runs, and Fusion hands it a copy)";
        if (arguments.Any(other => other != argument && other.Parameter is { RefKind: RefKind.Ref or RefKind.Out } && SymbolEqualityComparer.Default.Equals(Mine(other.Value), own)))
            return "handing one local to one call by `in` and by `ref` or `out` (the method would see through the one what it writes through the other)";
        // A function inside the method that shares the local may run while the method does
        // (handed to it, kept from before, or the method itself), and write it.
        if (boxedNow != null && boxedNow.Contains(own))
            return "handing by `in` a local that a function inside the method writes, or keeps to read later (the method would see what the function writes while it runs, and Fusion hands it a copy: hand it by value, or a copy of it in another local)";
        // A struct's method that changes the struct, handed a field of that struct.
        if (instance != null && Changes(method) && SymbolEqualityComparer.Default.Equals(Mine(instance), own))
            return "handing by `in` a field of the struct the method is called on, to a method that changes the struct (the method would see the field change as it writes it, and Fusion hands it a copy)";
        return null;
    }
}
