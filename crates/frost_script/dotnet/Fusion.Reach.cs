// Fusion: what the open world asked for next (docs/fusion-native.md, "Reach"): the
// engine's calls that give text back, and a handful of things C# writes that had no tree:
// a number written with the invariant culture named, one `char`'s case, whether a float is
// an infinity, a tuple taken as a tuple of wider numbers, an object's copy of itself, a place
// counted from the end and a part of a text or an array. Each gives what .NET gives, held by
// `reach.cs` and `gaps.cs`.
// See `Fusion.Walk.cs`.
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    /// How many code units of text the engine is first given room for when a call gives text
    /// back: the room its library for C# gives it (`lib/Calls.cs`, `Ask`). A longer answer is
    /// asked for again with all the room it needs, as the library asks again.
    public const int AnswerRoom = 256;

    // A call of the engine that gives text back: asked into an array of the step's arena,
    // and again into one long enough when the answer did not fit, then made a string. What
    // is asked changes nothing, so asking twice shows nowhere; the library does the same.
    void Answered(List<string> before, string asked, string answer)
    {
        string back = Temp("back"), said = Temp("said");
        before.Add($"(let {line} {back} char[] (newarray char (i32 {AnswerRoom})))");
        before.Add($"(do {line} (engine.text {asked} (local {back})))");
        before.Add($"(let {line} {said} i32 (conv f64 i32 (out 13)))");
        before.Add($"(if {line} (bin gt i32 (local {said}) (i32 {AnswerRoom})) ((set {line} (local {back}) (newarray char (local {said}))) (do {line} (engine.text {asked} (local {back})))) ())");
        before.Add($"(let {line} {answer} str (fromchars (local {back}) (i32 0) (local {said})))");
    }

    // `System.Globalization.CultureInfo.InvariantCulture`, named where a number is written:
    // the only culture the engine's .NET has (it runs with invariant globalization), so naming
    // it changes nothing.
    static bool Invariant(IOperation op)
    {
        while (op is IConversionOperation { OperatorMethod: null } conversion) op = conversion.Operand;
        return op is IPropertyReferenceOperation { Instance: null, Property: { Name: "InvariantCulture", ContainingType: { Name: "CultureInfo", ContainingNamespace: { Name: "Globalization" } } } };
    }

    // A number as a wider number, where C# converts it without being asked and every value
    // has its own in the wider type (a `long` into a `float` has not: it is rounded on the
    // way, once or twice by the machine); none for any other pair.
    string? Widened(ITypeSymbol? from, ITypeSymbol? to, string value)
    {
        if (Value(from) is string same && same == Value(to)) return value;
        if (Number(from) is not string number || Number(to) is not string wider || Small(to) || wider is "char" or "bool" || number == "bool") return null;
        if (wider == "f32" && number is "i64" or "u64") return null;
        bool widens = (number, wider) switch
        {
            ("char", "i32" or "u32" or "i64" or "u64" or "f32" or "f64") => true,
            ("i32", "i64" or "f32" or "f64") => true,
            ("u32", "i64" or "u64" or "f32" or "f64") => true,
            ("i64" or "u64", "f64") => true,
            ("f32", "f64") => true,
            _ => false,
        };
        return widens ? $"(conv {number} {wider} {value})" : null;
    }

    // A type as a refusal names it.
    static string Spoken(ITypeSymbol? type) => Unshown(type) ?? $"`{type?.ToDisplayString()}`";

    // What is read by a place counted from the end, `xs[^n]` of an array, a list, a text or a
    // span (what it is in once, its length less `n`, and that element, checked as any index
    // is: `^0` is one past the end, as under .NET), and a part of one, `text[a..]`, `xs[1..^1]`:
    // a text or an array of its own, or the span's own elements. A part not there stops the
    // step on its line. None for any other index.
    string? Counted(IOperation read, IOperation of, IOperation at)
    {
        IRangeOperation? range = at as IRangeOperation;
        if (range == null && at is not IUnaryOperation { OperatorKind: UnaryOperatorKind.Hat } || Value(of.Type) is not string whole || Value(read.Type) is not string gives) return null;
        string ends = Temp("ends");
        var lets = new List<string> { $"(let {line} {ends} {whole} {Expression(of)})" };
        string length = $"(length (local {ends}))";
        string? Place(IOperation? end, string open) => end switch
        {
            null => open,
            IUnaryOperation { OperatorKind: UnaryOperatorKind.Hat, Operand: IOperation back } when Number(back.Type) == "i32" => $"(bin sub i32 {length} {Expression(back)})",
            IConversionOperation { Operand: IOperation number } when Number(number.Type) == "i32" => Expression(number),
            _ when Number(end.Type) == "i32" => Expression(end),
            _ => null,
        };
        if (range == null) return Place(at, "") is string index ? $"(seq {gives} ({lets[0]}) (index (local {ends}) {index}))" : null;
        string? from = Place(range.LeftOperand, "(i32 0)"), to = Place(range.RightOperand, length);
        if (from == null || to == null) return null;
        string first = Temp("from"), count = Temp("count");
        lets.Add($"(let {line} {first} i32 {from})");
        lets.Add($"(let {line} {count} i32 (bin sub i32 {to} (local {first})))");
        if (IsText(of.Type)) return $"(seq {gives} ({string.Join(" ", lets)}) (call frost.text.part (local {ends}) (local {first}) (local {count})))";
        if (Collection(of.Type) == "Span") return $"(seq {gives} ({string.Join(" ", lets)}) (slice (local {ends}) (local {first}) (local {count})))";
        if (of.Type is not IArrayTypeSymbol { Rank: 1 } array) return null;
        lets.Add(StopIf($"(orelse (bin lt i32 (local {first}) (i32 0)) (orelse (bin lt i32 (local {count}) (i32 0)) (bin gt i32 (local {first}) (bin sub i32 {length} (local {count})))))"));
        string part = Temp("part");
        lets.Add($"(let {line} {part} {gives} (newarray {Value(array.ElementType)} (local {count})))");
        lets.Add($"(do {line} (array.copy (local {ends}) (local {first}) (local {part}) (i32 0) (local {count})))");
        return $"(seq {gives} ({string.Join(" ", lets)}) (local {part}))";
    }

    // Expressions this slice added; none for anything else. Asked before the library's and
    // the text's own, which refuse what they do not know of their kind.
    string? Reached(IOperation op)
    {
        switch (op)
        {
            // `x.ToString("0.0", CultureInfo.InvariantCulture)`: as with no culture named.
            case IInvocationOperation { TargetMethod: { Name: "ToString" }, Instance: IOperation number, Arguments: { Length: 2 } given }
                when Number(number.Type) != null && number.Type is not INamedTypeSymbol { TypeKind: TypeKind.Enum }
                    && given[0].Value.ConstantValue is { HasValue: true, Value: string format } && Invariant(given[1].Value):
                return AsText(number, format);
            case IInvocationOperation { TargetMethod: { Name: "ToString" }, Instance: IOperation number, Arguments: { Length: 1 } given }
                when Number(number.Type) != null && number.Type is not INamedTypeSymbol { TypeKind: TypeKind.Enum } && Invariant(given[0].Value):
                return AsText(number);
            case IArrayElementReferenceOperation { Indices: { Length: 1 } at } element when Counted(element, element.ArrayReference, at[0]) is string counted:
                return counted;
            case IImplicitIndexerReferenceOperation element when Counted(element, element.Instance, element.Argument) is string counted:
                return counted;
            // One `char`'s case under the invariant culture: the string of it changed, which
            // changes each code unit alone by .NET's own tables (`Text.cs`, `Cased`).
            case IInvocationOperation { Instance: null, TargetMethod: { Name: "ToUpperInvariant" or "ToLowerInvariant", ContainingType: { SpecialType: SpecialType.System_Char } } cased, Arguments: { Length: 1 } given }:
                return $"(index (call frost.text.{(cased.Name == "ToUpperInvariant" ? "upper" : "lower")} (call frost.text.ofchar {Expression(given[0].Value)})) (i32 0))";
            // Whether a float is an infinity, or a number that is neither one nor not a number.
            case IInvocationOperation { Instance: null, TargetMethod: { Name: "IsInfinity" or "IsPositiveInfinity" or "IsNegativeInfinity" or "IsFinite", ContainingType: { SpecialType: SpecialType.System_Double or SpecialType.System_Single } } asked, Arguments: { Length: 1 } given }
                when Number(given[0].Value.Type) is "f32" or "f64":
                string floating = Number(given[0].Value.Type)!, value = Expression(given[0].Value);
                string most = floating == "f32" ? Literal(float.PositiveInfinity, "f32") : Literal(double.PositiveInfinity, "f64");
                string least = floating == "f32" ? Literal(float.NegativeInfinity, "f32") : Literal(double.NegativeInfinity, "f64");
                return asked.Name switch
                {
                    "IsPositiveInfinity" => $"(bin eq {floating} {value} {most})",
                    "IsNegativeInfinity" => $"(bin eq {floating} {value} {least})",
                    "IsInfinity" => $"(bin eq {floating} (abs {floating} {value}) {most})",
                    _ => $"(bin lt {floating} (abs {floating} {value}) {most})",
                };
            // A tuple taken as a tuple of wider numbers (`(0, 0, 0, 1)` where four `double`s
            // are wanted, through a `?:`): worked out once, each item widened.
            case IConversionOperation { OperatorMethod: null, IsImplicit: true } wide
                when Bind(wide.Type) is INamedTypeSymbol { IsTupleType: true } to && Bind(wide.Operand.Type) is INamedTypeSymbol { IsTupleType: true } from
                    && to.TupleElements.Length == from.TupleElements.Length && Value(to) is string kind && Value(from) is string had && kind != had:
                string whole = Temp("tuple");
                var items = new List<string>();
                for (int at = 0; at < to.TupleElements.Length; at++)
                {
                    if (Widened(from.TupleElements[at].Type, to.TupleElements[at].Type, $"(field (local {whole}) Item{at + 1})") is not string item) return null;
                    items.Add($" (Item{at + 1} {item})");
                }
                return $"(seq {kind} ((let {line} {whole} {had} {Expression(wide.Operand)})) (new {kind}{string.Concat(items)}))";
            // `(One)MemberwiseClone()` in a sealed class of the script's: a new object of the
            // class, each field the one's own (what a field holds is not copied, as in .NET).
            case IConversionOperation { OperatorMethod: null, Operand: IInvocationOperation { TargetMethod: { Name: "MemberwiseClone", ContainingType: { SpecialType: SpecialType.System_Object } }, Instance: IInstanceReferenceOperation self } } cloned
                when IsObject(self.Type) && self.Type!.IsSealed && SymbolEqualityComparer.Default.Equals(Bind(cloned.Type), Bind(self.Type)) && Arena(self.Type) is string made:
                string copy = Temp("clone");
                var sets = new List<string> { $"(let {line} {copy} {made} (newobject {made}))" };
                if (Numbered(self.Type)) sets.Add($"(set {line} (field (local {copy}) class.id) (field (local this) class.id))");
                foreach (IFieldSymbol field in ObjectFields(self.Type!))
                    sets.Add($"(set {line} (field (local {copy}) {FieldName(field)}) (field (local this) {FieldName(field)}))");
                return $"(seq {made} ({string.Join(" ", sets)}) (local {copy}))";
            default:
                return null;
        }
    }
}
