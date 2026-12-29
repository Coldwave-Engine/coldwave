// Fusion, .NET's library: what `List<T>`, `Array`, `HashSet<T>` and `System.Math` do that
// Fusion's trees have no form of their own for. Each is the engine's own C#, written in
// what Fusion compiles and made for each type it is used with as any generic of the
// script's is (`Fusion.Generic.cs`), as the dictionary was done (`Fusion.Dictionary.cs`):
// `lib/FusedSort.cs` (.NET's own sort, so that equal items land where .NET puts them),
// `lib/FusedList.cs` and `lib/FusedSet.cs`. A script that uses none of it has none of it.
//
// A method that takes a method (`list.Sort(ByKey)`, `list.RemoveAll(Spent)`) is written
// once for each method it is given: the one given must be a static method of the script's
// named where the call is, so which one runs is known as the script is compiled, and its
// call is a plain call. Handed anything else that is a delegate (a lambda, a function
// inside the method, a delegate kept in a name: `Fusion.Delegate.cs`), the same method of
// the library is written once more taking the delegate as a value (`NAME.called`), and
// calls it through its type's chooser.
//
// `Math.Clamp`, `Math.Sign` and `Math.Min` and `Max` of a `long` are a few comparisons,
// written here, and stop the step where .NET throws (a least above the most; the sign of
// what is not a number). See `Fusion.Walk.cs`.
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    // The end of the name of a method of the library written to take its delegates as values.
    const string Called = ".called";

    // While a method that takes a method is written: the method each such parameter stands for.
    Dictionary<IParameterSymbol, IMethodSymbol>? lent;
    // Those found and not yet written, and the name of every one found.
    readonly Queue<(IMethodSymbol Method, IMethodSymbol[] Given, string Name)> lending = new Queue<(IMethodSymbol, IMethodSymbol[], string)>();
    readonly HashSet<string> lends = new HashSet<string>();

    bool Lent(IParameterSymbol parameter) => lent != null && lent.ContainsKey(parameter.OriginalDefinition);

    // One of the engine's own classes of the library, made for these types; none when the
    // script is compiled without them.
    static INamedTypeSymbol? Lib(string name, params ITypeSymbol[] of)
    {
        INamedTypeSymbol? type = binder?.GetTypeByMetadataName(of.Length == 0 ? "Coldwave." + name : $"Coldwave.{name}`{of.Length}");
        return type == null || of.Length == 0 ? type : type.Construct(of.Select(one => Bind(one)!).ToArray());
    }

    // The function of a method of one of the library's classes that is made for its types, its call counted as this method's.
    string Fn(INamedTypeSymbol? fused, string name, System.Func<IMethodSymbol, bool> which)
    {
        if (fused?.GetMembers(name).OfType<IMethodSymbol>().FirstOrDefault(which) is not IMethodSymbol method) return "()";
        Instance(fused);
        current?.Calls.Add(method);
        return Function(method);
    }

    // The method a value that is a method stands for, when it is known here: a parameter of
    // the library's that stands for one, or a static method of the script's named in place.
    IMethodSymbol? Known(IOperation given)
    {
        if (given is IConversionOperation { OperatorMethod: null } conversion) given = conversion.Operand;
        if (given is IParameterReferenceOperation { Parameter: var parameter } && lent != null && lent.TryGetValue(parameter.OriginalDefinition, out IMethodSymbol? stood)) return stood;
        return given is IDelegateCreationOperation { Target: IMethodReferenceOperation { Instance: null, Method: { IsStatic: true, MethodKind: MethodKind.Ordinary } named } }
            && (Ordinal(named) || (Ours(named) && !Generic(named) && !IsEngine(named) && named.Parameters.All(p => p.RefKind == RefKind.None && Value(p.Type) != null))) ? named : null;
    }

    // `string.CompareOrdinal(a, b)`: the one method of .NET's a sort may be handed, the engine's own text's.
    static bool Ordinal(IMethodSymbol method) => method is { Name: "CompareOrdinal", Parameters.Length: 2, ContainingType.SpecialType: SpecialType.System_String };

    // One of the library's methods that take a method, written for the methods given: its
    // name, with those methods' after it. None, refused, when one given is not known here.
    string? Lend(string what, IMethodSymbol method, IEnumerable<IOperation> takes)
    {
        var stood = new List<IMethodSymbol>();
        var all = takes.ToList();
        // Not all known here: each is a delegate, handed as a value.
        if (all.Any(taken => Known(taken) == null))
        {
            foreach (IOperation taken in all)
                if (Delegate(taken.Type) == null)
                {
                    Refuse(taken, $"what {what} is handed, a delegate of type `{taken.Type?.ToDisplayString()}` (its function takes or gives what is not a value)");
                    return null;
                }
            string called = Function(method) + Called;
            if (lends.Add(called)) lending.Enqueue((method, System.Array.Empty<IMethodSymbol>(), called));
            return called;
        }
        foreach (IOperation taken in all)
        {
            IMethodSymbol known = Known(taken)!;
            stood.Add(known);
            if (!Ordinal(known)) current?.Calls.Add(known);
        }
        return Stood(method, stood);
    }

    // One of the library's methods that take a method, written for these methods.
    string Stood(IMethodSymbol method, List<IMethodSymbol> stood)
    {
        string name = Function(method) + string.Concat(stood.Select(one => "." + Function(one)));
        if (lends.Add(name)) lending.Enqueue((method, stood.ToArray(), name));
        return name;
    }

    // `list.Sort()` and `Array.Sort(array)` of strings: C# says by the strings' `CompareTo`,
    // a culture's rules, and the engine's .NET has no culture, so the order is
    // the code units', which is the sort by `string.CompareOrdinal`. Two strings it finds
    // equal are the same text, so where .NET's own sort leaves them is not seen.
    string? ByUnits(IInvocationOperation call, string name, ITypeSymbol element, List<string> lets, List<string> all)
    {
        if (Lib("FusedSort")?.GetMembers(name).OfType<IMethodSymbol>().FirstOrDefault() is not IMethodSymbol method) return null;
        if (binder?.GetSpecialType(SpecialType.System_String).GetMembers("CompareOrdinal").OfType<IMethodSymbol>().FirstOrDefault(Ordinal) is not IMethodSymbol ordinal) return null;
        return Held(call, lets, Stood(method.Construct(Bind(element)!), new List<IMethodSymbol> { ordinal }), all, true, true);
    }

    /// Every method that takes a method, written for what it was given; whether any was.
    bool Lending()
    {
        if (lending.Count == 0) return false;
        while (lending.Count > 0)
        {
            var (method, stood, name) = lending.Dequeue();
            if (Owned.Declared(method.OriginalDefinition).FirstOrDefault()?.GetSyntax() is not MethodDeclarationSyntax declaration) continue;
            var outer = (model, written, within, binding, lent, current);
            binding = BoundTypes(method);
            within = null;
            lent = new Dictionary<IParameterSymbol, IMethodSymbol>(SymbolEqualityComparer.Default);
            if (stood.Length > 0)
                foreach (var (parameter, at) in method.OriginalDefinition.Parameters.Where(p => IsDelegate(p.Type)).Select((p, at) => (p, at))) lent[parameter] = stood[at];
            At(declaration.SyntaxTree);
            var verdict = new Verdict(method, name, true, declaration.Identifier.GetLocation());
            int start = code.Length;
            current = verdict;
            Body(method, declaration, verdict.Where);
            string head = $"(fn {Function(method)} ", text = code.ToString(start, code.Length - start);
            verdict.Text = text.StartsWith(head) ? $"(fn {name} " + text.Substring(head.Length) : text;
            code.Length = start;
            Verdicts.Add(verdict);
            (model, written, within, binding, lent, current) = outer;
        }
        return true;
    }

    // What a call is given, in the order its method takes it; none when it names them in another.
    static List<IOperation>? Taken(IInvocationOperation call)
        => call.Arguments.Select((a, at) => a.ArgumentKind == ArgumentKind.Explicit && a.Parameter?.Ordinal == at).All(same => same) ? call.Arguments.Select(a => Bared(a.Value)).ToList() : null;

    // A value under the conversion C# writes of an array or a list to what both are (`Array`, `IEnumerable<T>`).
    static IOperation Bared(IOperation op) => op is IConversionOperation { OperatorMethod: null, IsImplicit: true } conversion && (conversion.Operand.Type is IArrayTypeSymbol || Collection(conversion.Operand.Type) != null) ? conversion.Operand : op;

    // Expressions of .NET's library; none for anything else.
    string? Library(IOperation op)
    {
        switch (op)
        {
            // A method the library was handed, called: the method it stands for.
            case IInvocationOperation { TargetMethod.MethodKind: MethodKind.DelegateInvoke, Instance: IParameterReferenceOperation { Parameter: var parameter } } call when Lent(parameter):
                IMethodSymbol stands = lent![parameter.OriginalDefinition];
                return Ordinal(stands) ? $"(call frost.text.order{string.Concat(call.Arguments.Select(a => " " + Expression(a.Value)))})" : Call(op, stands, null, call.Arguments);
            // The library's own call of one of its methods that take a method: handed on.
            case IInvocationOperation { Instance: null } call when written && IsFusion(call.TargetMethod.ContainingType) && call.TargetMethod.Parameters.Any(p => IsDelegate(p.Type)) && Taken(call) is { } given:
                return Lend($"`{call.TargetMethod.Name}`", BindMethod(call.TargetMethod), given.Where(g => IsDelegate(g.Type))) is string lends
                    ? $"(call {lends}{string.Concat(given.Where(g => lends.EndsWith(Called) || !IsDelegate(g.Type)).Select(g => " " + Expression(g)))})" : "()";
            // A list's elements as a span, for the library alone: it is the list's only until the list grows.
            case IInvocationOperation { Instance: null, TargetMethod: { Name: "AsSpan", ContainingType.Name: "CollectionsMarshal" } } call when written && call.Arguments.Length == 1 && Arena(call.Arguments[0].Value.Type) != null:
                return $"(span {Expression(call.Arguments[0].Value)})";
            // `T.IsNaN(x)` of generic maths, on a number: the one value that is not itself.
            case IInvocationOperation { Instance: null, TargetMethod: { Name: "IsNaN", IsStatic: true, ContainingType.TypeKind: TypeKind.Interface } } call when binding != null && call.Arguments.Length == 1 && Number(call.Arguments[0].Value.Type) is "f32" or "f64":
                string asked = Temp("nan"), floating = Number(call.Arguments[0].Value.Type)!;
                return $"(seq bool ((let {line} {asked} {floating} {Expression(call.Arguments[0].Value)})) (bin ne {floating} (local {asked}) (local {asked})))";
            case IInvocationOperation { Instance: IOperation list } call when Collection(list.Type) == "List" && Arena(list.Type) != null:
                return Listed(call, list);
            case IInvocationOperation { Instance: null, TargetMethod: { IsStatic: true, ContainingType.SpecialType: SpecialType.System_Array } } call:
                return Arrayed(call);
            case IInvocationOperation { Instance: null, TargetMethod: var maths } call when IsMaths(maths):
                return Mathed(call);
            default:
                return Sets(op);
        }
    }

    // Which of the library's classes sorts and searches a list or an array of this type by
    // the items' own order, as .NET's own comparer of the type does; none, refused, when
    // Fusion has not that order as .NET has it.
    INamedTypeSymbol? Ordered(IOperation op, ITypeSymbol? element, string what)
    {
        element = Bind(element);
        bool number = element != null && element.TypeKind != TypeKind.Enum && Number(element) != null;
        if (number) return Lib(Number(element) is "f32" or "f64" ? "FusedFloats" : "FusedOrder", element!);
        string why = IsText(element) ? "Fusion sorts a whole list or array of strings, `Sort()` and `Sort(string.CompareOrdinal)`, by the characters as .NET does here; a search or a part of one by a string's own order is not in it yet"
            : element?.TypeKind == TypeKind.Enum ? "an `enum`'s own order is not in Fusion yet: sort the numbers under them, or `Sort(Method)` by a method of the script's"
            : "its items have no order of their own that Fusion has as .NET does: a number, or a struct of the script's with `IComparable<T>` of itself; `Sort(Method)` sorts anything by a method of the script's";
        bool own = IsValue(element) && Value(element) != null && element!.AllInterfaces.FirstOrDefault(face => face.Name == "IComparable" && face.TypeArguments.Length == 1 && SymbolEqualityComparer.Default.Equals(face.TypeArguments[0], element)) is { } comparable
            && element.FindImplementationForInterfaceMember(comparable.GetMembers("CompareTo")[0]) is IMethodSymbol compares && Ours(compares);
        if (own) return Lib("FusedOrder", element!);
        Refuse(op, $"{what} of a `{element?.ToDisplayString()}` ({why})");
        return null;
    }

    const string HasList = "a list in Fusion has `Add`, `AddRange` of a list or an array, `Insert`, `Clear`, `RemoveAt`, `RemoveRange`, `RemoveAll`, `IndexOf`, `LastIndexOf`, `Contains`, `Find`, `FindAll`, `FindIndex`, `FindLastIndex`, `Exists`, `BinarySearch`, `Sort`, `Reverse`, `ToArray`, `Count`, its elements and `foreach`";

    // A value worked out once, where it is written, and kept in a name: the name.
    string Hold(List<string> lets, IOperation op)
    {
        string name = Temp("held");
        lets.Add($"(let {line} {name} {Value(op.Type) ?? Refuse(op, $"a value of type `{op.Type?.ToDisplayString()}`")} {Expression(op)})");
        return $"(local {name})";
    }

    // The step stops on this line when `wrong` holds: where .NET throws.
    string StopIf(string wrong) => $"(if {line} {wrong} ((stop {line})) ())";

    // A call of the library after what it is given was worked out and checked: nothing in
    // the library stops the step, so what .NET throws for is looked for here, on the
    // script's own line. `sound` is a call that gives whether it went well (a sort by a
    // comparison that did not hold its order did not). `compares` is a sort or a search
    // that calls the script's own code to compare: .NET's catches whatever that throws and
    // throws its own `InvalidOperationException` from the sort, so no `catch` of the
    // script's takes what the comparing threw, and the step stops on the line of the sort.
    string Held(IInvocationOperation call, List<string> lets, string function, IEnumerable<string> given, bool sound = false, bool compares = false)
    {
        string made = $"(call {function}{string.Concat(given.Select(one => " " + one))})", before = string.Join(" ", lets);
        if (compares)
        {
            // One of .NET's own from the comparing is a stop with nothing said, as any is.
            string caught = Temp("compared"), own = CheckedKind.ToString(System.Globalization.CultureInfo.InvariantCulture);
            string failed = $"(if {line} (bin ne i32 (local {caught}) (i32 0)) ((if {line} (bin eq i32 (local {caught}) (i32 {own})) ((stop {line})) ((throw {line} {own} {Text("InvalidOperationException: Failed to compare two elements in the array.")})))) ())";
            if (sound) return $"(seq () ({before} (try {line} {caught} (if {line} {made} () ((stop {line})))) {failed}))";
            if (Value(call.Type) is not string gives) return $"(seq () ({before} (try {line} {caught} (do {line} {made})) {failed}))";
            string got = Temp("held");
            return $"(seq {gives} ({before} (let {line} {got} {gives} {Zero(call.Type)}) (try {line} {caught} (set {line} (local {got}) {made})) {failed}) (local {got}))";
        }
        if (sound) return $"(seq () ({before} (if {line} {made} () ((stop {line})))))";
        return Value(call.Type) is string kind ? $"(seq {kind} ({before}) {made})" : $"(seq () ({before} (do {line} {made})))";
    }

    // A range of `count` from `index` that is not inside `length`, as .NET's `Array` and `List` find one.
    static string Outside(string index, string count, string length)
        => $"(orelse (orelse (bin lt i32 {index} (i32 0)) (bin lt i32 {count} (i32 0))) (bin lt i32 (bin sub i32 {length} {index}) {count}))";

    // What a list does that the trees have no form for; none for what they have (`Fusion.Heap.cs`).
    // The list and what the call is given are worked out in the order written and kept,
    // then the list is found to be null and an index outside it, as .NET finds them.
    string? Listed(IInvocationOperation call, IOperation list)
    {
        string name = call.TargetMethod.Name;
        if (IsStack(list.Type)) return Stacked(call, list);
        if (IsBuilder(list.Type)) return Built(call, list);
        // A stack is gone over from its top: not as the list it is, which a list's method would do.
        if (call.Arguments.Any(given => IsStack(Over(given.Value).Type))) return Refuse(call, $"a stack handed to `List.{name}` (make its `ToArray()` first: a stack is gone over from the top down)");
        if (name is "Add" or "Clear" or "RemoveAt" or "IndexOf" or "Contains") return null;
        ITypeSymbol element = ElementOf(list.Type)!;
        if (Taken(call) is not { } given) return Refuse(call, "naming what a method is given out of its order");
        bool shaped = (name, given.Count) switch
        {
            ("Insert", 2) or ("RemoveRange", 2) or ("Reverse", 0) or ("ToArray", 0) or ("Sort", 0) or ("BinarySearch", 1) => true,
            ("AddRange", 1) => true,
            ("LastIndexOf", 1) => Number(element) != null,
            ("Sort" or "RemoveAll" or "FindIndex" or "FindLastIndex" or "Find" or "FindAll" or "Exists", 1) => IsDelegate(given[0].Type),
            _ => false,
        };
        if (!shaped) return Refuse(call, $"`List.{name}` of these ({HasList})");
        bool another = given.Count == 1 && given[0].Type is IArrayTypeSymbol { Rank: 1 } array && SymbolEqualityComparer.Default.Equals(Bind(array.ElementType), element);
        if (name == "AddRange" && !another && !SymbolEqualityComparer.Default.Equals(Bind(given[0].Type), Bind(list.Type)))
            return Refuse(call, $"`List.AddRange` of a `{given[0].Type?.ToDisplayString()}` (a list is given the items of a list or an array of its own type; another sequence is gone over as it is added)");
        bool words = name == "Sort" && given.Count == 0 && IsText(element);
        INamedTypeSymbol? ordered = name is "Sort" or "BinarySearch" && !words && !given.Any(g => IsDelegate(g.Type)) ? Ordered(call, element, $"`List.{name}`") : null;
        if (name is "Sort" or "BinarySearch" && !words && !given.Any(g => IsDelegate(g.Type)) && ordered == null) return "()";
        var lets = new List<string>();
        string self = Hold(lets, list);
        bool valued = Valued(given);
        var rest = given.Where(g => valued || !IsDelegate(g.Type)).Select(g => Hold(lets, g)).ToList();
        lets.Add(StopIf($"(isnull {self})"));
        if (valued) lets.Add(StopIf($"(bin eq i32 (field {rest[^1]} id) (i32 0))"));
        var all = rest.Prepend(self).ToList();
        string In(string type, string method, int takes) => Fn(Lib(type, element), method, m => m.Parameters.Length == takes && Collection(m.Parameters[0].Type) == "List");
        switch (name)
        {
            case "Insert":
                lets.Add(StopIf($"(bin gt u32 (conv i32 u32 {rest[0]}) (conv i32 u32 (length {self})))"));
                return Held(call, lets, In("FusedList", "Insert", 3), all);
            case "RemoveRange":
                lets.Add(StopIf(Outside(rest[0], rest[1], $"(length {self})")));
                return Held(call, lets, In("FusedList", "RemoveRange", 3), all);
            case "Reverse" or "ToArray":
                return Held(call, lets, In("FusedList", name, 1), all);
            case "Sort" when words:
                return ByUnits(call, "OfList", element, lets, all) ?? Refuse(call, "`List.Sort` of a `string`");
            case "AddRange":
                lets.Add(StopIf($"(isnull {rest[0]})"));
                return Held(call, lets, Fn(Lib("FusedList", element), "AddRange", m => m.Parameters[1].Type is IArrayTypeSymbol == another), all);
            case "Sort" or "BinarySearch" when ordered != null && Number(element) == null && element.GetMembers("CompareTo").OfType<IMethodSymbol>().Any(compares => Resized(compares, element, new HashSet<ISymbol>(SymbolEqualityComparer.Default))):
                return Refuse(call, $"`List.{name}` of a `{element.ToDisplayString()}` whose `CompareTo` may add to or take from a list of the same items (.NET goes on in the array the list had, and what it finds there depends on how much room the list had, which Fusion's lists do not keep as .NET's do)");
            case "Sort" when ordered != null:
                return Held(call, lets, Fn(ordered, "OfList", m => m.Parameters.Length == 1), all, compares: Number(element) == null);
            case "BinarySearch":
                return Held(call, lets, In("FusedOrder", "Search", 2), all, compares: Number(element) == null);
            case "LastIndexOf":
                return Held(call, lets, In("FusedSame", "LastIndexOf", 2), all);
            default:
                if (Disturbs(call, element, given.Where(g => IsDelegate(g.Type))) is string disturbed) return disturbed;
                return Taking(call, name == "Sort" ? "FusedSort" : "FusedFind", name == "Sort" ? "OfList" : name, element, given, lets, all);
        }
    }

    // Whether a delegate a call is given is handed as a value: it is not a method known here.
    // It is then worked out in its turn with the rest, and found to be none where .NET finds it.
    bool Valued(List<IOperation> given) => given.Any(g => IsDelegate(g.Type) && Known(g) == null && Delegate(g.Type) != null);

    // A call of one of the library's methods that take a method, for a list or an array of `element`.
    string? Taking(IInvocationOperation call, string type, string name, ITypeSymbol element, List<IOperation> given, List<string> lets, List<string> all)
    {
        if (Lib(type)?.GetMembers(name).OfType<IMethodSymbol>().FirstOrDefault() is not IMethodSymbol method) return null;
        string? function = Lend($"`{call.TargetMethod.ContainingType.Name}.{call.TargetMethod.Name}`", method.Construct(Bind(element)!), given.Where(g => IsDelegate(g.Type)));
        return function == null ? "()" : Held(call, lets, function, all, type == "FusedSort", type == "FusedSort");
    }

    const string HasArray = "Fusion has `Array.Copy`, `Clear`, `IndexOf`, `Fill`, `Reverse`, `Sort`, `BinarySearch` and `Empty` of arrays of one type";

    // What the system's `Array` does that the trees have no form for; none for the rest.
    string? Arrayed(IInvocationOperation call)
    {
        string name = call.TargetMethod.Name;
        if (name is "Copy" or "Clear" or "IndexOf") return null;
        if (name == "Empty" && call.Arguments.Length == 0 && call.Type is IArrayTypeSymbol { Rank: 1 } none && Value(none.ElementType) is string of) return $"(newarray {of} (i32 0))";
        if (Taken(call) is not { Count: > 0 } given || given[0].Type is not IArrayTypeSymbol { Rank: 1 } array || Arena(array) == null) return null;
        ITypeSymbol element = Bind(array.ElementType)!;
        bool ranged = given.Count == 3 && given.Skip(1).All(g => Number(g.Type) == "i32");
        bool shaped = (name, given.Count) switch
        {
            ("Reverse" or "Sort", 1) => true,
            ("Reverse" or "Sort", 3) => ranged,
            ("Sort", 2) => IsDelegate(given[1].Type),
            ("Fill" or "BinarySearch", 2) => SymbolEqualityComparer.Default.Equals(Bind(given[1].Type), element),
            ("Fill", 4) => SymbolEqualityComparer.Default.Equals(Bind(given[1].Type), element) && Number(given[2].Type) == "i32" && Number(given[3].Type) == "i32",
            _ => false,
        };
        if (!shaped) return null;
        bool taking = given.Any(g => IsDelegate(g.Type));
        bool words = name == "Sort" && given.Count == 1 && IsText(element);
        INamedTypeSymbol? ordered = name is "Sort" or "BinarySearch" && !taking && !words ? Ordered(call, element, $"`Array.{name}`") : null;
        if (name is "Sort" or "BinarySearch" && !taking && !words && ordered == null) return "()";
        var lets = new List<string>();
        bool valued = Valued(given);
        var all = given.Where(g => valued || !IsDelegate(g.Type)).Select(g => Hold(lets, g)).ToList();
        lets.Add(StopIf($"(isnull {all[0]})"));
        if (valued) lets.Add(StopIf($"(bin eq i32 (field {all[^1]} id) (i32 0))"));
        string length = $"(length {all[0]})";
        if (ranged) lets.Add(StopIf(Outside(all[1], all[2], length)));
        if (given.Count == 4) lets.Add(StopIf($"(orelse (bin gt u32 (conv i32 u32 {all[2]}) (conv i32 u32 {length})) (bin gt u32 (conv i32 u32 {all[3]}) (conv i32 u32 (bin sub i32 {length} {all[2]}))))"));
        if (taking) return Taking(call, "FusedSort", "OfArray", element, given, lets, all);
        if (words) return ByUnits(call, "OfArray", element, lets, all) ?? Refuse(call, "`Array.Sort` of a `string`");
        string function = name switch
        {
            "Reverse" or "Fill" => Fn(Lib("FusedList", element), name, m => m.Parameters.Length == given.Count && m.Parameters[0].Type is IArrayTypeSymbol),
            "Sort" => Fn(ordered, "OfArray", m => m.Parameters.Length == given.Count),
            _ => Fn(Lib("FusedOrder", element), "Search", m => m.Parameters[0].Type is IArrayTypeSymbol),
        };
        return Held(call, lets, function, all, compares: name is "Sort" or "BinarySearch" && Number(element) == null);
    }

    // `Math.Clamp`, `Math.Sign`, and `Math.Min` and `Max` of a `long`: comparisons, and a
    // stop where .NET throws. None for the rest (`Exact` has what is one instruction).
    string? Mathed(IInvocationOperation call)
    {
        IMethodSymbol method = call.TargetMethod;
        if (Exactly(call) is string exact) return exact;
        string? type = method.Parameters.Length == 0 ? null : Number(method.Parameters[0].Type);
        if (type is null or "bool" or "char" || method.Parameters.Any(p => Number(p.Type) != type || p.Type.TypeKind == TypeKind.Enum) || Taken(call) is not { } given) return null;
        bool ours = (method.Name, given.Count) switch
        {
            ("Clamp", 3) => true,
            ("Sign", 1) => Number(call.Type) == "i32" && type is "i32" or "i64" or "f32" or "f64",
            ("Min" or "Max", 2) => type is "i64" or "u64",
            _ => false,
        };
        if (!ours) return null;
        var names = given.Select(_ => Temp("math")).ToList();
        string lets = string.Join(" ", given.Select((g, at) => $"(let {line} {names[at]} {type} {Expression(g)})"));
        string At(int at) => $"(local {names[at]})";
        switch (method.Name, given.Count)
        {
            // .NET throws for a least above the most; what is not a number is neither below nor above.
            case ("Clamp", 3):
                return $"(seq {type} ({lets} (if {line} (bin gt {type} {At(1)} {At(2)}) ((stop {line})) ())) (if {type} (bin lt {type} {At(0)} {At(1)}) {At(1)} (if {type} (bin gt {type} {At(0)} {At(2)}) {At(2)} {At(0)})))";
            // .NET throws for the sign of what is not a number.
            case ("Sign", 1):
                string zero = Zero(method.Parameters[0].Type);
                string unordered = type is "f32" or "f64" ? $" (if {line} (bin ne {type} {At(0)} {At(0)}) ((stop {line})) ())" : "";
                return $"(seq i32 ({lets}{unordered}) (if i32 (bin lt {type} {At(0)} {zero}) (i32 -1) (if i32 (bin gt {type} {At(0)} {zero}) (i32 1) (i32 0))))";
            default:
                return $"(seq {type} ({lets}) (if {type} (bin {(method.Name == "Min" ? "le" : "ge")} {type} {At(0)} {At(1)}) {At(0)} {At(1)}))";
        }
    }

    static bool IsExact(ITypeSymbol type) => type is { Name: "Exact", ContainingNamespace: { Name: "Coldwave", ContainingNamespace.IsGlobalNamespace: true } };

    // Whether a file of the game's calls what the engine's `Exact` is for (a `Round` of one
    // number is an instruction).
    bool HasExact(INamedTypeSymbol exact)
    {
        var names = new HashSet<string>(exact.GetMembers().Where(m => m.DeclaredAccessibility == Accessibility.Public).Select(m => m.Name));
        return model.Compilation.SyntaxTrees.Where(tree => tree != model.SyntaxTree).Any(tree => tree.GetRoot().DescendantNodes().OfType<InvocationExpressionSyntax>().Any(call =>
            call.Expression is MemberAccessExpressionSyntax { Name.Identifier.Text: var name } && names.Contains(name) && (name != "Round" || call.ArgumentList.Arguments.Count > 1)));
    }

    // What is the same number on every machine and has no instruction: the engine's C#
    // (`lib/Exact.cs`), found by its name and what it takes. A rounding is told its rule,
    // which is written in the code, and stops the step for less than no places, as .NET does,
    // and for more than nineteen.
    string? Exactly(IInvocationOperation call)
    {
        IMethodSymbol method = call.TargetMethod;
        if (Number(call.Type) is not string gives || Taken(call) is not { } given || Lib("Exact") is not INamedTypeSymbol exact) return null;
        if (method.Name == "Round" && given.Count > 1 && gives is "f32" or "f64")
        {
            int rule = given.FindIndex(g => g.Type?.Name == "MidpointRounding");
            if (rule >= 0 && given[rule].ConstantValue is not { HasValue: true, Value: >= 0 and <= 4 }) return Refuse(call, "rounding by a rule that is not written in the code (`MidpointRounding.AwayFromZero`)");
            string how = $"(i32 {(rule < 0 ? 0 : given[rule].ConstantValue.Value)})";
            string function = Fn(exact, "Round", m => m.Parameters.Length == given.Count + (rule < 0 ? 1 : 0) && Number(m.Parameters[0].Type) == gives);
            if (rule != 1 && given[1].ConstantValue is { HasValue: true, Value: > 19 }) return Refuse(call, "rounding to more than nineteen places");
            if (given.Count == 2 && rule == 1) return $"(call {function} {Expression(given[0])} {how})";
            var lets = new List<string>();
            string x = Hold(lets, given[0]), places = Hold(lets, given[1]);
            lets.Add(StopIf($"(bin gt u32 (conv i32 u32 {places}) (u32 19))"));
            return $"(seq {gives} ({string.Join(" ", lets)}) (call {function} {x} {places} {how}))";
        }
        bool same(IMethodSymbol m) => m.DeclaredAccessibility == Accessibility.Public && m.Parameters.Select(p => p.Type).SequenceEqual(method.Parameters.Select(p => p.Type), SymbolEqualityComparer.Default);
        if (!exact.GetMembers(method.Name).OfType<IMethodSymbol>().Any(same)) return null;
        return $"(call {Fn(exact, method.Name, same)}{string.Concat(given.Select(g => " " + Expression(g)))})";
    }

    // What a string does that is the same whatever the culture, beyond what `Fusion.Text.cs`
    // has: its case under the invariant culture, what compares code units alone (.NET's
    // `Split`, `Replace` and `Trim` do, with no `StringComparison` to say so), and `PadLeft`
    // and `PadRight`. Each is the
    // engine's own text (`src/fusion/text/Text.cs`); the string is found to be null after
    // what the call is given was worked out, on the script's own line. None for the rest.
    string? Worded(IInvocationOperation call, IOperation s, List<IOperation> given)
    {
        string name = call.TargetMethod.Name;
        bool Is(int at, string kind) => kind == "str" ? IsText(given[at].Type) : Number(given[at].Type) == kind;
        // `Split(by)` is `Split(by, StringSplitOptions.None)`: C# fills the second in.
        bool plain = given.Count == 2 && given[1].ConstantValue is { HasValue: true, Value: int options } && options == 0;
        string? function = (name, given.Count) switch
        {
            ("ToUpperInvariant", 0) => "upper",
            ("ToLowerInvariant", 0) => "lower",
            ("Split", 2) when plain && (Is(0, "str") || Is(0, "char")) => "split",
            ("Trim" or "TrimStart" or "TrimEnd", 0) => "trim",
            ("Trim" or "TrimStart" or "TrimEnd", 1) when Is(0, "char") => "trim",
            ("PadLeft" or "PadRight", 1) when Is(0, "i32") => "pad",
            ("PadLeft" or "PadRight", 2) when Is(0, "i32") && Is(1, "char") => "pad",
            ("Replace", 2) when Is(0, "char") && Is(1, "char") => "replacechar",
            ("Replace", 2) when Is(0, "str") && Is(1, "str") => "replace",
            _ => null,
        };
        if (function == null) return null;
        var lets = new List<string>();
        string self = Hold(lets, s);
        var rest = given.Take(name == "Split" ? 1 : given.Count).Select((g, at) => Is(at, "char") && name == "Split" ? $"(call frost.text.ofchar {Hold(lets, g)})" : Hold(lets, g)).ToList();
        lets.Add(StopIf($"(isnull {self})"));
        // .NET throws for nothing to look for.
        if (function == "replace") lets.Add(StopIf($"(orelse (isnull {rest[0]}) (bin eq i32 (length {rest[0]}) (i32 0)))"));
        if (function == "pad") rest = new List<string> { rest[0], given.Count == 1 ? "(char 32)" : rest[1], $"(bool {(name == "PadLeft" ? 1 : 0)})" };
        if (function == "trim") rest = new List<string> { $"(i32 {(name == "Trim" ? 3 : name == "TrimStart" ? 1 : 2)})", $"(bool {(given.Count == 0 ? 1 : 0)})", given.Count == 0 ? "(char 0)" : rest[0] };
        return Held(call, lets, "frost.text." + function, rest.Prepend(self));
    }

    // `string.Join(by, parts)` of an array or a list of strings, and `string.CompareOrdinal`; none for the rest.
    string? Joined(IInvocationOperation call, List<IOperation> given)
    {
        if (call.TargetMethod.Name == "CompareOrdinal" && given.Count == 2 && given.All(g => IsText(g.Type)))
            return $"(call frost.text.order {Expression(given[0])} {Expression(given[1])})";
        if (call.TargetMethod.Name != "Join" || given.Count != 2 || !(IsText(given[0].Type) || Number(given[0].Type) == "char")) return null;
        IOperation parts = Bared(given[1]);
        bool list = Collection(parts.Type) == "List";
        if (!IsText(ElementOf(parts.Type)) || !(list || parts.Type is IArrayTypeSymbol { Rank: 1 })) return null;
        var lets = new List<string>();
        string by = Hold(lets, given[0]), all = Hold(lets, parts);
        lets.Add(StopIf($"(isnull {all})"));
        return Held(call, lets, list ? "frost.text.joinlist" : "frost.text.join", new[] { IsText(given[0].Type) ? by : $"(call frost.text.ofchar {by})", all });
    }

    static bool IsSet(ITypeSymbol? type) => type is INamedTypeSymbol { Arity: 1, Name: "HashSet" } named
        && named.ContainingNamespace?.ToDisplayString() == "System.Collections.Generic";

    // Whether a set's item is a whole number: such a set is `FusedSet`, and the world keeps it.
    static bool WholeItem(ITypeSymbol? item) => Bind(item) is { SpecialType: SpecialType.System_Int32 or SpecialType.System_Int64 };

    // .NET's set of an item Fusion has, as the engine's own: `FusedSet` of a whole number,
    // `FusedStrings` of strings (one of which may be null, as in .NET's); none for another type.
    static INamedTypeSymbol? SetFor(ITypeSymbol type)
    {
        if (!IsSet(type)) return null;
        ITypeSymbol item = ((INamedTypeSymbol)type).TypeArguments[0];
        return WholeItem(item) ? Lib("FusedSet", item) : IsText(item) ? Lib("FusedStrings") : null;
    }

    const string HasSet = "a set in Fusion has `new`, `Add`, `Contains`, `Remove`, `Clear`, `Count` and `foreach` over it";

    // The engine's set a set of the script's is, or a refusal of it.
    INamedTypeSymbol? SetOf(IOperation op, ITypeSymbol? type)
    {
        if (Bind(type) is INamedTypeSymbol { Name: "FusedSet" or "FusedStrings" } fused && Value(fused) != null) return fused;
        Refuse(op, $"a `{type?.ToDisplayString()}` (a set in Fusion has items of `int`, `long` or `string`)");
        return null;
    }

    // What the engine's set holds: its type's own, or strings.
    static ITypeSymbol ItemOf(INamedTypeSymbol fused) => fused.Arity == 1 ? fused.TypeArguments[0] : binder!.GetSpecialType(SpecialType.System_String);

    // Expressions of a set; none for anything else.
    string? Sets(IOperation op)
    {
        switch (op)
        {
            case IObjectCreationOperation made when IsSet(made.Type):
                if (SetOf(made, made.Type) is not INamedTypeSymbol fresh) return "()";
                if (made.Arguments.Length > 1 || made.Arguments.Any(a => Number(a.Value.Type) != "i32"))
                    return Refuse(made, "this way of making a `HashSet` (Fusion's is made with nothing or a capacity: a comparer or another collection is not in it)");
                string kind = Value(fresh)!, held = Temp("set");
                var parts = new List<string> { $"(let {line} {held} {kind} (newobject {kind}))" };
                if (made.Arguments.Length == 0) parts.Add($"(do {line} (call {Fn(fresh, ".ctor", m => m.Parameters.Length == 0)} (local {held})))");
                else
                {
                    // .NET throws for a capacity below zero.
                    string capacity = Temp("capacity");
                    parts.Add($"(let {line} {capacity} i32 {Expression(made.Arguments[0].Value)})");
                    parts.Add($"(if {line} (bin lt i32 (local {capacity}) (i32 0)) ((stop {line})) ())");
                    parts.Add($"(do {line} (call {Fn(fresh, ".ctor", m => m.Parameters.Length == 1)} (local {held}) (local {capacity})))");
                }
                foreach (IOperation each in made.Initializer?.Initializers ?? ImmutableArray<IOperation>.Empty)
                {
                    if (each is not IInvocationOperation { TargetMethod.Name: "Add", Arguments: { Length: 1 } add }) return Refuse(each, "this way of filling a `HashSet`");
                    parts.Add($"(do {line} (call {Fn(fresh, "Add", m => true)} (local {held}) {Expression(add[0].Value)}))");
                }
                return $"(seq {kind} ({string.Join(" ", parts)}) (local {held}))";
            case IPropertyReferenceOperation { Instance: IOperation on } read when IsSet(on.Type):
                if (SetOf(op, on.Type) is not INamedTypeSymbol counted) return "()";
                return read.Property.Name == "Count" ? $"(call {Fn(counted, "get_Count", m => true)} (nonnull {Expression(on)}))" : Refuse(op, $"`HashSet.{read.Property.Name}` ({HasSet})");
            case IInvocationOperation { Instance: IOperation on } call when IsSet(on.Type):
                if (SetOf(call, on.Type) is not INamedTypeSymbol fused) return "()";
                if (Taken(call) is not { } given) return Refuse(call, "naming what a method is given out of its order");
                // The set is found to be null after what it is given was worked out, as .NET finds it.
                var before = new List<string>();
                var (set, asked) = Asked(on, before, given.ToArray());
                string self = $"(nonnull {set})";
                // A string that is null is an item of a set, where it is no key of a dictionary.
                if (fused.Arity == 0 && asked.Length > 0 && asked[0].StartsWith("(nonnull ", System.StringComparison.Ordinal)) asked[0] = asked[0].Substring(9, asked[0].Length - 10);
                return (call.TargetMethod.Name, given.Count) switch
                {
                    ("Add" or "Contains" or "Remove", 1) when SymbolEqualityComparer.Default.Equals(Bind(given[0].Type), ItemOf(fused)) || (fused.Arity == 0 && Absent(given[0]))
                        => After(before, "bool", $"(call {Fn(fused, call.TargetMethod.Name, m => m.Parameters.Length == 1)} {self} {asked[0]})"),
                    ("Clear", 0) => $"(call {Fn(fused, "Clear", m => true)} {self})",
                    _ => Refuse(call, $"`HashSet.{call.TargetMethod.Name}` ({HasSet})"),
                };
            default:
                return null;
        }
    }

    // `foreach` over a set: its slots in order, each item taken as it is reached, and an
    // item added meanwhile stops the step on the `foreach`'s line, as .NET throws.
    bool EachItem(IForEachLoopOperation loop)
    {
        IOperation over = loop.Collection is IConversionOperation { IsImplicit: true, OperatorMethod: null } conversion ? conversion.Operand : loop.Collection;
        if (!IsSet(over.Type) || loop.IsAsynchronous) return false;
        if (SetOf(loop, over.Type) is not INamedTypeSymbol fused) return true;
        if (loop.LoopControlVariable is not IVariableDeclaratorOperation { Symbol: { RefKind: RefKind.None } local } || !SymbolEqualityComparer.Default.Equals(Bind(local.Type), ItemOf(fused)))
        {
            Refuse(loop, "a `foreach` whose name is not of the items' own type");
            return true;
        }
        string kind = Value(fused)!, item = Value(ItemOf(fused))!;
        string held = Temp("set"), version = Temp("version"), slot = Temp("slot");
        Line($"(let {line} {held} {kind} (nonnull {Expression(over)}))");
        Line($"(let {line} {version} i32 (field (local {held}) Version))");
        Line($"(let {line} {slot} i32 (i32 -1))");
        Line($"(loop {line}");
        Line(" (");
        Line(" )");
        Line($" ((seq bool ((if {line} (bin ne i32 (field (local {held}) Version) (local {version})) ((stop {line})) ()) (set {line} (local {slot}) (call {Fn(fused, "Next", m => true)} (local {held}) (bin add i32 (local {slot}) (i32 1))))) (bin ge i32 (local {slot}) (i32 0))))");
        Line(" (");
        Line(" )");
        depth++;
        Line($"(let {line} {local.Name} {item} (call {Fn(fused, "ItemAt", m => true)} (local {held}) (local {slot})))");
        depth--;
        loops++;
        Block(loop.Body);
        loops--;
        Line(")");
        return true;
    }

    // A key of the engine's own dictionary that is a `Thing` or a tuple: its `Equals` and
    // its `GetHashCode`, as the dictionary asks them. A tuple's are its items', a string's by
    // what it says (none is equal to none); the order a dictionary is gone over in does not
    // depend on a key's hash, so the hash need not be .NET's and no script can ask it.
    string? KeyOf(IInvocationOperation call, IMethodSymbol method, ITypeSymbol type)
    {
        if (!written || !Keys(type) || Number(type) != null || IsText(type)) return null;
        string kind = Value(type)!, self = Temp("key"), other = Temp("key");
        if (method.Name == "GetHashCode" && call.Arguments.Length == 0)
            return $"(seq i32 ((let {line} {self} {kind} {Expression(call.Instance!)})) {HashKey(type, $"(local {self})")})";
        if (method.Name == "Equals" && call.Arguments.Length == 1 && SymbolEqualityComparer.Default.Equals(Bind(call.Arguments[0].Value.Type), type))
            return $"(seq bool ((let {line} {self} {kind} {Expression(call.Instance!)}) (let {line} {other} {kind} {Expression(call.Arguments[0].Value)})) {SameKey(type, $"(local {self})", $"(local {other})")})";
        return null;
    }

    // Whether a dictionary may be keyed by this type: a whole number, a string, a `Thing`, or a tuple of those.
    static bool Keys(ITypeSymbol? type) => Bind(type) switch
    {
        { SpecialType: SpecialType.System_Int32 or SpecialType.System_Int64 or SpecialType.System_String } => true,
        INamedTypeSymbol { Name: "Thing", ContainingNamespace: { Name: "Coldwave", ContainingNamespace.IsGlobalNamespace: true } } => true,
        INamedTypeSymbol { IsTupleType: true } tuple => tuple.TupleElements.All(item => Keys(item.Type)),
        _ => false,
    };

    string SameKey(ITypeSymbol type, string a, string b)
    {
        type = Bind(type)!;
        if (IsText(type)) return $"(call frost.text.same {a} {b})";
        if (Number(type) is string number) return $"(bin eq {number} {a} {b})";
        var parts = Parts(type).ToList();
        return parts.Skip(1).Aggregate(SameKey(parts[0].Type, $"(field {a} {parts[0].Name})", $"(field {b} {parts[0].Name})"), (all, part) => $"(andalso {all} {SameKey(part.Type, $"(field {a} {part.Name})", $"(field {b} {part.Name})")})");
    }

    string HashKey(ITypeSymbol type, string of)
    {
        type = Bind(type)!;
        if (IsText(type)) return $"(if i32 (isnull {of}) (i32 0) {TextHash(of)})";
        if (Number(type) == "i32") return of;
        if (Number(type) == "i64") return $"(conv i64 i32 (bin xor i64 {of} (bin shr i64 {of} (i64 32))))";
        return Parts(type).Aggregate("(i32 0)", (all, part) => $"(bin add i32 (bin mul i32 {all} (i32 31)) {HashKey(part.Type, $"(field {of} {part.Name})")})");
    }
}
