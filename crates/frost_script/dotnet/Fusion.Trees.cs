// Fusion, the trees the walk writes, and what goes into them that is not a statement: a
// struct, a method's name, what a method touches of its columns, an operator, a constant.
// See `Fusion.Walk.cs`.
//
// The trees are text: lists in round brackets. Every statement carries the script's line;
// every operator carries the type it works on; every conversion is written out. Nothing in
// them is left to the reader to work out, so a code generator needs no C# to read them.
//
//   (struct Game (Turns i32) (Travelled f64))
//   (fn sim_step entry (params (value dt f32) (state game Game) (columns body (X f32 mut) (Vx f32))) (returns)
//     (for 25 i (i32 0) (rows body)
//       (set 26 (at body X (local i)) (bin add f32 (at body X (local i)) (bin mul f32 (at body Vx (local i)) (local dt))))))
//
// - `for (int i = a; i < b; i++)` whose body does not write `i`, and can change nothing
//   `b` reads (`Counted`), is `(for LINE i a b ...)`, with `b` read once. Any other `for`
//   is `(loop LINE (before) (condition) (after) ...)`.
// - `int` arithmetic wraps, as C#'s does outside `checked`; floats are written as they
//   are, with nothing fused. A float constant is written by its bits.
// - A column is as long as its component has rows, but for the two lists the world keeps
//   by slot (`RowOfSlot`, `UsesOfSlot`), which are written `(RowOfSlot i32 own)` in what a
//   method takes: each comes with a length of its own, `(len part RowOfSlot)`.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    /// The trees for everything walked so far.
    public string Code => string.Concat(Verdicts.Where(v => v.Compiled && !v.Spare).Select(v => v.Text)) + code.ToString();

    /// The script's own file, when what is walked is a script with the game's libraries:
    /// only a `Step` of that file is the step.
    public SyntaxTree? Script;

    /// Which entry is the step, and what world part each columns parameter stands for; and
    /// which are the script's `OnScene` and `OnRestore`, when it has them. Kept apart from
    /// Code so tools that inspect every entry still read the same trees.
    public string Steps
    {
        get
        {
            (IMethodSymbol Method, string Function, List<string> Takes) Compiled(System.Func<IMethodSymbol, bool> which) => Entries.FirstOrDefault(e => which(e.Method)
                && (Script == null || e.Method.Locations.Any(l => l.SourceTree == Script)) && Verdicts.Any(v => v.Compiled && SymbolEqualityComparer.Default.Equals(v.Method, e.Method)));
            var step = Compiled(method => method.Name == "Step" && method.ReturnsVoid);
            var scene = Compiled(Scene);
            // `OnRestore` takes nothing, and so is no entry by what it takes: it is found by its name.
            var restore = Verdicts.FirstOrDefault(v => v.Compiled && Restore(v.Method));
            return step.Method == null ? "" : $"(step {step.Function}{string.Concat(step.Method.Parameters.Where(p => IsColumns(p.Type)).Select(p => $" ({p.Name} {p.Type.Name.Substring(0, p.Type.Name.Length - "Columns".Length)})"))})\n"
                + (scene.Method == null ? "" : $"(scene {scene.Function})\n")
                + (restore == null ? "" : $"(restore {restore.Function})\n");
        }
    }

    /// The script's `OnScene(string scene)` or `OnScene(string scene, ref State state)`, which
    /// the engine calls as a scene starts (`Generator.cs` holds a script's to that shape).
    bool Scene(IMethodSymbol method) => method is { Name: "OnScene", IsStatic: true, DeclaredAccessibility: Accessibility.Public, ReturnsVoid: true, Parameters.Length: 1 or 2 }
        && (Script == null || method.Locations.Any(l => l.SourceTree == Script))
        && method.Parameters[0] is { RefKind: RefKind.None, Type.SpecialType: SpecialType.System_String }
        && (method.Parameters.Length == 1 || (method.Parameters[1].RefKind == RefKind.Ref && IsState(method.Parameters[1].Type)));

    /// The script's `Step(float dt)` that is lent nothing and keeps nothing: the engine's all
    /// the same, in the script's own file (elsewhere it is a method like any other).
    bool Bare(IMethodSymbol method) => Script != null && method is { Name: "Step", IsStatic: true, Parameters.Length: 1 } && method.Parameters[0] is { RefKind: RefKind.None, Type.SpecialType: SpecialType.System_Single }
        && method.Locations.Any(l => l.SourceTree == Script);

    /// The script's `public static void OnRestore()`, which the engine calls after the game was
    /// put back to another moment, before the script next steps (`Generator.cs` holds it so).
    bool Restore(IMethodSymbol method) => method is { Name: "OnRestore", IsStatic: true, DeclaredAccessibility: Accessibility.Public, ReturnsVoid: true, Parameters.Length: 0 }
        && (Script == null || method.Locations.Any(l => l.SourceTree == Script));

    void Line(string text) => code.Append(new string(' ', depth * 2)).Append(text).Append('\n');

    void Uses(INamedTypeSymbol type)
    {
        if (structs.Contains(type, SymbolEqualityComparer.Default)) return;
        structs.Add(type);
        // A struct or a class with type parameters: its methods are written for these types.
        if (Generic(type) || IsFusedTable(type) || IsFusedSorted(type)) Instance(type);
    }

    // What a value is before anything is put in it: no object, array or list; the empty span.
    string Zero(ITypeSymbol type) => ZeroOf(Bind(type)!);

    string ZeroOf(ITypeSymbol type) => LaneKind(type) is string lanes ? Splat(lanes, LaneZero(lanes)) : Collection(type) == "Span" && Value(ElementOf(type)) is string of ? $"(span (null {of}[]))"
        : InArena(type) ? $"(null {Value(type) ?? "()"})" : IsDelegate(type) && Delegate(type) is string kind ? NoDelegate(kind) : Number(type) switch
    {
        "bool" => "(bool 0)",
        "i32" => "(i32 0)",
        "u32" => "(u32 0)",
        "i64" => "(i64 0)",
        "u64" => "(u64 0)",
        "f32" => "(f32 0x00000000)",
        "f64" => "(f64 0x0000000000000000)",
        _ => $"(new {Value(type) ?? type.Name}{string.Concat(Parts(type).Select(f => $" ({f.Name} {Zero(f.Type)})"))})",
    };

    void Struct(INamedTypeSymbol type)
    {
        // What a script keeps starts at zeros when there is no .NET to start it: a struct
        // that starts at anything else would be one game under .NET and another without.
        if (IsState(type))
        {
            const string why = "what a `[FusionCompile]` class keeps starts at zeros, because with no .NET under it nothing runs before the first step";
            foreach (IFieldSymbol field in Fields(type))
                if (Owned.Declared(field).FirstOrDefault()?.GetSyntax() is VariableDeclaratorSyntax { Initializer: not null } declared)
                    Refuse(field.Locations[0], $"`{field.Name}` of `{type.Name}` is given a value where it is declared (`{First(declared)}`), and {why}. Take the value away and set `{field.Name}` in the first step");
            foreach (IMethodSymbol made in type.InstanceConstructors.Where(made => !made.IsImplicitlyDeclared))
                Refuse(made.Locations[0], $"`{type.Name}` has a constructor, and {why}. Take the constructor away and set the fields in the first step");
        }
        // An interface is a class of the one field every class it may be has first.
        if (IsFace(type))
        {
            Line($"(class {Named(type)} (class.id i32))");
            return;
        }
        var fields = IsObject(type) ? ClassFields(type) : new List<string>();
        foreach (IFieldSymbol field in IsObject(type) ? Enumerable.Empty<IFieldSymbol>() : Fields(type))
        {
            string? value = Value(field.Type);
            if (value == null) Refuse(field.Locations[0], $"a field of type {Spoken(field.Type)} is not in Fusion, the part of C# that runs with no .NET under it: `{field.Name}` of `{type.Name}`");
            fields.Add($" ({FieldName(field)} {value ?? "()"})");
        }
        Line($"({(IsObject(type) ? "class" : "struct")} {Spelled(type)}{string.Concat(fields)})");
    }

    // What each method touches of the columns it is given, by parameter and field, and
    // whether it writes it: its own uses and, through every call that hands its columns on,
    // the callee's. Found once for all the methods a method can reach.
    readonly Dictionary<IMethodSymbol, Dictionary<(int Parameter, IFieldSymbol Field), bool>> touches
        = new Dictionary<IMethodSymbol, Dictionary<(int, IFieldSymbol), bool>>(SymbolEqualityComparer.Default);

    Dictionary<(int Parameter, IFieldSymbol Field), bool> Touches(IMethodSymbol method)
    {
        if (touches.TryGetValue(method, out var known)) return known;
        var reached = new List<(IMethodSymbol Method, List<IInvocationOperation> Calls)>();
        var stands = new Dictionary<IMethodSymbol, System.Func<IParameterSymbol, IParameterSymbol>>(SymbolEqualityComparer.Default);
        var next = new Queue<IMethodSymbol>();
        next.Enqueue(method);
        while (next.Count > 0)
        {
            IMethodSymbol one = next.Dequeue();
            if (touches.ContainsKey(one)) continue;
            var own = touches[one] = new Dictionary<(int, IFieldSymbol), bool>();
            var calls = new List<IInvocationOperation>();
            IOperation? body = null;
            if (Owned.Declared(one).FirstOrDefault()?.GetSyntax() is MethodDeclarationSyntax syntax)
                body = (syntax.SyntaxTree == model.SyntaxTree ? model : Owned.Model(model.Compilation, syntax.SyntaxTree)).GetOperation(syntax);
            // A `Parallel` loop's body names the part it is handed by a parameter of its own (`Fusion.Parallel.cs`).
            var handed = new Dictionary<IParameterSymbol, IParameterSymbol>(SymbolEqualityComparer.Default);
            foreach (IInvocationOperation looped in body?.Descendants().OfType<IInvocationOperation>() ?? Enumerable.Empty<IInvocationOperation>())
                if (IsParallel(looped.TargetMethod) && looped.Arguments.Length == 4 && looped.Arguments[2].Value is IParameterReferenceOperation part
                    && looped.Arguments[3].Value.DescendantsAndSelf().OfType<IAnonymousFunctionOperation>().FirstOrDefault() is { Symbol.Parameters.Length: 2 } lambda)
                    handed[lambda.Symbol.Parameters[1]] = handed.TryGetValue(part.Parameter, out IParameterSymbol? above) ? above : part.Parameter;
            IParameterSymbol Standing(IParameterSymbol named) => handed.TryGetValue(named, out IParameterSymbol? part) ? part : named;
            stands[one] = Standing;
            foreach (IOperation op in body?.Descendants() ?? Enumerable.Empty<IOperation>())
            {
                if (op is IFieldReferenceOperation { Instance: IParameterReferenceOperation owner } field && IsColumns(owner.Type) && field.Field.Name != "Rows")
                {
                    var key = (Standing(owner.Parameter).Ordinal, field.Field);
                    own[key] = (own.TryGetValue(key, out bool wrote) && wrote) || Written(field);
                }
                else if (op is IObjectCreationOperation) Bundles(op, own);
                else if (op is IInvocationOperation { Instance: null } call && call.TargetMethod.IsStatic && Ours(call.TargetMethod))
                {
                    calls.Add(call);
                    next.Enqueue(call.TargetMethod);
                }
            }
            reached.Add((one, calls));
        }
        // Handed on until nothing more is added: a method touches what the methods it
        // gives its columns to touch.
        for (bool more = true; more;)
        {
            more = false;
            foreach (var (from, calls) in reached)
                foreach (IInvocationOperation call in calls)
                    foreach (IArgumentOperation argument in call.Arguments)
                    {
                        if (argument.Parameter is not IParameterSymbol to || !IsColumns(to.Type) || argument.Value is not IParameterReferenceOperation mine) continue;
                        foreach (var theirs in touches[call.TargetMethod].Where(t => t.Key.Parameter == to.Ordinal).ToList())
                        {
                            var key = (stands[from](mine.Parameter).Ordinal, theirs.Key.Field);
                            bool had = touches[from].TryGetValue(key, out bool wrote);
                            if (had && (wrote || !theirs.Value)) continue;
                            touches[from][key] = theirs.Value;
                            more = true;
                        }
                    }
        }
        return touches[method];
    }

    // A method's name in the trees: its class and its own, in small letters. Of several
    // methods of one name in a class, the second has `_2` after it, and so on.
    // An instance of a generic (`Fusion.Generic.cs`) has its types after its type's name and
    // after its own: `pair<f32>_sum`, `util_max<i32>`.
    static string Function(IMethodSymbol method)
    {
        if (Nested(method)) return Lifted(method.OriginalDefinition);
        var named = method.ContainingType.OriginalDefinition.GetMembers(method.Name).OfType<IMethodSymbol>().ToList();
        int at = named.FindIndex(one => SymbolEqualityComparer.Default.Equals(one, method.OriginalDefinition));
        string own = method.IsGenericMethod ? "<" + string.Join(",", method.TypeArguments.Select(Spelled)) + ">" : "";
        return (Whole(method.ContainingType) ? Named(method.ContainingType) : method.ContainingType.Name.ToLowerInvariant()) + Arguments(method.ContainingType) + "_" + method.Name.ToLowerInvariant() + (at > 0 ? "_" + (at + 1) : "") + own;
    }

    // Whether this use of a column is the target of a write: `column[i] = ...`, `+=`, `++`,
    // or a `ref` to the row, which may be written through.
    static bool Written(IFieldReferenceOperation column)
    {
        // `v.CopyTo(part.Column.Slice(i))`: four rows written (`Fusion.Lanes.cs`).
        if (column.Parent is IInvocationOperation { TargetMethod.Name: "Slice" } slice && slice.Parent is IArgumentOperation { Parameter.Name: "destination", Parent: IInvocationOperation { TargetMethod.Name: "CopyTo" } copy } && OfVectors(copy.TargetMethod))
            return true;
        if (column.Parent is not IPropertyReferenceOperation element || element.Property.Name == "Length") return false;
        return element.Parent switch
        {
            IAssignmentOperation assignment => assignment.Target == element,
            IIncrementOrDecrementOperation => true,
            _ => element.Syntax.Parent is RefExpressionSyntax,
        };
    }

    string Binary(IOperation op, BinaryOperatorKind kind, ITypeSymbol? operands, string left, string right)
    {
        string? type = Number(operands);
        if (type == null) return Refuse(op, $"an operator on `{operands?.ToDisplayString()}`");
        if (kind == BinaryOperatorKind.ConditionalAnd) return $"(andalso {left} {right})";
        if (kind == BinaryOperatorKind.ConditionalOr) return $"(orelse {left} {right})";
        string? compare = kind switch
        {
            BinaryOperatorKind.LessThan when type != "bool" => "lt",
            BinaryOperatorKind.LessThanOrEqual when type != "bool" => "le",
            BinaryOperatorKind.GreaterThan when type != "bool" => "gt",
            BinaryOperatorKind.GreaterThanOrEqual when type != "bool" => "ge",
            BinaryOperatorKind.Equals => "eq",
            BinaryOperatorKind.NotEquals => "ne",
            _ => null,
        };
        if (compare != null) return $"(bin {compare} {type} {left} {right})";
        // `&`, `|` and `^`: on an `int`, a `uint` and a `bool`.
        string? bits = kind switch
        {
            BinaryOperatorKind.And => "and",
            BinaryOperatorKind.Or => "or",
            BinaryOperatorKind.ExclusiveOr => "xor",
            _ => null,
        };
        if (bits != null && type is "i32" or "u32" or "bool" or "i64" or "u64") return $"(bin {bits} {type} {left} {right})";
        // A `long` is shifted by the low six bits of its count, which is an `int`.
        if (type is "i64" or "u64" && kind is BinaryOperatorKind.LeftShift or BinaryOperatorKind.RightShift or BinaryOperatorKind.UnsignedRightShift)
            return $"(bin {(kind == BinaryOperatorKind.LeftShift ? "shl" : kind == BinaryOperatorKind.RightShift ? "shr" : "shru")} {type} {left} (conv i32 {type} {right}))";
        // A shift uses the low five bits of its count. `>>` brings in the sign's bit on an
        // `int` and zeros on a `uint`; `>>>` zeros always. `int` and `uint` wrap unless told
        // to check; dividing by zero stops the step. `%` on floats is the remainder with the
        // dividend's sign, exact.
        string? arithmetic = kind switch
        {
            BinaryOperatorKind.LeftShift when type is "i32" or "u32" => "shl",
            BinaryOperatorKind.RightShift when type is "i32" or "u32" => "shr",
            BinaryOperatorKind.UnsignedRightShift when type is "i32" or "u32" => "shru",
            BinaryOperatorKind.Add => "add",
            BinaryOperatorKind.Subtract => "sub",
            BinaryOperatorKind.Multiply => "mul",
            BinaryOperatorKind.Divide => "div",
            BinaryOperatorKind.Remainder => "rem",
            _ => null,
        };
        return arithmetic == null || type == "bool" ? Refuse(op, $"`{kind}` on `{operands?.ToDisplayString()}`") : Cut(operands, $"(bin {arithmetic} {type} {left} {right})");
    }

    // A constant, to the bit: a float is written by its bits.
    static string Literal(object value, string type) => value switch
    {
        bool on => on ? "(bool 1)" : "(bool 0)",
        int whole => $"(i32 {whole.ToString(CultureInfo.InvariantCulture)})",
        uint whole => $"(u32 {whole.ToString(CultureInfo.InvariantCulture)})",
        byte small => $"(u32 {small.ToString(CultureInfo.InvariantCulture)})",
        char unit => $"(char {((int)unit).ToString(CultureInfo.InvariantCulture)})",
        long wide => $"(i64 {wide.ToString(CultureInfo.InvariantCulture)})",
        ulong wide => $"(u64 {wide.ToString(CultureInfo.InvariantCulture)})",
        float single => $"(f32 0x{BitConverter.ToUInt32(BitConverter.GetBytes(single), 0):x8})",
        double number => $"(f64 0x{(ulong)BitConverter.DoubleToInt64Bits(number):x16})",
        _ => "()",
    };
}
