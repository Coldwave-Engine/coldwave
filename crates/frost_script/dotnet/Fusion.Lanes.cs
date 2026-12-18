// Fusion, .NET's own vectors: `System.Runtime.Intrinsics.Vector128<float>`, `<int>` and
// `<uint>`, and `System.Numerics.Vector4`, each a value of four lanes in the trees (`f32x4`,
// `i32x4`, `u32x4`), each operation one vector instruction of the module. Only what gives
// the same bits on every processor .NET runs on and in a browser is here: a lane's own
// arithmetic, comparisons (a lane of every bit set where one holds), the lesser and the
// greater (.NET's since .NET 9: a not-a-number if either is one, -0 below 0), rounding,
// conversions that stop at the ends, bits and shifts. A dot product, a length and a sum of
// floats add their lanes in another order on each processor, so they are refused by name.
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    // The kind of a vector type as the trees name it, or none.
    static string? LaneKind(ITypeSymbol? type) => Bind(type) switch
    {
        INamedTypeSymbol { Name: "Vector4", ContainingNamespace: { Name: "Numerics", ContainingNamespace: { Name: "System", ContainingNamespace.IsGlobalNamespace: true } } } => "f32x4",
        INamedTypeSymbol { Name: "Vector128", Arity: 1, ContainingNamespace: { Name: "Intrinsics", ContainingNamespace: { Name: "Runtime", ContainingNamespace: { Name: "System", ContainingNamespace.IsGlobalNamespace: true } } } } v => v.TypeArguments[0].SpecialType switch
        {
            SpecialType.System_Single => "f32x4",
            SpecialType.System_Int32 => "i32x4",
            SpecialType.System_UInt32 => "u32x4",
            _ => null,
        },
        _ => null,
    };

    // The type of one lane of a kind.
    static string Lane(string kind) => kind[..3];

    // Whether a method is one of the static class `Vector128`'s or of `Vector4`'s.
    static bool OfVectors(IMethodSymbol method) => method.ContainingType is { Name: "Vector128", Arity: 0, ContainingNamespace: { Name: "Intrinsics", ContainingNamespace.Name: "Runtime" } }
        || LaneKind(method.ContainingType) != null;

    // A vector's operation, or none when `op` is none of them.
    string? Lanes(IOperation op)
    {
        switch (op)
        {
            case IBinaryOperation { OperatorMethod: IMethodSymbol by } binary when LaneKind(by.ContainingType) is string kind:
                return LanesBinary(op, binary.OperatorKind, kind, binary.LeftOperand, binary.RightOperand);
            case IUnaryOperation { OperatorMethod: IMethodSymbol by } unary when LaneKind(by.ContainingType) is string kind:
                return unary.OperatorKind switch
                {
                    UnaryOperatorKind.Plus => Expression(unary.Operand),
                    UnaryOperatorKind.Minus => $"(neg {kind} {Expression(unary.Operand)})",
                    UnaryOperatorKind.BitwiseNegation => Whole(op, kind, unary.Operand) ?? $"(bitnot {kind} {Expression(unary.Operand)})",
                    _ => Refuse(op, $"`{unary.OperatorKind}` of a vector"),
                };
            // `Vector128<float>.Zero`, `.One`, `.AllBitsSet`, `.Count`; `Vector4.Zero`, `.One`, `.UnitX` to `.UnitW`.
            case IPropertyReferenceOperation { Instance: null, Property: var property } when LaneKind(property.ContainingType) is string kind:
                return property.Name switch
                {
                    "Zero" => Splat(kind, LaneZero(kind)),
                    "One" => Splat(kind, LaneOne(kind)),
                    "AllBitsSet" => Splat(kind, kind switch { "f32x4" => "(f32 0xffffffff)", "i32x4" => "(i32 -1)", _ => "(u32 4294967295)" }),
                    "Count" => "(i32 4)",
                    "UnitX" or "UnitY" or "UnitZ" or "UnitW" => $"(vec with.{"XYZW".IndexOf(property.Name[4])} {kind} {Splat(kind, LaneZero(kind))} {LaneOne(kind)})",
                    _ => Refuse(op, $"`{property.Name}` of a vector"),
                };
            // `v[2]`: a lane, of a written number.
            case IPropertyReferenceOperation { Instance: IOperation on, Property.IsIndexer: true } lane when LaneKind(on.Type) is string kind:
                return lane.Arguments[0].Value.ConstantValue is { HasValue: true, Value: int at and >= 0 and < 4 }
                    ? $"(vec get.{at} {kind} {Expression(on)})"
                    : Refuse(op, "a lane of a vector that is not a written number from 0 to 3");
            // `v.X` of a `Vector4`: its lane.
            case IFieldReferenceOperation { Instance: IOperation holder, Field: var field } when LaneKind(holder.Type) is string kind && field.Name is "X" or "Y" or "Z" or "W":
                return $"(vec get.{"XYZW".IndexOf(field.Name)} {kind} {Expression(holder)})";
            case IObjectCreationOperation { Constructor: IMethodSymbol made } created when LaneKind(created.Type) is string kind:
                var given = created.Arguments.Select(a => a.Value).ToList();
                if (given.Count == 0) return Splat(kind, LaneZero(kind));
                if (given.Count == 1 && Number(given[0].Type) == "f32") return $"(vec splat {kind} {Expression(given[0])})";
                if (given.Count == 4 && given.All(g => Number(g.Type) == "f32")) return $"(vec make {kind}{string.Concat(given.Select(g => " " + Expression(g)))})";
                return Refuse(op, "this way of making a `Vector4`");
            case IDefaultValueOperation zeros when LaneKind(zeros.Type) is string kind:
                return Splat(kind, LaneZero(kind));
            case IInvocationOperation { Instance: null, TargetMethod: var method } call when OfVectors(method):
                return LanesCall(call, method);
            case IInvocationOperation { Instance: IOperation on } call when LaneKind(on.Type) != null:
                return Refuse(op, LanesRefused(call.TargetMethod));
            default:
                return null;
        }
    }

    static string LaneZero(string kind) => kind == "f32x4" ? "(f32 0x00000000)" : $"({Lane(kind)} 0)";
    static string LaneOne(string kind) => kind == "f32x4" ? "(f32 0x3f800000)" : $"({Lane(kind)} 1)";
    static string Splat(string kind, string lane) => $"(vec splat {kind} {lane})";

    // A number given where a vector is wanted (`v * 2f`): in every lane.
    string Spread(string kind, IOperation given) => LaneKind(given.Type) != null ? Expression(given) : Splat(kind, Expression(given));

    // `left OP right`, of two vectors or a vector and a number (`*` and `/`); `said` is
    // the left as already written, for `+=`.
    string LanesBinary(IOperation op, BinaryOperatorKind kind, string of, IOperation left, IOperation right, string? said = null)
    {
        string a = said ?? Spread(of, left), b;
        switch (kind)
        {
            case BinaryOperatorKind.LeftShift:
            case BinaryOperatorKind.RightShift:
            case BinaryOperatorKind.UnsignedRightShift:
                if (of == "f32x4") return Refuse(op, "a shift of a vector of floats");
                string shift = kind == BinaryOperatorKind.LeftShift ? "shl" : kind == BinaryOperatorKind.RightShift && of == "i32x4" ? "shr" : "shru";
                return $"(vec {shift} {of} {a} {Expression(right)})";
        }
        b = Spread(of, right);
        if (kind is BinaryOperatorKind.And or BinaryOperatorKind.Or && Whole(op, of, left, right, either: true) is string refused) return refused;
        if (kind is BinaryOperatorKind.ExclusiveOr && Whole(op, of, left, right) is string refusedToo) return refusedToo;
        return kind switch
        {
            BinaryOperatorKind.Add => $"(bin add {of} {a} {b})",
            BinaryOperatorKind.Subtract => $"(bin sub {of} {a} {b})",
            BinaryOperatorKind.Multiply => $"(bin mul {of} {a} {b})",
            BinaryOperatorKind.Divide when of == "f32x4" => $"(bin div {of} {a} {b})",
            BinaryOperatorKind.And => $"(bin and {of} {a} {b})",
            BinaryOperatorKind.Or => $"(bin or {of} {a} {b})",
            BinaryOperatorKind.ExclusiveOr => $"(bin xor {of} {a} {b})",
            // `==` of two vectors: whether every lane is equal; `!=`, whether one is not.
            BinaryOperatorKind.Equals => $"(vec all {of} (bin eq {of} {a} {b}))",
            BinaryOperatorKind.NotEquals => $"(not bool (vec all {of} (bin eq {of} {a} {b})))",
            _ => Refuse(op, $"`{kind}` of vectors of `{Lane(of)}`"),
        };
    }

    // Where four lanes are read or written: `part.Column.Slice(i)` or `[i..]`, an array or a span
    // (`array`, `array.AsSpan(i)`, `span.Slice(i)`), or an array and an index given apart
    // (`Vector128.Create(array, i)`). The place of the first element, or none.
    string? Four(IOperation of, IOperation? at)
    {
        while (of is IConversionOperation { IsImplicit: true } widened) of = widened.Operand;
        if (at == null && of is IInvocationOperation { TargetMethod.Name: "Slice" or "AsSpan", Arguments.Length: 1 or 2 } cut)
        {
            var sliced = cut.Instance ?? cut.Arguments[0].Value;
            var start = cut.Instance == null ? (cut.Arguments.Length == 2 ? cut.Arguments[1].Value : null) : cut.Arguments[0].Value;
            if (start == null || (cut.TargetMethod.Name == "AsSpan") != (cut.Instance == null)) return null;
            (of, at) = (sliced, start);
        }
        // `span[i..]`: from `i` to the end.
        if (at == null && of is IImplicitIndexerReferenceOperation { Argument: IRangeOperation { LeftOperand: IConversionOperation { IsImplicit: true, Operand: var from }, RightOperand: null } } range && Number(from.Type) == "i32")
            (of, at) = (range.Instance, from);
        string index = at == null ? "(i32 0)" : Expression(at);
        if (of is IFieldReferenceOperation { Instance: IOperation owner, Field: var column } && Part(owner) is string part && column.Name != "Rows")
            return $"(at {part} {column.Name} {index})";
        return Arena(of.Type) != null && Collection(of.Type) is null or "Span" && ElementOf(of.Type) is ITypeSymbol { SpecialType: not SpecialType.System_Byte } element && Number(element) is "f32" or "i32" or "u32"
            ? $"(index {Expression(of)} {index})" : null;
    }

    // A static method of `Vector128` or of `Vector4`.
    string LanesCall(IInvocationOperation call, IMethodSymbol method)
    {
        var given = call.Arguments.Select(a => a.Value).ToList();
        string? kind = LaneKind(method.ReturnType) ?? (given.Count > 0 ? LaneKind(given[0].Type) : null);
        if (kind == null) return Refuse(call, $"`{method.Name}` of vectors of this type");
        string Of(int at) => Spread(kind, given[at]);
        string? At(int at) => given[at].ConstantValue is { HasValue: true, Value: int n } && n is >= 0 and < 4 ? n.ToString() : null;
        bool floats = kind == "f32x4";
        string? said = (method.Name, given.Count) switch
        {
            ("Create", 1) when Four(given[0], null) is string place => $"(vec load {kind} {place})",
            ("Create", 2) when Four(given[0], given[1]) is string place => $"(vec load {kind} {place})",
            ("CopyTo", 2) when Four(given[1], null) is string place => $"(vec store {kind} {Of(0)} {place})",
            ("CopyTo", 3) when Four(given[1], given[2]) is string place => $"(vec store {kind} {Of(0)} {place})",
            ("Create", 1) when Number(given[0].Type) is string => $"(vec splat {kind} {Expression(given[0])})",
            ("Create", 4) when given.All(g => Number(g.Type) is string) => $"(vec make {kind}{string.Concat(given.Select(g => " " + Expression(g)))})",
            ("Add", 2) => $"(bin add {kind} {Of(0)} {Of(1)})",
            ("Subtract", 2) => $"(bin sub {kind} {Of(0)} {Of(1)})",
            ("Multiply", 2) => $"(bin mul {kind} {Of(0)} {Of(1)})",
            ("Divide", 2) when floats => $"(bin div {kind} {Of(0)} {Of(1)})",
            ("Negate", 1) => $"(neg {kind} {Of(0)})",
            ("Abs", 1) => kind == "u32x4" ? Of(0) : $"(abs {kind} {Of(0)})",
            ("Sqrt" or "SquareRoot", 1) when floats => $"(sqrt {kind} {Of(0)})",
            ("Floor", 1) when floats => $"(floor {kind} {Of(0)})",
            ("Ceiling", 1) when floats => $"(ceil {kind} {Of(0)})",
            ("Truncate", 1) when floats => $"(trunc {kind} {Of(0)})",
            ("Round", 1) when floats => $"(nearest {kind} {Of(0)})",
            ("Min", 2) => $"(bin min {kind} {Of(0)} {Of(1)})",
            ("Max", 2) => $"(bin max {kind} {Of(0)} {Of(1)})",
            ("Equals", 2) => $"(bin eq {kind} {Of(0)} {Of(1)})",
            ("LessThan", 2) => $"(bin lt {kind} {Of(0)} {Of(1)})",
            ("LessThanOrEqual", 2) => $"(bin le {kind} {Of(0)} {Of(1)})",
            ("GreaterThan", 2) => $"(bin gt {kind} {Of(0)} {Of(1)})",
            ("GreaterThanOrEqual", 2) => $"(bin ge {kind} {Of(0)} {Of(1)})",
            ("EqualsAll", 2) => $"(vec all {kind} (bin eq {kind} {Of(0)} {Of(1)}))",
            ("BitwiseAnd", 2) => $"(bin and {kind} {Of(0)} {Of(1)})",
            ("BitwiseOr", 2) => $"(bin or {kind} {Of(0)} {Of(1)})",
            ("Xor", 2) => $"(bin xor {kind} {Of(0)} {Of(1)})",
            ("AndNot", 2) => $"(vec andnot {kind} {Of(0)} {Of(1)})",
            ("OnesComplement", 1) => $"(bitnot {kind} {Of(0)})",
            ("ConditionalSelect", 3) => $"(vec select {kind} {Of(0)} {Of(1)} {Of(2)})",
            ("ShiftLeft", 2) when !floats => $"(vec shl {kind} {Of(0)} {Expression(given[1])})",
            ("ShiftRightArithmetic", 2) when !floats => $"(vec {(kind == "i32x4" ? "shr" : "shru")} {kind} {Of(0)} {Expression(given[1])})",
            ("ShiftRightLogical", 2) when !floats => $"(vec shru {kind} {Of(0)} {Expression(given[1])})",
            ("Sum", 1) when !floats => $"(vec sum {kind} {Of(0)})",
            ("GetElement", 2) when At(1) is string at => $"(vec get.{at} {kind} {Of(0)})",
            ("WithElement", 3) when At(1) is string at => $"(vec with.{at} {kind} {Of(0)} {Expression(given[2])})",
            ("ToScalar", 1) => $"(vec get.0 {kind} {Of(0)})",
            _ => null,
        };
        // The bits of floats, as `Whole` says.
        string? whole = (method.Name, given.Count) switch
        {
            ("BitwiseAnd" or "BitwiseOr", 2) => Whole(call, kind, given[0], given[1], either: true),
            ("Xor", 2) => Whole(call, kind, given[0], given[1]),
            ("AndNot", 2) or ("ConditionalSelect", 3) => Whole(call, kind, given[method.Name == "AndNot" ? 1 : 0]),
            ("OnesComplement", 1) => Whole(call, kind, given[0]),
            _ => null,
        };
        if (whole != null) return whole;
        if (said != null) return said;
        // A vector of one kind as another: the same bits, or each lane converted.
        if (LaneKind(method.ReturnType) is string to && given.Count == 1 && LaneKind(given[0].Type) is string from)
        {
            switch (method.Name)
            {
                // Whole numbers as whole numbers of the other sign: the same bits. Floats are
                // never seen as whole numbers, nor whole numbers made floats bit for bit: a
                // step reads no not-a-number's bits (`emit/held.rs`).
                case "As" or "AsSingle" or "AsInt32" or "AsUInt32" or "AsVector4" or "AsVector128":
                    if (from == to) return Expression(given[0]);
                    return from != "f32x4" && to != "f32x4" ? $"(conv {from} {to} {Expression(given[0])})"
                        : Refuse(call, $"`{method.Name}` between floats and whole numbers (the bits of a float that is not a number differ from one processor to the next, and a step never reads them)");
                // A float to a whole number goes towards zero and stops at the nearest end,
                // and what is not a number is 0, as .NET's own since .NET 9.
                case "ConvertToSingle" or "ConvertToInt32" or "ConvertToUInt32" when from != to:
                    return $"(conv {from} {to} {Expression(given[0])})";
            }
        }
        return Refuse(call, LanesRefused(method));
    }

    // Floats meet bits whole or not at all: for a vector of floats, a refusal unless each
    // of `masks` is a mask (every bit of each lane set or clear, as a compare gives), or
    // with `either`, one of them is. Then every lane comes out as it was, as a mask's, or
    // zero, and a not-a-number's own bits never decide anything (`emit/held.rs`).
    string? Whole(IOperation op, string kind, params IOperation[] masks) => Whole(op, kind, masks, false);
    string? Whole(IOperation op, string kind, IOperation a, IOperation b, bool either) => Whole(op, kind, new[] { a, b }, either);
    string? Whole(IOperation op, string kind, IOperation[] masks, bool either)
    {
        if (kind != "f32x4" || (either ? masks.Any(m => Mask(m)) : masks.All(m => Mask(m)))) return null;
        return Refuse(op, "this mix of a vector of floats with bits (`&` and `|` take a mask on one side, `AndNot` and `ConditionalSelect` a mask where it chooses, `^` and `~` masks only: a mask is what a compare gives, so a not-a-number's own bits never decide a lane)");
    }

    // Whether a vector is a mask: a compare's, all bits or none, or these put together with
    // `&`, `|`, `^`, `~` and picks, or a local only ever given one.
    bool Mask(IOperation op, HashSet<ILocalSymbol>? asked = null) => op switch
    {
        IParenthesizedOperation inner => Mask(inner.Operand, asked),
        IConversionOperation { IsImplicit: true, OperatorMethod: null } same => Mask(same.Operand, asked),
        IInvocationOperation { TargetMethod: var method } call when OfVectors(method) => method.Name switch
        {
            "Equals" or "LessThan" or "LessThanOrEqual" or "GreaterThan" or "GreaterThanOrEqual" => true,
            "BitwiseAnd" or "BitwiseOr" or "Xor" or "AndNot" or "OnesComplement" => call.Arguments.All(a => Mask(a.Value, asked)),
            "ConditionalSelect" => call.Arguments.Skip(1).All(a => Mask(a.Value, asked)),
            _ => false,
        },
        IBinaryOperation { OperatorKind: BinaryOperatorKind.And or BinaryOperatorKind.Or or BinaryOperatorKind.ExclusiveOr } bits => Mask(bits.LeftOperand, asked) && Mask(bits.RightOperand, asked),
        IUnaryOperation { OperatorKind: UnaryOperatorKind.BitwiseNegation } flipped => Mask(flipped.Operand, asked),
        IPropertyReferenceOperation { Instance: null, Property.Name: "AllBitsSet" or "Zero" } => true,
        ILocalReferenceOperation local => MaskLocal(op, local.Local, asked ?? new HashSet<ILocalSymbol>(SymbolEqualityComparer.Default)),
        _ => false,
    };

    // A local is a mask when everything the method gives it is one (and while that is
    // being asked, it is taken to be: a mask made of itself and masks is one).
    bool MaskLocal(IOperation use, ILocalSymbol local, HashSet<ILocalSymbol> asked)
    {
        if (!asked.Add(local)) return true;
        IOperation root = use;
        while (root.Parent != null) root = root.Parent;
        bool mine(IOperation target) => target is ILocalReferenceOperation named && SymbolEqualityComparer.Default.Equals(named.Local, local)
            || target is IDeclarationExpressionOperation { Expression: ILocalReferenceOperation declared } && SymbolEqualityComparer.Default.Equals(declared.Local, local);
        return root.DescendantsAndSelf().All(op => op switch
        {
            IVariableDeclaratorOperation declared when SymbolEqualityComparer.Default.Equals(declared.Symbol, local) => (declared.Initializer ?? (declared.Parent as IVariableDeclarationOperation)?.Initializer) is { Value: var given } && Mask(given, asked),
            ISimpleAssignmentOperation set when mine(set.Target) => Mask(set.Value, asked),
            ICompoundAssignmentOperation set when mine(set.Target) => set.OperatorKind is BinaryOperatorKind.And or BinaryOperatorKind.Or or BinaryOperatorKind.ExclusiveOr && Mask(set.Value, asked),
            IArgumentOperation { Parameter.RefKind: RefKind.Ref or RefKind.Out } handed when mine(handed.Value) => false,
            // `var (a, b) = (x, y);`: each given its own.
            IDeconstructionAssignmentOperation apart => (apart.Target is IDeclarationExpressionOperation { Expression: ITupleOperation declared } ? declared : apart.Target as ITupleOperation) is ITupleOperation names
                && apart.Value is ITupleOperation values && names.Elements.Length == values.Elements.Length
                ? names.Elements.Select((name, at) => !name.DescendantsAndSelf().Any(mine) || Mask(values.Elements[at], asked)).All(fine => fine)
                : !apart.Target.DescendantsAndSelf().Any(mine),
            _ => true,
        });
    }

    // Why a method of vectors is not in Fusion.
    static string LanesRefused(IMethodSymbol method) => method.Name switch
    {
        "Dot" or "Length" or "LengthSquared" or "Distance" or "DistanceSquared" or "Normalize" or "Sum" => $"`{method.Name}` of a vector of floats (.NET adds the lanes in another order on each processor)",
        "Lerp" or "FusedMultiplyAdd" or "MultiplyAddEstimate" => $"`{method.Name}` of vectors (.NET rounds it once on some processors and twice on others)",
        _ => $"`{method.ContainingType.Name}.{method.Name}`",
    };
}
