// Fusion, what is in it: the types a value may have, what a script declares that the walk
// knows by its mark, the system's maths that every machine computes alike, and the one
// shape of `for` that is a counted loop. See `Fusion.Walk.cs`.
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    /// The world's own lists, as every component's columns name them (`Generator.cs`
    /// writes the fields, this walk knows the last two by name): the slot of the thing at
    /// each row, as long as the rows are; the row of each slot and how many times each
    /// slot was used up, each with a length of its own.
    public const string SlotOfRow = "SlotOfRow", RowOfSlot = "RowOfSlot", UsesOfSlot = "UsesOfSlot";
    static bool Own(IFieldSymbol field) => field.Name is RowOfSlot or UsesOfSlot;

    // An `enum` is the whole number under it; a `byte` is kept as a `uint` that never passes 255.
    static string? Number(ITypeSymbol? type) => (Bind(type) is INamedTypeSymbol { TypeKind: TypeKind.Enum, EnumUnderlyingType: ITypeSymbol under } ? under : Bind(type))?.SpecialType switch
    {
        SpecialType.System_Byte => "u32",
        SpecialType.System_Single => "f32",
        SpecialType.System_Double => "f64",
        SpecialType.System_Int32 => "i32",
        SpecialType.System_UInt32 => "u32",
        SpecialType.System_Boolean => "bool",
        SpecialType.System_Int64 => "i64",
        SpecialType.System_UInt64 => "u64",
        SpecialType.System_Char => "char",
        _ => null,
    };

    // A struct the script declares to use as a value: not what it keeps, not a column.
    // One with type parameters is a value once each is bound (`Fusion.Generic.cs`).
    static bool IsValue(ITypeSymbol? type) => Bind(type) is INamedTypeSymbol { TypeKind: TypeKind.Struct, SpecialType: SpecialType.None, IsRefLikeType: false } named
        && !Open(named) && Owned.Sourced(named) && !IsState(named) && !IsColumns(named);

    // The type of a value as the trees name it: a number, a truth, or a struct.
    string? Value(ITypeSymbol? type)
    {
        type = Bind(type);
        if (Number(type) is string number) return number;
        if (LaneKind(type) is string lanes) return lanes;
        if (type != null && Shape(type) is string shape) return shape;
        if (Arena(type) is string made) return made;
        if (!IsValue(type) || (auto && !Sound(type!))) return null;
        Uses((INamedTypeSymbol)type!);
        return Spelled(type!);
    }

    static IEnumerable<IFieldSymbol> Fields(ITypeSymbol type) => Bind(type)!.GetMembers().OfType<IFieldSymbol>().Where(f => !f.IsStatic);

    static bool Marked(ISymbol? symbol, string name) => symbol != null
        && symbol.GetAttributes().Any(a => a.AttributeClass?.Name == name && a.AttributeClass.ContainingNamespace?.Name == "Coldwave");
    static bool IsState(ITypeSymbol? type) => Marked(type, "StateAttribute");
    // `[FusionCompile]`, or its old name `[Fifth]`: the two are one mark.
    static bool IsFusion(ITypeSymbol? type) => Marked(type, "FusionCompileAttribute") || Marked(type, "FifthAttribute");
    // A method the engine itself carries out (`lib/Maths.cs`): marked so, in a file the engine wrote.
    static bool IsEngine(IMethodSymbol method) => Marked(method, "EngineAttribute")
        && Owned.EnginesOrDotnets(method);
    static bool IsColumns(ITypeSymbol? type) => type != null && type.Name.EndsWith("Columns") && type.ContainingNamespace?.Name == "Coldwave";

    // A static method of `Math`, `MathF` or of a number's own type, which has the same ones (`float.Min`).
    static bool IsMaths(IMethodSymbol method) => method is { IsStatic: true, ContainingType: { Name: "Math" or "MathF" or "Single" or "Double" or "Int32" or "UInt32" or "Int64" or "UInt64", ContainingNamespace: { Name: "System", ContainingNamespace.IsGlobalNamespace: true } } };

    // `System.MathF.Sqrt` and `Abs`, and `System.Math`'s of a `double`: every machine
    // computes them to the last bit.
    // So are the whole number below, above, towards zero and nearest (a tie to the even,
    // which is what `Round` of one number is), and the lesser and the greater of two:
    // .NET's `Min` and `Max` give a not-a-number if either is one and put -0 below 0, as
    // the instruction does.
    static string? Exact(IMethodSymbol method)
    {
        if (!IsMaths(method) || method.Parameters.Length == 0) return null;
        string? type = Number(method.Parameters[0].Type);
        if (method.Parameters.Any(p => Number(p.Type) != type || p.Type.SpecialType == SpecialType.System_Byte)) return null;
        if (method.Parameters.Length == 2 && type is "f32" or "f64" or "i32" or "u32")
            return method.Name switch { "Min" => "bin min " + type, "Max" => "bin max " + type, _ => null };
        if (method.Parameters.Length != 1 || type is not ("f32" or "f64")) return null;
        return method.Name switch
        {
            "Sqrt" => "sqrt " + type,
            "Abs" => "abs " + type,
            "Floor" => "floor " + type,
            "Ceiling" => "ceil " + type,
            "Truncate" => "trunc " + type,
            "Round" => "nearest " + type,
            _ => null,
        };
    }

    // `for (int i = from; i < to; i++)` where the body writes neither `i` nor anything
    // `to` reads, itself or by handing it on by `ref`, and `to` reads only what nothing else
    // can change meanwhile (`Steady`), or the body calls nothing and writes nothing it
    // could read (`Still`). `to` is then read once, before the loop, which is the same thing.
    static bool Counted(IForLoopOperation loop, out ILocalSymbol? counter, out IOperation? from, out IOperation? to)
    {
        (counter, from, to) = (null, null, null);
        if (loop.Before.Length != 1 || loop.AtLoopBottom.Length != 1) return false;
        if (loop.Before[0] is not IVariableDeclarationGroupOperation { Declarations: { Length: 1 } declarations }) return false;
        if (declarations[0].Declarators.Length != 1) return false;
        var declarator = declarations[0].Declarators[0];
        ILocalSymbol local = declarator.Symbol;
        from = declarator.Initializer?.Value ?? declarations[0].Initializer?.Value;
        // A counter a function inside the method may write (`Fusion.Delegate.cs`) is not counted.
        if (from == null || local.Type.SpecialType != SpecialType.System_Int32 || (boxedNow != null && boxedNow.Contains(local))) return false;
        bool isLocal(IOperation? op) => op is ILocalReferenceOperation reference && SymbolEqualityComparer.Default.Equals(reference.Local, local);
        if (loop.Condition is not IBinaryOperation { OperatorKind: BinaryOperatorKind.LessThan } less || !isLocal(less.LeftOperand)) return false;
        if (loop.AtLoopBottom[0] is not IExpressionStatementOperation { Operation: IIncrementOrDecrementOperation { Kind: OperationKind.Increment, IsChecked: false } step } || !isLocal(step.Target)) return false;
        var inside = loop.Body.DescendantsAndSelf().ToList();
        bool hits(IOperation place) => isLocal(place) || Bound(less.RightOperand, place);
        bool writes(IOperation op) => op switch
        {
            IDeconstructionAssignmentOperation apart => apart.Target.DescendantsAndSelf().Any(hits),
            IAssignmentOperation assignment => hits(assignment.Target),
            IIncrementOrDecrementOperation increment => hits(increment.Target),
            IArgumentOperation { Parameter: { RefKind: RefKind.Ref or RefKind.Out } } handed => hits(handed.Value),
            IInvocationOperation { Instance: IOperation on } when IsValue(on.Type) => hits(on),
            _ => false,
        };
        if (inside.Any(writes)) return false;
        bool elements = !less.RightOperand.DescendantsAndSelf().Any(Element);
        if (!Steady(less.RightOperand) && !(Read(less.RightOperand) && inside.All(op => Still(op, elements)))) return false;
        (counter, to) = (local, less.RightOperand);
        return true;
    }

    // Whether writing `target` could change what `bound` reads: a local or a state field it names.
    static bool Bound(IOperation bound, IOperation target)
    {
        ISymbol? written = target switch
        {
            ILocalReferenceOperation local => local.Local,
            IParameterReferenceOperation parameter => parameter.Parameter,
            IFieldReferenceOperation field => field.Field,
            _ => null,
        };
        // What says how many rows a part has reads nothing that can be written.
        static IEnumerable<IOperation> read(IOperation op) => Rows(op) ? Enumerable.Empty<IOperation>() : op.ChildOperations.SelectMany(read).Prepend(op);
        return written != null && read(bound).Any(op => op switch
        {
            ILocalReferenceOperation local => SymbolEqualityComparer.Default.Equals(local.Local, written),
            IParameterReferenceOperation parameter => SymbolEqualityComparer.Default.Equals(parameter.Parameter, written),
            IFieldReferenceOperation field => SymbolEqualityComparer.Default.Equals(field.Field, written),
            _ => false,
        });
    }
}
