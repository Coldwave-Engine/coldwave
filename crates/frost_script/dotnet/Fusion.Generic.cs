// Fusion, generics: a method or a type of the script's with type parameters is written once
// for each list of types it is used with, as an ahead-of-time compiler does when it sees the
// whole program (a closed world). The definition itself is never written: each use found in
// what is walked (`Max<int>(...)`, `new Pool<Pt>()`, a field of type `Pair<float>`) is an
// instance, walked as a method of its own with every type parameter bound to its type, and
// named after them: `util_max<i32>`, `(class Pool<Pt> ...)`, `(struct Pair<f32> ...)`.
//
// While an instance is walked, every question the walk asks of a type is asked of the type
// bound to it (`Bind`), so `T` is `int` all the way down: its operators, its zero, whether it
// lives in the step's arena. A call through a constraint (`x.CompareTo(y)` where
// `T : IComparable<T>`) is a call of the bound type's own method, which is known; for a
// number it is written out. The operators of .NET's generic maths (`T : INumber<T>`, `a + b`,
// `T.Zero`) are the number's own. See `Fusion.Walk.cs`.
using System;
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    // The types bound to the type parameters of the instance being walked, and the
    // compilation that makes an array of a bound type. Static because the questions asked of
    // types are; one walk runs on one thread.
    [ThreadStatic] static Dictionary<ITypeParameterSymbol, ITypeSymbol>? binding;
    [ThreadStatic] static Compilation? binder;

    // How deep an instance may be made of instances (`Deep<List<List<...<T>>>>`): one that
    // makes ever more types of itself is refused here, where .NET would make them at run time.
    const int Deepest = 8;

    // The instances found and not yet walked, and every one found.
    readonly Queue<ISymbol> pending = new Queue<ISymbol>();
    readonly HashSet<ISymbol> instances = new HashSet<ISymbol>(SymbolEqualityComparer.Default);
    // The type whose members are being walked as an instance, when one is.
    INamedTypeSymbol? within;

    /// The type with every type parameter in it replaced by what it is bound to.
    static ITypeSymbol? Bind(ITypeSymbol? type)
    {
        if (type == null) return null;
        if (binding != null)
            switch (type)
            {
                case ITypeParameterSymbol parameter:
                    return binding.TryGetValue(parameter, out ITypeSymbol? bound) ? bound : type;
                case IArrayTypeSymbol array when binder != null:
                    ITypeSymbol element = Bind(array.ElementType)!;
                    return SymbolEqualityComparer.Default.Equals(element, array.ElementType) ? array : binder.CreateArrayTypeSymbol(element, array.Rank);
                case INamedTypeSymbol named when Open(named):
                    INamedTypeSymbol? outer = named.ContainingType == null ? null : Bind(named.ContainingType) as INamedTypeSymbol;
                    INamedTypeSymbol made = outer == null || SymbolEqualityComparer.Default.Equals(outer, named.ContainingType) ? named.OriginalDefinition
                        : outer.GetTypeMembers(named.Name, named.Arity).First();
                    type = named.Arity == 0 ? made : made.Construct(named.TypeArguments.Select(a => Bind(a)!).ToArray());
                    break;
            }
        type = Behind(type) ?? type;
        return Dictionary(type) ?? Builder(type) ?? Grid(type) ?? type;
    }

    /// The method as it is in the instance being walked: its type's and its own type
    /// parameters bound.
    static IMethodSymbol BindMethod(IMethodSymbol method)
    {
        if (binding == null || (!Open(method.ContainingType) && !method.TypeArguments.Any(Open))) return method;
        var type = (INamedTypeSymbol)Bind(method.ContainingType)!;
        IMethodSymbol inType = SymbolEqualityComparer.Default.Equals(type, method.ContainingType) ? method
            : type.GetMembers(method.Name).OfType<IMethodSymbol>().First(m => SymbolEqualityComparer.Default.Equals(m.OriginalDefinition, method.OriginalDefinition));
        if (!method.IsGenericMethod) return inType;
        return inType.ConstructedFrom.Construct(method.TypeArguments.Select(a => Bind(a)!).ToArray());
    }

    // Whether a type still names a type parameter somewhere in it.
    static bool Open(ITypeSymbol? type) => type switch
    {
        ITypeParameterSymbol => true,
        IArrayTypeSymbol array => Open(array.ElementType),
        INamedTypeSymbol named => named.TypeArguments.Any(Open) || Open(named.ContainingType),
        _ => false,
    };

    // Whether a method is one of an instance: it has type parameters, or its type has.
    static bool Generic(IMethodSymbol method) => method.IsGenericMethod || Generic(method.ContainingType);
    static bool Generic(ITypeSymbol? type) => type is INamedTypeSymbol named && (named.IsGenericType || Generic(named.ContainingType));

    // How deep an instance's types are made of others.
    static int Depth(ITypeSymbol type) => type switch
    {
        IArrayTypeSymbol array => 1 + Depth(array.ElementType),
        INamedTypeSymbol named => 1 + named.TypeArguments.Select(Depth).DefaultIfEmpty(0).Max(),
        _ => 0,
    };

    // A type as the trees name it, its type arguments in angle brackets: `Pair<f32>`, `Pool<Pt>`.
    // A `byte` and an `enum` are named as themselves, not as the number the trees keep them
    // in: `Order<byte>` and `Order<uint>` are two instances whose code differs (a `byte`'s
    // `CompareTo`, its sums past 255), and two functions of one name would be one.
    static string Spelled(ITypeSymbol type)
    {
        type = Bind(type)!;
        if (type.SpecialType == SpecialType.System_Byte) return "u8";
        if (type.TypeKind == TypeKind.Enum) return Named(type);
        if (Number(type) is string number) return number;
        if (IsText(type)) return "str";
        if (IsRandom(type)) return "frost.Random";
        if (type is IArrayTypeSymbol array) return Spelled(array.ElementType) + "[]";
        if (Collection(type) is string kind) return Spelled(ElementOf(type)!) + (kind == "List" ? "[+]" : "[:]");
        if (type is INamedTypeSymbol { IsTupleType: true } tuple) return Closed($"T{tuple.TupleElements.Length}." + string.Join(".", tuple.TupleElements.Select(e => Spelled(e.Type))));
        if (Nullable(type)) return Closed("N." + Spelled(((INamedTypeSymbol)type).TypeArguments[0]));
        return Named(type) + Arguments(type);
    }

    // `<i32,Pt>` of a type made of a generic one, every type it is in included; nothing for another.
    static string Arguments(ITypeSymbol type)
    {
        var all = new List<ITypeSymbol>();
        for (INamedTypeSymbol? at = type as INamedTypeSymbol; at != null; at = at.ContainingType) all.InsertRange(0, at.TypeArguments);
        return all.Count == 0 ? "" : "<" + string.Join(",", all.Select(Spelled)) + ">";
    }

    // What each type parameter of an instance stands for: its type's, the types it is in, its own.
    static Dictionary<ITypeParameterSymbol, ITypeSymbol> BoundTypes(ISymbol instance)
    {
        var bound = new Dictionary<ITypeParameterSymbol, ITypeSymbol>(SymbolEqualityComparer.Default);
        INamedTypeSymbol? type = instance as INamedTypeSymbol ?? instance.ContainingType;
        for (INamedTypeSymbol? at = type; at != null; at = at.ContainingType)
            for (int i = 0; i < at.TypeArguments.Length; i++) bound[at.OriginalDefinition.TypeParameters[i]] = at.TypeArguments[i];
        if (instance is IMethodSymbol { IsGenericMethod: true } method)
            for (int i = 0; i < method.TypeArguments.Length; i++) bound[method.OriginalDefinition.TypeParameters[i]] = method.TypeArguments[i];
        return bound;
    }

    // An instance met where it is used: walked later, once. A method of a type that is an
    // instance comes with its type's instance; only a method with type parameters of its
    // own is an instance alone.
    void Instance(ISymbol instance, IOperation? at = null)
    {
        if (instance is IMethodSymbol { IsGenericMethod: false } inType) instance = inType.ContainingType;
        if (instance is INamedTypeSymbol type && !Generic(type) && !IsFusedTable(type) && !IsFusedSorted(type)) return;
        if (!instances.Add(instance)) return;
        var arguments = instance is IMethodSymbol method ? method.TypeArguments.Concat(method.ContainingType.TypeArguments) : ((INamedTypeSymbol)instance).TypeArguments;
        if (arguments.Any(a => Open(a) || Depth(a) > Deepest))
        {
            if (at != null) Refuse(at, $"a generic that makes ever more types of itself (`{instance.ToDisplayString()}`)");
            return;
        }
        pending.Enqueue(instance);
    }

    /// For a walk of one file (the analyzer's): the instances other files make of the
    /// generics this file declares, so that what one has outside Fusion is said here too.
    public void Elsewhere()
    {
        var declared = new HashSet<ISymbol>(SymbolEqualityComparer.Default);
        foreach (TypeDeclarationSyntax type in model.SyntaxTree.GetRoot().DescendantNodes().OfType<TypeDeclarationSyntax>())
        {
            if (model.GetDeclaredSymbol(type) is not INamedTypeSymbol named || !IsFusion(named)) continue;
            if (named.IsGenericType) declared.Add(named);
            foreach (IMethodSymbol method in named.GetMembers().OfType<IMethodSymbol>().Where(m => m.IsGenericMethod)) declared.Add(method);
        }
        if (declared.Count == 0) return;
        var names = new HashSet<string>(declared.Select(d => d.Name));
        foreach (SyntaxTree tree in model.Compilation.SyntaxTrees.Where(t => t != model.SyntaxTree && !Owned.Written(t)))
        {
            SemanticModel other = Owned.Model(model.Compilation, tree);
            foreach (SimpleNameSyntax name in tree.GetRoot().DescendantNodes().OfType<SimpleNameSyntax>().Where(n => names.Contains(n.Identifier.Text)))
            {
                ISymbol? used = other.GetSymbolInfo(name).Symbol ?? other.GetTypeInfo(name).Type;
                if (used is IMethodSymbol { MethodKind: MethodKind.Constructor } made) used = made.ContainingType;
                bool closed = used switch
                {
                    IMethodSymbol method => !method.TypeArguments.Any(Open) && !Open(method.ContainingType),
                    INamedTypeSymbol type => !Open(type),
                    _ => false,
                };
                if (closed && declared.Contains(used!.OriginalDefinition)) Instance(used!);
            }
        }
    }

    // Every instance found, walked; walking one may find more. The types of the fields of
    // the structs and classes used are asked for too, so that an instance only a field names
    // is walked.
    void Instances()
    {
        while (true)
        {
            while (pending.Count > 0) Walked(pending.Dequeue());
            foreach (INamedTypeSymbol type in structs.ToList())
                foreach (IFieldSymbol field in Fields(type)) Value(field.Type);
            if (pending.Count == 0 && !Lending()) return;
        }
    }

    // One instance, walked from its definition's syntax with its type parameters bound.
    void Walked(ISymbol instance)
    {
        var (outerModel, outerWritten, outerWithin, outerBinding) = (model, written, within, binding);
        binding = BoundTypes(instance);
        try
        {
            if (instance is INamedTypeSymbol type)
            {
                within = type;
                foreach (SyntaxReference reference in Owned.Declared(type.OriginalDefinition))
                {
                    At(reference.SyntaxTree);
                    if (reference.GetSyntax() is TypeDeclarationSyntax declared) Class(declared);
                }
                return;
            }
            var method = (IMethodSymbol)instance;
            within = null;
            SyntaxNode? syntax = Owned.Declared(method.OriginalDefinition).FirstOrDefault()?.GetSyntax();
            if (syntax is not MethodDeclarationSyntax declaration) return;
            At(declaration.SyntaxTree);
            Method(method, declaration, declaration.Identifier.GetLocation(), IsFusion(method.ContainingType));
        }
        finally
        {
            (model, written, within, binding) = (outerModel, outerWritten, outerWithin, outerBinding);
        }
    }

    // The file a definition is in becomes the one being walked.
    void At(SyntaxTree tree)
    {
        if (tree != model.SyntaxTree) model = Owned.Model(model.Compilation, tree);
        written = Owned.Written(tree);
    }

    // A member of a type, as it is in the instance being walked.
    T In<T>(T declared) where T : ISymbol => within == null ? declared
        : within.GetMembers(declared.Name).OfType<T>().FirstOrDefault(m => SymbolEqualityComparer.Default.Equals(m.OriginalDefinition, declared)) ?? declared;

    // Expressions an instance has that a method with no type parameters does not: the
    // operators of generic maths on a number, `T.Zero` and `T.One`, and a call through a
    // constraint. Nothing outside an instance.
    string? Bound(IOperation op)
    {
        // A number's own `CompareTo`, `Equals` and `GetHashCode`, in any method.
        if (op is IInvocationOperation { Instance: IOperation number, TargetMethod: { Name: "CompareTo" or "Equals" or "GetHashCode", ContainingType.SpecialType: not SpecialType.None } own } asked
            && Number(number.Type) != null && Numbers(asked, own, Bind(number.Type)!) is string written) return written;
        if (binding == null) return null;
        switch (op)
        {
            // Inside `checked` generic maths throws as any arithmetic does: refused as it is.
            case IBinaryOperation { IsChecked: true, OperatorMethod: { IsStatic: true, ContainingType.TypeKind: TypeKind.Interface } }:
            case IUnaryOperation { IsChecked: true, OperatorMethod: { IsStatic: true, ContainingType.TypeKind: TypeKind.Interface } }:
                return Refuse(op, Checked);
            case IBinaryOperation { OperatorMethod: { IsStatic: true, ContainingType.TypeKind: TypeKind.Interface } } binary when Number(binary.LeftOperand.Type) is string && Number(binary.RightOperand.Type) == Number(binary.LeftOperand.Type):
                return Binary(binary, binary.OperatorKind, binary.LeftOperand.Type, Expression(binary.LeftOperand), Expression(binary.RightOperand));
            case IUnaryOperation { OperatorKind: UnaryOperatorKind.Minus, OperatorMethod: { IsStatic: true, ContainingType.TypeKind: TypeKind.Interface } } minus when Number(minus.Operand.Type) is string type && type != "bool":
                return Cut(minus.Type, $"(neg {type} {Expression(minus.Operand)})");
            case IPropertyReferenceOperation { Instance: null, Property: { IsStatic: true, Name: "Zero" or "One", ContainingType.TypeKind: TypeKind.Interface } } unit when Number(unit.Type) is string type && type is not ("bool" or "char"):
                return unit.Property.Name == "Zero" ? Zero(unit.Type!) : Literal(Convert.ChangeType(1, Clr(type)), type);
            // `typeof(T) == typeof(int)`: known in the instance, so an arm for one type costs the others nothing.
            case IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals, LeftOperand: ITypeOfOperation one, RightOperand: ITypeOfOperation other } same when !Open(Bind(one.TypeOperand)) && !Open(Bind(other.TypeOperand)):
                return SymbolEqualityComparer.Default.Equals(Bind(one.TypeOperand), Bind(other.TypeOperand)) == (same.OperatorKind == BinaryOperatorKind.Equals) ? "(bool 1)" : "(bool 0)";
            case IInvocationOperation { Instance: IOperation { Type: ITypeParameterSymbol } receiver } call:
                return Constrained(call, receiver);
            default:
                return null;
        }
    }

    // `total += x` and `x++` of generic maths, on a number: the number's own.
    bool BoundSet(IOperation op)
    {
        if (binding == null) return false;
        switch (op)
        {
            case ICompoundAssignmentOperation { IsChecked: false, OperatorMethod: { IsStatic: true, ContainingType.TypeKind: TypeKind.Interface } } compound when Number(compound.Target.Type) is string type && Number(compound.Value.Type) == type:
                string target = Place(compound.Target, true);
                Line($"(set {line} {target} {Binary(compound, compound.OperatorKind, compound.Target.Type, target, Expression(compound.Value))})");
                return true;
            case IIncrementOrDecrementOperation { IsChecked: false, OperatorMethod: { IsStatic: true, ContainingType.TypeKind: TypeKind.Interface } } step when Number(step.Target.Type) is string type && type is not ("bool" or "char"):
                string stepped = Place(step.Target, true);
                string one = Literal(Convert.ChangeType(1, Clr(type)), type);
                Line($"(set {line} {stepped} {Binary(step, step.Kind == OperationKind.Increment ? BinaryOperatorKind.Add : BinaryOperatorKind.Subtract, step.Target.Type, stepped, one)})");
                return true;
            default:
                return false;
        }
    }

    static Type Clr(string number) => number switch
    {
        "i32" => typeof(int),
        "u32" => typeof(uint),
        "i64" => typeof(long),
        "u64" => typeof(ulong),
        "f32" => typeof(float),
        _ => typeof(double),
    };

    // `x.M(...)` where `x` is of a type parameter: the method of the type bound to it, the
    // script's own when it is the script's, or a number's `CompareTo`, `Equals` and
    // `GetHashCode`, written out as .NET has them.
    string? Constrained(IInvocationOperation call, IOperation receiver)
    {
        ITypeSymbol? type = Bind(receiver.Type);
        IMethodSymbol target = BindMethod(call.TargetMethod);
        if (type == null) return null;
        IMethodSymbol? method = target.ContainingType.TypeKind == TypeKind.Interface
            ? type.FindImplementationForInterfaceMember(target) as IMethodSymbol
            : target.IsVirtual || target.IsOverride || target.IsAbstract ? Overriding(type, target) : target;
        if (method == null) return null;
        // An object bound to the type may be of a class below it that has the interface's
        // method anew: which runs is chosen while the step runs, as for any call of an interface's.
        if (IsObject(type) && !Generic(type) && target.ContainingType.TypeKind == TypeKind.Interface && !Overridable(method)) return Call(call, target, receiver, call.Arguments);
        if (Ours(method)) return Call(call, method, receiver, call.Arguments);
        return Numbers(call, method, type) ?? KeyOf(call, method, type) ?? Refuse(call, $"calling `{method.ContainingType.ToDisplayString()}.{method.Name}` through a constraint of `{receiver.Type?.ToDisplayString()}`");
    }

    // The method of `type` that overrides `virtual`, or `virtual` itself.
    static IMethodSymbol Overriding(ITypeSymbol type, IMethodSymbol virtualOne)
    {
        for (ITypeSymbol? at = type; at != null; at = at.BaseType)
            foreach (IMethodSymbol one in at.GetMembers(virtualOne.Name).OfType<IMethodSymbol>())
                for (IMethodSymbol? over = one; over != null; over = over.OverriddenMethod)
                    if (SymbolEqualityComparer.Default.Equals(over.OriginalDefinition, virtualOne.OriginalDefinition)) return one;
        return virtualOne;
    }

    // A number's `CompareTo` and `Equals` of its own type, and `GetHashCode` of a whole
    // number, as .NET gives them: a float that is not a number is below every other and
    // equal to itself, and `CompareTo` gives -1, 0 or 1 but for a `char` and a `byte`. A string's `Equals`, character by character. The engine's own C#
    // (only it) may ask a string's `GetHashCode`: .NET's differs on every run, so a script
    // that read it would be another game each time it is played.
    string? Numbers(IInvocationOperation call, IMethodSymbol method, ITypeSymbol type)
    {
        string? number = Number(type);
        var given = call.Arguments.Select(a => a.Value).ToList();
        if (IsText(type) && method.Name == "Equals" && given.Count == 1 && IsText(given[0].Type))
            return $"(call frost.text.same (nonnull {Expression(call.Instance!)}) {Expression(given[0])})";
        if (IsText(type) && method.Name == "GetHashCode" && given.Count == 0 && written)
            return TextHash(Expression(call.Instance!));
        if (number == null) return null;
        string self = Temp("self");
        if (method.Name == "GetHashCode" && given.Count == 0)
        {
            string of = Expression(call.Instance!);
            return number switch
            {
                "i32" => of,
                "u32" => $"(conv u32 i32 {of})",
                // A `char`'s is its unit in both halves.
                "char" => $"(seq i32 ((let {line} {self} i32 (conv char i32 {of}))) (bin or i32 (local {self}) (bin shl i32 (local {self}) (i32 16))))",
                "bool" => $"(if i32 {of} (i32 1) (i32 0))",
                "i64" or "u64" => $"(seq i32 ((let {line} {self} {number} {of})) (conv i64 i32 (bin xor i64 (local {self}) (bin shr i64 (local {self}) (i64 32)))))",
                _ => null,
            };
        }
        if (given.Count != 1 || Number(given[0].Type) != number || method.Name is not ("CompareTo" or "Equals")) return null;
        string other = Temp("other");
        string a = $"(local {self})", b = $"(local {other})";
        string both = $"(let {line} {self} {number} {Expression(call.Instance!)}) (let {line} {other} {number} {Expression(given[0])})";
        bool floating = number is "f32" or "f64";
        if (method.Name == "Equals")
            return $"(seq bool ({both}) {(floating ? $"(orelse (bin eq {number} {a} {b}) (andalso (bin ne {number} {a} {a}) (bin ne {number} {b} {b})))" : $"(bin eq {number} {a} {b})")})";
        if (number == "bool") return $"(seq i32 ({both}) (if i32 (bin eq bool {a} {b}) (i32 0) (if i32 {a} (i32 1) (i32 -1))))";
        // A `char`'s and a `byte`'s `CompareTo` is how far apart the two are, not their order alone.
        if (type.SpecialType is SpecialType.System_Char or SpecialType.System_Byte)
            return $"(seq i32 ({both}) (bin sub i32 (conv {number} i32 {a}) (conv {number} i32 {b})))";
        string ordered = $"(if i32 (bin lt {number} {a} {b}) (i32 -1) (if i32 (bin gt {number} {a} {b}) (i32 1) {{0}}))";
        string rest = floating ? $"(if i32 (bin eq {number} {a} {b}) (i32 0) (if i32 (bin ne {number} {a} {a}) (if i32 (bin ne {number} {b} {b}) (i32 0) (i32 -1)) (i32 1)))" : "(i32 0)";
        return $"(seq i32 ({both}) {ordered.Replace("{0}", rest)})";
    }

    // A string's hash for the engine's own dictionary, the same on every run: every
    // character in turn, times 31.
    string TextHash(string text)
    {
        string held = Temp("text"), hash = Temp("hash"), at = Temp("at");
        return $"(seq i32 ((let {line} {held} str (nonnull {text})) (let {line} {hash} i32 (i32 0)) (for {line} {at} (i32 0) (length (local {held})) (set {line} (local {hash}) (bin add i32 (bin mul i32 (local {hash}) (i32 31)) (conv char i32 (index (local {held}) (local {at})))))) ) (local {hash}))";
    }
}
