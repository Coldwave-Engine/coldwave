// Fusion, `Dictionary<TKey, TValue>` of `int`, `long` or `string` keys: each one is the
// engine's own `FusedDictionary<TKey, TValue>` (`lib/FusedDictionary.cs`), a `[FusionCompile]`
// class written in Fusion's C# and made for each pair of types as any generic of the script
// is (`Fusion.Generic.cs`), so it lives in the step's arena and is held to the escape proof as
// any object. It goes over its entries in .NET's order, which depends only on what was added
// and removed, never on a key's hash. Where .NET throws (a missing key, a key added twice, a
// null key, a key added while a `foreach` goes over it), the step stops on that line here.
//
// What it has: `new` (with a capacity, and `{ [k] = v }` or `{ { k, v } }` after it), `d[k]`
// and `d[k] = v` (and `+=`, `++`), `Add`, `TryAdd`, `TryGetValue`, `ContainsKey`, `Remove(k)`,
// `Clear`, `Count`, and `foreach` over it, its `Keys` or its `Values`. The rest is refused.
// See `Fusion.Walk.cs`.
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    const string Has = "a dictionary in Fusion has `new`, `d[k]`, `Add`, `TryAdd`, `TryGetValue`, `ContainsKey`, `Remove(key)`, `Clear`, `Count` and `foreach` over it, its `Keys` or its `Values`";

    // .NET's dictionary of a key Fusion has, as the engine's own of the same types; none for another type.
    static INamedTypeSymbol? Dictionary(ITypeSymbol type)
    {
        if (IsSet(type)) return SetFor(type);
        if (IsTable(type)) return Lib("FusedTable");
        if (IsSorted(type)) return Lib("FusedSorted");
        if (!IsDictionary(type) || binder == null) return null;
        var named = (INamedTypeSymbol)type;
        ITypeSymbol key = Bind(named.TypeArguments[0])!, value = Bind(named.TypeArguments[1])!;
        if (!Keys(key)) return null;
        return binder.GetTypeByMetadataName("Coldwave.FusedDictionary`2")?.Construct(key, value);
    }

    static bool IsDictionary(ITypeSymbol? type) => type is INamedTypeSymbol { Arity: 2, Name: "Dictionary" } named
        && named.ContainingNamespace?.ToDisplayString() == "System.Collections.Generic" || (Behind(type) is ITypeSymbol behind && IsDictionary(behind));

    // The engine's own dictionary, and its set (`Fusion.Library.cs`), which is kept as a dictionary is.
    static bool IsFusedDictionary(INamedTypeSymbol type) => type is { Arity: 2, Name: "FusedDictionary" } or { Arity: 1, Name: "FusedSet" } && type.ContainingNamespace?.Name == "Coldwave";

    // The engine's dictionary a dictionary of the script's is, or a refusal of it.
    INamedTypeSymbol? Fused(IOperation op, ITypeSymbol? type)
    {
        if (Bind(type) is INamedTypeSymbol { Arity: 2 } fused && IsFusedDictionary(fused) && Value(fused) != null && Value(fused.TypeArguments[0]) != null && Value(fused.TypeArguments[1]) != null) return fused;
        Refuse(op, $"a `{type?.ToDisplayString()}` (a dictionary in Fusion has keys of `int`, `long`, `string` or `Thing`, or a tuple of those, and values Fusion has)");
        return null;
    }

    // The function of one of the engine dictionary's methods, its call counted as this method's.
    string Fn(INamedTypeSymbol fused, string name, int parameters)
    {
        IMethodSymbol method = fused.GetMembers(name).OfType<IMethodSymbol>().First(m => m.Parameters.Length == parameters);
        current?.Calls.Add(method);
        return Function(method);
    }

    // A key as the dictionary is given it: a string that is none stops the step, as .NET throws.
    string Key(IOperation key) => IsText(key.Type) ? $"(nonnull {Expression(key)})" : Expression(key);

    // What a dictionary's method is called on and given, the key first: worked out where
    // they stand, or first and kept, in the order written, when one given could change
    // something (`Fusion.Sound.cs`); what checks the dictionary and a string key for null
    // then runs after all of them, as .NET's does.
    // (With no `on`, the dictionary is one just made, in a local already.)
    (string On, string[] Given) Asked(IOperation? on, List<string> before, params IOperation[] given)
    {
        bool kept = given.Any(one => !Idle(one));
        string self = on == null ? "" : kept ? Kept(on, before) : Expression(on);
        var texts = new string[given.Length];
        for (int at = 0; at < given.Length; at++) texts[at] = kept ? Kept(given[at], before) : Expression(given[at]);
        if (given.Length > 0 && IsText(given[0].Type)) texts[0] = $"(nonnull {texts[0]})";
        return (self, texts);
    }

    static string After(List<string> before, string kind, string value) => before.Count == 0 ? value : $"(seq {kind} ({string.Join(" ", before)}) {value})";

    // What `foreach` over a dictionary names an entry, for `pair.Key` and `pair.Value`.
    readonly Dictionary<ILocalSymbol, string> pairs = new Dictionary<ILocalSymbol, string>(SymbolEqualityComparer.Default);

    // Expressions of a dictionary; none for anything else.
    string? Keyed(IOperation op)
    {
        switch (op)
        {
            case IPropertyReferenceOperation { Property.Name: "Key" or "Value", Instance: ILocalReferenceOperation { Local: var pair } } part when pairs.TryGetValue(pair, out string? entry):
                return $"(local {entry}.{part.Property.Name})";
            // `new List<K>(d.Keys)` and `new List<V>(d.Values)`: each in the order a `foreach`
            // goes over them, the list as long as the dictionary (.NET's `CopyTo`).
            case IObjectCreationOperation { Arguments: { Length: 1 } given, Initializer: null } made when Collection(made.Type) == "List" && !IsStack(made.Type)
                && (given[0].Value is IConversionOperation { OperatorMethod: null, IsImplicit: true } widened ? widened.Operand : given[0].Value) is IPropertyReferenceOperation { Property.Name: "Keys" or "Values", Instance: IOperation of } part
                && IsDictionary(of.Type):
                if (Fused(op, of.Type) is not INamedTypeSymbol listed) return "()";
                bool keys = part.Property.Name == "Keys";
                if (!SymbolEqualityComparer.Default.Equals(ElementOf(made.Type), Bind(listed.TypeArguments[keys ? 0 : 1]))) return Refuse(op, "this way of making a `List`");
                return $"(call {Fn(Lib("FusedKeys", listed.TypeArguments[0], listed.TypeArguments[1]), keys ? "Keys" : "Values", _ => true)} (nonnull {Expression(of)}))";
            case IObjectCreationOperation made when IsDictionary(made.Type):
                return MadeDictionary(made);
            case IInvocationOperation { Instance: IOperation on } call when IsDictionary(on.Type):
                return DictionaryCall(call, on);
            case IPropertyReferenceOperation { Instance: IOperation on } read when IsDictionary(on.Type):
                if (Fused(op, on.Type) is not INamedTypeSymbol fused) return "()";
                if (read.Property.Name == "Count") return $"(call {Fn(fused, "get_Count", 0)} (nonnull {Expression(on)}))";
                if (read.Property.IsIndexer)
                {
                    var before = new List<string>();
                    var (self, given) = Asked(on, before, read.Arguments[0].Value);
                    return After(before, Value(fused.TypeArguments[1])!, Found(fused, self, given[0]));
                }
                return Refuse(op, $"`Dictionary.{read.Property.Name}` here ({Has})");
            default:
                return null;
        }
    }

    // `d[key]`: its value, or a stop where .NET throws for a key it does not have.
    string Found(INamedTypeSymbol fused, string dictionary, string key) => Found(fused, dictionary, key, Temp("slot"));

    string Found(INamedTypeSymbol fused, string dictionary, string key, string slot)
    {
        string held = Temp("dict");
        return $"(seq {Value(fused.TypeArguments[1])} ((let {line} {held} {Value(fused)} (nonnull {dictionary})) (let {line} {slot} i32 (call {Fn(fused, "Find", 1)} (local {held}) {key}))"
            + $" (if {line} (bin eq i32 (local {slot}) (i32 -1)) ((stop {line})) ())) (call {Fn(fused, "ValueAt", 1)} (local {held}) (local {slot})))";
    }

    // The slot each `TryGetValue` and `ContainsKey` walked found, by the local it is in.
    readonly Dictionary<IOperation, string> looked = new Dictionary<IOperation, string>();

    // The local that has the slot of `key` in the dictionary `on` where `set` gives it `value`,
    // or none: the statement right before `set`, or the test of the `if` it is the first
    // statement of an arm of, was `on.TryGetValue(key, ..)` or `on.ContainsKey(key)` (or
    // `!` of one), with both named alone and neither written by it, and `value`
    // calls and changes nothing. So nothing ran in between, and the slot is still the key's.
    string? Looked(IOperation set, IOperation on, IOperation key, IOperation value)
    {
        if (resuming != null || !Idle(value) || Standing(on) is not ISymbol table || Standing(key) is not ISymbol of || set.Parent is not IExpressionStatementOperation statement) return null;
        IOperation at = statement;
        IOperation? last = null;
        if ((at.Parent is IBlockOperation block ? block.Operations : (at.Parent as ISwitchCaseOperation)?.Body) is { } among)
        {
            int place = among.IndexOf(at);
            if (place > 0) last = among[place - 1];
            else at = at.Parent!;
        }
        if (last == null && at.Parent is IConditionalOperation branch && (branch.WhenTrue == at || branch.WhenFalse == at)) last = branch.Condition;
        IOperation? asked = last switch
        {
            IExpressionStatementOperation alone => alone.Operation,
            IVariableDeclarationGroupOperation { Declarations: { Length: 1 } one } when one[0].Declarators.Length == 1 => one[0].Declarators[0].Initializer?.Value,
            IConditionalOperation => null,
            _ => last,
        };
        if (asked is IUnaryOperation { OperatorKind: UnaryOperatorKind.Not, OperatorMethod: null } not) asked = not.Operand;
        if (asked is not IInvocationOperation { Instance: IOperation before, Arguments: var given } || !looked.TryGetValue(asked, out string? slot)) return null;
        bool same = SymbolEqualityComparer.Default.Equals(Standing(before), table) && SymbolEqualityComparer.Default.Equals(Standing(given[0].Value), of);
        // Where `TryGetValue` puts the value: a name of neither, or none.
        bool apart = given.Length == 1 || given[1].Value is IDiscardOperation or IDeclarationExpressionOperation
            || (Standing(given[1].Value) is ISymbol into && !SymbolEqualityComparer.Default.Equals(into, table) && !SymbolEqualityComparer.Default.Equals(into, of));
        return same && apart ? slot : null;
    }

    // The local, the parameter, the static field or the field of `this` an expression is, alone.
    static ISymbol? Standing(IOperation op) => op switch
    {
        IFieldReferenceOperation { Field.RefKind: RefKind.None, Instance: null or IInstanceReferenceOperation } field => field.Field,
        ILocalReferenceOperation { Local.RefKind: RefKind.None } local => local.Local,
        IParameterReferenceOperation { Parameter.RefKind: RefKind.None } parameter => parameter.Parameter,
        _ => null,
    };

    // `Add`: a key it has already stops the step, as .NET throws.
    string Added(INamedTypeSymbol fused, string dictionary, string key, string value, List<string> before)
        => $"(seq () ({string.Concat(before.Select(one => one + " "))}(if {line} (call {Fn(fused, "Insert", 3)} {dictionary} {key} {value} (bool 0)) () ((stop {line})))))";

    // `new Dictionary<K, V>()`, `(capacity)`, and what the braces after either put in it.
    string MadeDictionary(IObjectCreationOperation made)
    {
        if (Fused(made, made.Type) is not INamedTypeSymbol fused) return "()";
        if (made.Arguments.Length > 1 || made.Arguments.Any(a => Number(a.Value.Type) != "i32"))
            return Refuse(made, "this way of making a `Dictionary` (Fusion's is made with nothing or a capacity: a comparer or another dictionary is not in it)");
        string kind = Value(fused)!, held = Temp("dict");
        var parts = new List<string> { $"(let {line} {held} {kind} (newobject {kind}))" };
        if (made.Arguments.Length == 0) parts.Add($"(do {line} (call {Fn(fused, ".ctor", 0)} (local {held})))");
        else
        {
            // .NET throws for a capacity below zero.
            string capacity = Temp("capacity");
            parts.Add($"(let {line} {capacity} i32 {Expression(made.Arguments[0].Value)})");
            parts.Add($"(if {line} (bin lt i32 (local {capacity}) (i32 0)) ((stop {line})) ())");
            parts.Add($"(do {line} (call {Fn(fused, ".ctor", 1)} (local {held}) (local {capacity})))");
        }
        foreach (IOperation each in made.Initializer?.Initializers ?? System.Collections.Immutable.ImmutableArray<IOperation>.Empty)
        {
            // A key and its value, both worked out before a string key is found to be null.
            var first = new List<string>();
            if (each is IInvocationOperation { TargetMethod.Name: "Add", Arguments: { Length: 2 } add } && Asked(null, first, add[0].Value, add[1].Value) is var (_, added))
                parts.Add($"(do {line} {Added(fused, $"(local {held})", added[0], added[1], first)})");
            else if (each is ISimpleAssignmentOperation { Target: IPropertyReferenceOperation { Property.IsIndexer: true, Arguments: { Length: 1 } at } } put && Asked(null, first, at[0].Value, put.Value) is var (_, set))
            {
                parts.AddRange(first);
                parts.Add($"(do {line} (call {Fn(fused, "Insert", 3)} (local {held}) {set[0]} {set[1]} (bool 1)))");
            }
            else return Refuse(each, "this way of filling a `Dictionary`");
        }
        return $"(seq {kind} ({string.Join(" ", parts)}) (local {held}))";
    }

    // A method of a dictionary.
    string DictionaryCall(IInvocationOperation call, IOperation on)
    {
        if (Fused(call, on.Type) is not INamedTypeSymbol fused) return "()";
        var given = call.Arguments.Select(a => a.Value).ToList();
        if (call.Arguments.Select((a, at) => a.Parameter?.Ordinal == at).Any(same => !same)) return Refuse(call, "naming what a method is given out of its order");
        // `TryGetValue` finds where its `out` goes before it looks the key up, as C# does.
        bool gets = (call.TargetMethod.Name, given.Count) == ("TryGetValue", 2);
        var before = new List<string>();
        bool far = gets && !QuietPlace(given[1]);
        var (dictionary, asked) = far ? (Kept(on, before), new[] { Kept(given[0], before) }) : Asked(on, before, (gets ? given.Take(1) : given).ToArray());
        if (far && IsText(given[0].Type)) asked[0] = $"(nonnull {asked[0]})";
        string self = $"(nonnull {dictionary})";
        switch (call.TargetMethod.Name, given.Count)
        {
            case ("Add", 2):
                return Added(fused, self, asked[0], asked[1], before);
            case ("TryAdd", 2):
                return After(before, "bool", $"(call {Fn(fused, "Insert", 3)} {self} {asked[0]} {asked[1]} (bool 0))");
            case ("ContainsKey", 1):
                string there = looked[call] = Temp("slot");
                return $"(seq bool ({string.Concat(before.Select(one => one + " "))}(let {line} {there} i32 (call {Fn(fused, "Find", 1)} {self} {asked[0]}))) (bin ne i32 (local {there}) (i32 -1)))";
            case ("Remove", 1):
                return After(before, "bool", $"(call {Fn(fused, "Remove", 1)} {self} {asked[0]})");
            case ("Clear", 0):
                return $"(call {Fn(fused, "Clear", 0)} {self})";
            case ("TryGetValue", 2):
                // The value when the key is there, and the value type's zero when it is not.
                string value = Value(fused.TypeArguments[1])!, held = Temp("dict"), slot = looked[call] = Temp("slot");
                string found = $"(if {value} (bin ne i32 (local {slot}) (i32 -1)) (call {Fn(fused, "ValueAt", 1)} (local {held}) (local {slot})) {Zero(fused.TypeArguments[1])})";
                string put = given[1] switch
                {
                    IDiscardOperation => "",
                    IDeclarationExpressionOperation { Expression: ILocalReferenceOperation fresh } => $" (let {line} {fresh.Local.Name} {value} {found})",
                    IOperation place => $" (set {line} {KeptPlace(place, before)} {found})",
                };
                return $"(seq bool ({string.Concat(before.Select(one => one + " "))}(let {line} {held} {Value(fused)} {self}) (let {line} {slot} i32 (call {Fn(fused, "Find", 1)} (local {held}) {asked[0]})){put}) (bin ne i32 (local {slot}) (i32 -1)))";
            default:
                return Refuse(call, $"`Dictionary.{call.TargetMethod.Name}` ({Has})");
        }
    }

    // `d[key] = value`, `d[key] += value` and `d[key]++` as statements.
    bool KeyedSet(IOperation op)
    {
        IOperation? target = op switch
        {
            IAssignmentOperation assignment => assignment.Target,
            IIncrementOrDecrementOperation step => step.Target,
            _ => null,
        };
        if (target is not IPropertyReferenceOperation { Property.IsIndexer: true, Instance: IOperation on, Arguments: { Length: 1 } at } || !IsDictionary(on.Type)) return false;
        if (Fused(op, on.Type) is not INamedTypeSymbol fused) return true;
        string insert = Fn(fused, "Insert", 3);
        if (op is ISimpleAssignmentOperation { IsRef: false } simple)
        {
            var first = new List<string>();
            var (dictionary, given) = Asked(on, first, at[0].Value, simple.Value);
            foreach (string one in first) Line(one);
            if (first.Count == 0 && Looked(op, on, at[0].Value, simple.Value) is string near)
            {
                Line($"(do {line} (call {Fn(fused, "Put", 3)} (nonnull {dictionary}) (local {near}) {given[0]} {given[1]}))");
                return true;
            }
            Line($"(do {line} (call {insert} (nonnull {dictionary}) {given[0]} {given[1]} (bool 1)))");
            return true;
        }
        // Read and written: the dictionary and the key worked out once, as C# does.
        string held = Temp("dict"), key = Temp("key"), old = Temp("old");
        ITypeSymbol valueType = fused.TypeArguments[1];
        string kind = Value(valueType)!, keyKind = Value(fused.TypeArguments[0])!;
        string? next = op switch
        {
            ICompoundAssignmentOperation { IsChecked: false, OperatorMethod: null } compound when compound.InConversion.IsIdentity && compound.OutConversion.IsIdentity
                => Binary(op, compound.OperatorKind, valueType, $"(local {old})", Expression(compound.Value)),
            IIncrementOrDecrementOperation { IsChecked: false, OperatorMethod: null } step when Number(valueType) is "i32" or "u32" or "i64" or "u64" or "f32" or "f64"
                => Binary(op, step.Kind == OperationKind.Increment ? BinaryOperatorKind.Add : BinaryOperatorKind.Subtract, valueType, $"(local {old})",
                    Number(valueType) switch { "f32" => Literal(1f, "f32"), "f64" => Literal(1.0, "f64"), string whole => $"({whole} 1)", _ => "()" }),
            _ => null,
        };
        if (next == null)
        {
            Refuse(op, "this change of a dictionary's value");
            return true;
        }
        // With a key that could change something, the dictionary is found to be null after it (`Found` looks).
        Line($"(let {line} {held} {Value(fused)} {(Idle(at[0].Value) ? $"(nonnull {Expression(on)})" : Expression(on))})");
        Line($"(let {line} {key} {keyKind} {Key(at[0].Value)})");
        string place = Temp("slot");
        Line($"(let {line} {old} {kind} {Found(fused, $"(local {held})", $"(local {key})", place)})");
        // The slot is still the key's unless what is added could change the dictionary.
        Line(op is ICompoundAssignmentOperation { Value: var added } && !Idle(added)
            ? $"(do {line} (call {insert} (local {held}) (local {key}) {next} (bool 1)))"
            : $"(do {line} (call {Fn(fused, "Put", 3)} (local {held}) (local {place}) (local {key}) {next}))");
        return true;
    }

    // `foreach` over a dictionary, its `Keys` or its `Values`: its slots in order, each one
    // taken as it is reached (a value given anew in the body is not the one named), and a
    // key added meanwhile stops the step on the `foreach`'s line, as .NET throws.
    bool EachEntry(IForEachLoopOperation loop)
    {
        if (EachItem(loop)) return true;
        IOperation over = loop.Collection is IConversionOperation { IsImplicit: true, OperatorMethod: null } conversion ? conversion.Operand : loop.Collection;
        string part = "";
        if (over is IPropertyReferenceOperation { Property.Name: "Keys" or "Values", Instance: IOperation of } named && IsDictionary(of.Type))
            (part, over) = (named.Property.Name, of);
        if (!IsDictionary(over.Type) || loop.IsAsynchronous) return false;
        if (Fused(loop, over.Type) is not INamedTypeSymbol fused) return true;
        string kind = Value(fused)!, keyKind = Value(fused.TypeArguments[0])!, valueKind = Value(fused.TypeArguments[1])!;
        string held = Temp("dict"), version = Temp("version"), slot = Temp("slot");
        string keyAt = $"(call {Fn(fused, "KeyAt", 1)} (local {held}) (local {slot}))", valueAt = $"(call {Fn(fused, "ValueAt", 1)} (local {held}) (local {slot}))";
        var first = new List<string>();
        switch (loop.LoopControlVariable)
        {
            // A name of another type than the keys' or the values' own would be a conversion of each.
            case IVariableDeclaratorOperation { Symbol: var other } when !SymbolEqualityComparer.Default.Equals(Bind(other.Type), part == "Keys" ? fused.TypeArguments[0] : part == "Values" ? fused.TypeArguments[1] : Bind(other.Type))
                || (part == "" && !(Bind(other.Type) is INamedTypeSymbol { Name: "KeyValuePair", TypeArguments: { Length: 2 } both } && SymbolEqualityComparer.Default.Equals(Bind(both[0]), fused.TypeArguments[0]) && SymbolEqualityComparer.Default.Equals(Bind(both[1]), fused.TypeArguments[1]))):
            case IDeclarationExpressionOperation { Expression: ITupleOperation { Elements: { Length: 2 } typed } } when typed.Select((item, at) => item is ILocalReferenceOperation one && !SymbolEqualityComparer.Default.Equals(Bind(one.Type), fused.TypeArguments[at])).Any(differs => differs):
                Refuse(loop, "a `foreach` whose name is not of the keys' or the values' own type");
                return true;
            case IVariableDeclaratorOperation { Symbol: { RefKind: RefKind.None } local } when part != "":
                first.Add($"(let {line} {local.Name} {(part == "Keys" ? keyKind : valueKind)} {(part == "Keys" ? keyAt : valueAt)})");
                break;
            case IVariableDeclaratorOperation { Symbol: { RefKind: RefKind.None } pair }:
                pairs[pair] = pair.Name;
                first.Add($"(let {line} {pair.Name}.Key {keyKind} {keyAt})");
                first.Add($"(let {line} {pair.Name}.Value {valueKind} {valueAt})");
                break;
            case IDeclarationExpressionOperation { Expression: ITupleOperation { Elements: { Length: 2 } into } } when part == "":
                for (int at = 0; at < 2; at++)
                    if (into[at] is ILocalReferenceOperation named2) first.Add($"(let {line} {named2.Local.Name} {(at == 0 ? keyKind : valueKind)} {(at == 0 ? keyAt : valueAt)})");
                    else if (into[at] is not IDiscardOperation) { Refuse(loop, "taking apart what a `foreach` goes over this way"); return true; }
                break;
            default:
                Refuse(loop, "a `foreach` over a dictionary named this way");
                return true;
        }
        Line($"(let {line} {held} {kind} (nonnull {Expression(over)}))");
        Line($"(let {line} {version} i32 (field (local {held}) Version))");
        Line($"(let {line} {slot} i32 (i32 -1))");
        Line($"(loop {line}");
        Line(" (");
        Line(" )");
        Line($" ((seq bool ((if {line} (bin ne i32 (field (local {held}) Version) (local {version})) ((stop {line})) ()) (set {line} (local {slot}) (call {Fn(fused, "Next", 1)} (local {held}) (bin add i32 (local {slot}) (i32 1))))) (bin ge i32 (local {slot}) (i32 0))))");
        Line(" (");
        Line(" )");
        depth++;
        foreach (string one in first) Line(one);
        depth--;
        loops++;
        Block(loop.Body);
        loops--;
        Line(")");
        return true;
    }
}
