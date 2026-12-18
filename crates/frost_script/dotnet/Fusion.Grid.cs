// Fusion, `T[,]`: an array of two ranks is one array with a proven index. Fusion's is the
// library's `FusedGrid<T>` (`lib/FusedList.cs`), an object of its rows, its columns and its
// items row by row in one `T[]`, as .NET lays them out; so it is held, kept in a static
// field, put back and held to the escape proof as any object of the script's is, and the
// trees and the emitter have nothing new. `a[i, j]` is `a.Items[a.At(i, j)]`: `At` gives
// `i * Columns + j` for a row and a column inside the array and -1 for any other, so the
// one check of the items' own index stops the step where .NET throws, and a row past the
// end can never land in the next one. C# works out the array, then `i`, then `j`, and only
// then finds the array null or an index outside it (after the value given, for a write):
// the array and the indices are named where they stand when nothing can change them
// meanwhile, else set aside in that order first, and the element is then found where a
// one-rank element is, so a write checks after its value as .NET's `Set` does. Made with
// `new T[r, c]` (the step stops for a size below zero, as .NET throws) or with rows of
// values; `Length`, `GetLength(0)` and `GetLength(1)` are read. Anything else of an array
// of two ranks (more ranks, `foreach`, `Rank`, handing it to .NET) is refused.
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    // .NET's `T[,]` as the library's `FusedGrid<T>`; none for another type.
    static INamedTypeSymbol? Grid(ITypeSymbol type) => type is IArrayTypeSymbol { Rank: 2 } array
        ? binder?.GetTypeByMetadataName("Coldwave.FusedGrid`1")?.Construct(Bind(array.ElementType)!) : null;

    static bool IsFusedGrid(INamedTypeSymbol type) => type is { Arity: 1, Name: "FusedGrid" } && type.ContainingNamespace?.Name == "Coldwave";

    static bool IsGrid(ITypeSymbol? type) => type is IArrayTypeSymbol { Rank: 2 };

    // An array named where nothing the statement works out can make it another array: a
    // name of the method's own, `this`, or a field that is only given a value as its object
    // or its class is made.
    bool Fixed(IOperation op) => op switch
    {
        ILocalReferenceOperation or IParameterReferenceOperation => !Stirred(op),
        IInstanceReferenceOperation => true,
        IFieldReferenceOperation { Field.IsReadOnly: true, Instance: var holder } => holder == null || Fixed(holder),
        _ => false,
    };

    // Whether `a[i, j]` can be named where it stands, with nothing set aside: its address
    // then can be taken (`ref`, `in`).
    bool Standing(IArrayElementReferenceOperation element) => Fixed(element.ArrayReference) && element.Indices.All(Idle);

    // `a[i, j]` as an element of its items, the place a one-rank element is. What is set
    // aside goes before the statement, or into the expression it is in (`Holding`). Read and
    // written (`+=`, `++`), where .NET finds the element once, before either, so is its index.
    string GridPlace(IArrayElementReferenceOperation element, bool twice = false)
    {
        if (Grid(element.ArrayReference.Type) is not INamedTypeSymbol grid || Value(grid) == null) return Refuse(element, $"an array of type `{element.ArrayReference.Type?.ToDisplayString()}`");
        bool standing = Standing(element);
        string of = standing ? Expression(element.ArrayReference) : Once(element.ArrayReference);
        string row = standing ? Expression(element.Indices[0]) : Once(element.Indices[0]);
        string column = standing ? Expression(element.Indices[1]) : Once(element.Indices[1]);
        string at = $"(call {Fn(grid, "At", _ => true)} {of} {row} {column})";
        if (twice)
        {
            string found = Temp("at");
            Hold($"(let {line} {found} i32 {at})");
            at = $"(local {found})";
        }
        return $"(index (field {of} Items) {at})";
    }

    // Expressions of an array of two ranks; none for anything else.
    string? Grids(IOperation op)
    {
        switch (op)
        {
            case IArrayElementReferenceOperation { Indices.Length: 2 } element when IsGrid(element.ArrayReference.Type):
                var (lets, place) = Holding(() => GridPlace(element));
                return lets.Length == 0 ? place : $"(seq {Value(element.Type) ?? "()"} ({lets.TrimEnd()}) {place})";
            case IArrayElementReferenceOperation { Indices.Length: > 2 }:
                return Refuse(op, "an array of more than two ranks");
            case IArrayCreationOperation { DimensionSizes.Length: 2 } made:
                return GridMade(made);
            case IPropertyReferenceOperation { Property.Name: "Length", Instance: IOperation of } when IsGrid(of.Type):
                return $"(length (field {Expression(of)} Items))";
            case IInvocationOperation { TargetMethod.Name: "GetLength", Instance: IOperation of, Arguments: { Length: 1 } given } when IsGrid(of.Type):
                return given[0].Value.ConstantValue is { HasValue: true, Value: int rank and (0 or 1) }
                    ? $"(field {Expression(of)} {(rank == 0 ? "Rows" : "Columns")})"
                    : Refuse(op, "`GetLength` of a rank that is not 0 or 1 written out");
            case IOperation when op.Type is IArrayTypeSymbol { Rank: > 2 }:
                return Refuse(op, "an array of more than two ranks");
        }
        return null;
    }

    // `new T[r, c]` and `new T[,] { { a, b }, { c, d } }`: the sizes worked out in order, the
    // step stopped for one below zero, then the values row by row.
    string GridMade(IArrayCreationOperation made)
    {
        if (Grid(made.Type) is not INamedTypeSymbol grid || Value(grid) is not string kind) return Refuse(made, $"an array of type `{made.Type?.ToDisplayString()}`");
        string held = Temp("grid"), rows = Temp("rows"), columns = Temp("columns");
        var parts = new List<string>
        {
            $"(let {line} {rows} i32 {Expression(made.DimensionSizes[0])})",
            $"(let {line} {columns} i32 {Expression(made.DimensionSizes[1])})",
            StopIf($"(orelse (bin lt i32 (local {rows}) (i32 0)) (bin lt i32 (local {columns}) (i32 0)))"),
            $"(let {line} {held} {kind} (newobject {kind}))",
            $"(do {line} (call {Fn(grid, ".ctor", m => m.Parameters.Length == 2)} (local {held}) (local {rows}) (local {columns})))",
        };
        int at = 0;
        foreach (IOperation row in made.Initializer?.ElementValues ?? System.Collections.Immutable.ImmutableArray<IOperation>.Empty)
        {
            if (row is not IArrayInitializerOperation values) return Refuse(made, "this way of making an array of two ranks");
            foreach (IOperation value in values.ElementValues)
                parts.Add($"(set {line} (index (field (local {held}) Items) (i32 {at++})) {Expression(value)})");
        }
        return $"(seq {kind} ({string.Join(" ", parts)}) (local {held}))";
    }
}
