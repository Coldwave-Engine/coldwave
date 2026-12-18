// Fusion, a data file's table (the loaders are compiled, nothing is baked at
// export). `Data.Get` is the engine's call that gives the file's values as one text
// (`lib/Data.cs`); under .NET `Table.Read` makes a `Table` of it, and here the engine's own
// `FusedTable` (`lib/FusedTable.cs`), a `[FusionCompile]` class written in Fusion's C# and
// compiled with a script that uses it, makes the same table of the same text: every use of
// `Table` is a use of it, as a `Dictionary` is a `FusedDictionary`. So a table is an object
// of the step's arena, or of the persistent heap when a static field comes to hold what
// was read of it, placed and held to the escape proof as any object is.
//
// What it has: `Data.Get`, `Save.Get`, `Has`, `GetNumber`, `GetString`, `GetBool`, `Count`,
// `foreach` over `Paths`, and for `Save.Set` `new Table()`, `Set` and `Remove`. Where .NET
// throws (a table or a path that is null, a file the project has not, a number .NET does
// not read), the step stops on that line. See `Fusion.Walk.cs`.
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    const string HasTable = "a table in Fusion has `new Table()`, `Set`, `Remove`, `Has`, `GetNumber`, `GetString`, `GetBool`, `Count` and `foreach` over its `Paths`";

    // `Coldwave.Table`, what `Data.Get` gives.
    static bool IsTable(ITypeSymbol? type) => type is INamedTypeSymbol { Name: "Table", Arity: 0, ContainingNamespace: { Name: "Coldwave", ContainingNamespace: { IsGlobalNamespace: true } } };

    // The engine's own table, which a `Table` is under Fusion.
    static bool IsFusedTable(ITypeSymbol? type) => type is INamedTypeSymbol { Name: "FusedTable", Arity: 0, ContainingNamespace: { Name: "Coldwave", ContainingNamespace: { IsGlobalNamespace: true } } };

    // The table read of the text `Data.Get` was answered: a number in it that .NET's
    // `double.Parse` throws for stops the step on the line that asked, as .NET throws there.
    string? Tabled(string answer)
    {
        if (Lib("FusedTable") is not INamedTypeSymbol fused || Value(fused) is not string kind) return null;
        string read = Temp("table");
        return $"(seq {kind} ((let {line} {read} {kind} (call {Fn(fused, "Read", m => true)} (local {answer}))) {StopIf($"(field (local {read}) Bad)")}) (local {read}))";
    }

    // Expressions of a table; none for anything else.
    string? Tables(IOperation op)
    {
        switch (op)
        {
            case IObjectCreationOperation made when IsTable(made.Type):
                if (made.Arguments.Length > 0 || made.Initializer != null || Lib("FusedTable") is not INamedTypeSymbol empty) return Refuse(made, $"this way of making a `Table` ({HasTable})");
                return $"(call {Fn(empty, "Made", m => true)})";
            case IInvocationOperation { Instance: IOperation on, TargetMethod.Name: "Set" or "Remove" } change when IsTable(on.Type):
                return Changed(change, on);
            case IPropertyReferenceOperation { Instance: IOperation on } read when IsTable(on.Type):
                return Refuse(op, $"`Table.{read.Property.Name}` here ({HasTable})");
            case IInvocationOperation { Instance: IOperation on } call when IsTable(on.Type):
                if (Lib("FusedTable") is not INamedTypeSymbol fused || Value(fused) == null || Value(call.Type) is not string gives
                    || call.TargetMethod.Name is not ("Has" or "GetNumber" or "GetString" or "GetBool" or "Count"))
                    return Refuse(call, $"`Table.{call.TargetMethod.Name}` ({HasTable})");
                if (call.Arguments.Select((a, at) => a.Parameter?.Ordinal == at).Any(same => !same)) return Refuse(call, "naming what a method is given out of its order");
                // The table and what the call is given are worked out in the order written,
                // and kept when one could change something; then .NET finds the table to be
                // none, and the path (`Count` joins it to more, and none is the empty text).
                var given = call.Arguments.Select(a => a.Value).ToList();
                var before = new List<string>();
                bool kept = given.Any(one => !Idle(one));
                string self = kept ? Kept(on, before) : Expression(on);
                var asked = given.Select(one => kept ? Kept(one, before) : Expression(one)).ToList();
                if (call.TargetMethod.Name != "Count") asked[0] = $"(nonnull {asked[0]})";
                return After(before, gives, $"(call {Fn(fused, call.TargetMethod.Name, m => m.Parameters.Length == given.Count)} (nonnull {self}){string.Concat(asked.Select(one => " " + one))})");
            default:
                return null;
        }
    }

    // `Set` of a number, a truth or a text, and `Remove`: the table changed where it is, and
    // given back. The table and what the call is given are worked out in the order written,
    // then .NET finds the table or the path to be none.
    string Changed(IInvocationOperation change, IOperation on)
    {
        if (Lib("FusedTable") is not INamedTypeSymbol changed || Value(changed) is not string table) return Refuse(change, $"`Table.{change.TargetMethod.Name}` ({HasTable})");
        if (change.Arguments.Select((a, at) => a.Parameter?.Ordinal == at).Any(same => !same)) return Refuse(change, "naming what a method is given out of its order");
        var given = change.Arguments.Select(a => a.Value).ToList();
        var before = new List<string>();
        bool kept = given.Any(one => !Idle(one));
        string self = kept ? Kept(on, before) : Expression(on);
        var asked = given.Select(one => kept ? Kept(one, before) : Expression(one)).ToList();
        asked[0] = $"(nonnull {asked[0]})";
        if (change.TargetMethod.Name == "Remove") return After(before, table, $"(call {Fn(changed, "Remove", m => true)} (nonnull {self}) {asked[0]})");
        string? kind = Number(change.TargetMethod.Parameters[1].Type) switch { "f64" => "0", "bool" => "1", _ => IsText(change.TargetMethod.Parameters[1].Type) ? "2" : null };
        if (kind == null) return Refuse(change, $"`Table.Set` of a `{change.TargetMethod.Parameters[1].Type.ToDisplayString()}` ({HasTable})");
        string number = kind == "0" ? asked[1] : kind == "1" ? $"(if f64 {asked[1]} {Double(1)} {Double(0)})" : Double(0);
        string text = kind == "2" ? asked[1] : Text("");
        return After(before, table, $"(call {Fn(changed, "Set", m => true)} (nonnull {self}) {asked[0]} (i32 {kind}) {number} {text})");
    }

    // `foreach` over a table's `Paths`: each path in its turn, in ordinal order; a table
    // changed meanwhile stops the step as the loop goes on, after the last path too, as .NET
    // throws there.
    bool EachPath(IForEachLoopOperation loop)
    {
        IOperation over = loop.Collection is IConversionOperation { IsImplicit: true, OperatorMethod: null } conversion ? conversion.Operand : loop.Collection;
        if (over is not IPropertyReferenceOperation { Property.Name: "Paths", Instance: IOperation on } || !IsTable(on.Type) || loop.IsAsynchronous) return false;
        if (Lib("FusedTable") is not INamedTypeSymbol fused || Value(fused) is not string kind) return false;
        if (loop.LoopControlVariable is not IVariableDeclaratorOperation { Symbol: { RefKind: RefKind.None } local } || !IsText(local.Type))
        {
            Refuse(loop, "a `foreach` over a table's paths whose name is not a `string`");
            return true;
        }
        string held = Temp("table"), at = Temp("at"), version = Temp("version");
        Line($"(let {line} {held} {kind} (nonnull {Expression(on)}))");
        Line($"(let {line} {version} i32 (field (local {held}) Version))");
        Line($"(let {line} {at} i32 (i32 -1))");
        Line($"(loop {line}");
        Line(" (");
        Line(" )");
        Line($" ((seq bool ((if {line} (bin ne i32 (field (local {held}) Version) (local {version})) ((stop {line})) ()) (set {line} (local {at}) (bin add i32 (local {at}) (i32 1)))) (bin lt i32 (local {at}) (field (local {held}) Size))))");
        Line(" (");
        Line(" )");
        depth++;
        Line($"(let {line} {local.Name} str (call {Fn(fused, "PathAt", m => true)} (local {held}) (local {at})))");
        depth--;
        loops++;
        Block(loop.Body);
        loops--;
        Line(")");
        return true;
    }

    const string HasSorted = "a sorted set in Fusion is a `SortedSet<string>` made with nothing or with `StringComparer.Ordinal`, by the characters either way as .NET orders here: it has `new`, `Add`, `Contains`, `Count` and `foreach` over it";

    // `SortedSet<string>`: how a loader puts the names of a file's tables in order.
    static bool IsSorted(ITypeSymbol? type) => type is INamedTypeSymbol { Arity: 1, Name: "SortedSet" } named
        && named.ContainingNamespace?.ToDisplayString() == "System.Collections.Generic" && named.TypeArguments[0].SpecialType == SpecialType.System_String;

    // The engine's own sorted set of strings, and its set of strings (`Fusion.Library.cs`):
    // classes with no type parameters that are written only into a script that uses one.
    static bool IsFusedSorted(ITypeSymbol? type) => type is INamedTypeSymbol { Name: "FusedSorted" or "FusedStrings", Arity: 0, ContainingNamespace: { Name: "Coldwave", ContainingNamespace: { IsGlobalNamespace: true } } };

    // `StringComparer.Ordinal`, as what a sorted set compares by.
    static bool ByOrdinal(IOperation op)
    {
        while (op is IConversionOperation { OperatorMethod: null } conversion) op = conversion.Operand;
        return op is IPropertyReferenceOperation { Instance: null, Property: { Name: "Ordinal", ContainingType: { Name: "StringComparer", ContainingNamespace: { Name: "System" } } } };
    }

    // Expressions of a sorted set of strings; none for anything else.
    string? Sorted(IOperation op)
    {
        switch (op)
        {
            case IObjectCreationOperation made when IsSorted(made.Type):
                if (Lib("FusedSorted") is not INamedTypeSymbol fresh || Value(fresh) is not string kind) return Refuse(made, $"making a `{made.Type?.ToDisplayString()}`");
                // With no comparer its order is by code units too: the engine's .NET has no
                // culture, and a string's own order is its `CompareTo`.
                if (made.Arguments.Length > 1 || (made.Arguments.Length == 1 && !ByOrdinal(made.Arguments[0].Value)))
                    return Refuse(made, $"this way of making a `SortedSet<string>` ({HasSorted})");
                string held = Temp("sorted");
                var parts = new List<string> { $"(let {line} {held} {kind} (newobject {kind}))", $"(do {line} (call {Fn(fresh, ".ctor", m => m.Parameters.Length == 0)} (local {held})))" };
                foreach (IOperation each in made.Initializer?.Initializers ?? System.Collections.Immutable.ImmutableArray<IOperation>.Empty)
                {
                    if (each is not IInvocationOperation { TargetMethod.Name: "Add", Arguments: { Length: 1 } add }) return Refuse(each, "this way of filling a sorted set");
                    parts.Add($"(do {line} (call {Fn(fresh, "Add", m => true)} (local {held}) {Expression(add[0].Value)}))");
                }
                return $"(seq {kind} ({string.Join(" ", parts)}) (local {held}))";
            case IPropertyReferenceOperation { Instance: IOperation on } read when IsSorted(on.Type):
                if (Lib("FusedSorted") is not INamedTypeSymbol counted || Value(counted) == null || read.Property.Name != "Count") return Refuse(op, $"`SortedSet.{read.Property.Name}` ({HasSorted})");
                return $"(field (nonnull {Expression(on)}) Count)";
            case IInvocationOperation { Instance: IOperation on } call when IsSorted(on.Type):
                if (Lib("FusedSorted") is not INamedTypeSymbol fused || Value(fused) == null || call.Arguments.Length != 1 || call.TargetMethod.Name is not ("Add" or "Contains"))
                    return Refuse(call, $"`SortedSet.{call.TargetMethod.Name}` ({HasSorted})");
                // The set and the item in the order written; the set is found to be none after.
                IOperation item = call.Arguments[0].Value;
                var before = new List<string>();
                bool kept = !Idle(item);
                string self = kept ? Kept(on, before) : Expression(on), given = kept ? Kept(item, before) : Expression(item);
                return After(before, "bool", $"(call {Fn(fused, call.TargetMethod.Name, m => true)} (nonnull {self}) {given})");
            default:
                return null;
        }
    }

    // `foreach` over a sorted set: its items in order, each taken as it is reached, and an
    // `Add` meanwhile stops the step on the `foreach`'s line, as .NET throws.
    bool EachSorted(IForEachLoopOperation loop)
    {
        IOperation over = loop.Collection is IConversionOperation { IsImplicit: true, OperatorMethod: null } conversion ? conversion.Operand : loop.Collection;
        if (!IsSorted(over.Type) || loop.IsAsynchronous) return false;
        if (Lib("FusedSorted") is not INamedTypeSymbol fused || Value(fused) is not string kind) return false;
        if (loop.LoopControlVariable is not IVariableDeclaratorOperation { Symbol: { RefKind: RefKind.None } local } || !IsText(local.Type))
        {
            Refuse(loop, "a `foreach` over a sorted set whose name is not a `string`");
            return true;
        }
        string held = Temp("sorted"), version = Temp("version"), at = Temp("at");
        Line($"(let {line} {held} {kind} (nonnull {Expression(over)}))");
        Line($"(let {line} {version} i32 (field (local {held}) Version))");
        Line($"(let {line} {at} i32 (i32 -1))");
        Line($"(loop {line}");
        Line(" (");
        Line(" )");
        Line($" ((seq bool ({StopIf($"(bin ne i32 (field (local {held}) Version) (local {version}))")} (set {line} (local {at}) (bin add i32 (local {at}) (i32 1)))) (bin lt i32 (local {at}) (field (local {held}) Count))))");
        Line(" (");
        Line(" )");
        depth++;
        Line($"(let {line} {local.Name} str (call {Fn(fused, "ItemAt", m => true)} (local {held}) (local {at})))");
        depth--;
        loops++;
        Block(loop.Body);
        loops--;
        Line(")");
        return true;
    }
}
