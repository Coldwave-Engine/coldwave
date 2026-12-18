// Fusion: what the open world asked for next (docs/fusion-native.md, "Reach"): the
// engine's calls that give text back, and a handful of things C# writes that had no tree:
// a number written with the invariant culture named, one `char`'s case, whether a float is
// an infinity, a tuple taken as a tuple of wider numbers, an object's copy of itself, and
// patterns that name what they matched. Each gives what .NET gives, held by `reach.cs`.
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
            // `a[^n]` of an array, read: the array once, its length less `n`, and that element,
            // checked as any index is (`^0` is one past the end, as under .NET).
            case IArrayElementReferenceOperation { Indices: { Length: 1 } at } element
                when at[0] is IUnaryOperation { OperatorKind: UnaryOperatorKind.Hat, Operand: IOperation back } && Number(back.Type) == "i32"
                    && Value(element.ArrayReference.Type) is string array && Value(element.Type) is string item:
                string ends = Temp("ends");
                return $"(seq {item} ((let {line} {ends} {array} {Expression(element.ArrayReference)})) (index (local {ends}) (bin sub i32 (length (local {ends})) {Expression(back)})))";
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

    // Patterns this slice added, of a value that is not an object of a line of classes:
    // none when the pattern is another.
    string? Named(IOperation value, IPatternOperation pattern)
    {
        ITypeSymbol? of = Bind(value.Type);
        // `x is int n` and `x is var n` of what is that type already: always so, and named.
        if (pattern is IDeclarationPatternOperation { DeclaredSymbol: var bound } declared && Value(of) is string kind && !Classy(of)
            && (declared.MatchesNull || (!Nullable(of) && !InArena(of) && SymbolEqualityComparer.Default.Equals(Bind(declared.MatchedType), of))))
            return $"(seq bool ((let {line} {(bound as ILocalSymbol)?.Name ?? Temp("matched")} {kind} {Expression(value)})) (bool 1))";
        // `pair is (double x, double z)` of a tuple, or of one that may be none: whether
        // there is one, and each item named or tested, in order.
        if (pattern is IRecursivePatternOperation { PropertySubpatterns: { Length: 0 }, DeconstructionSubpatterns: { Length: > 0 } items, DeclaredSymbol: null } apart && Value(of) is string whole)
        {
            ITypeSymbol? tuple = Nullable(of) ? Bind(((INamedTypeSymbol)of!).TypeArguments[0]) : of;
            if (tuple is not INamedTypeSymbol { IsTupleType: true } parts || parts.TupleElements.Length != items.Length || apart.DeconstructSymbol != null) return null;
            string held = Temp("apart");
            string inner = Nullable(of) ? $"(field (local {held}) Value)" : $"(local {held})";
            var tests = new List<string>();
            if (Nullable(of)) tests.Add($"(field (local {held}) Has)");
            for (int at = 0; at < items.Length; at++)
            {
                string item = $"(field {inner} Item{at + 1})";
                ITypeSymbol type = parts.TupleElements[at].Type;
                switch (items[at])
                {
                    case IDiscardPatternOperation:
                        break;
                    case IDeclarationPatternOperation { DeclaredSymbol: var named } one when Value(type) is string its && !Classy(type)
                        && (one.MatchesNull || (!Nullable(type) && !InArena(type) && SymbolEqualityComparer.Default.Equals(Bind(one.MatchedType), Bind(type)))):
                        if (named is ILocalSymbol local) tests.Add($"(seq bool ((let {line} {local.Name} {its} {item})) (bool 1))");
                        break;
                    case IConstantPatternOperation or IRelationalPatternOperation or INegatedPatternOperation or IBinaryPatternOperation when Number(type) != null && Pattern(items[at], item, type) is string test:
                        tests.Add(test);
                        break;
                    default:
                        return null;
                }
            }
            string all = tests.Count == 0 ? "(bool 1)" : tests.AsEnumerable().Reverse().Aggregate((rest, first) => $"(andalso {first} {rest})");
            return $"(seq bool ((let {line} {held} {whole} {Expression(value)})) {all})";
        }
        // `xs is { Length: > 0 } some` of an array or a string, `{ Count: ... }` of a list:
        // whether there is one, and its length against the pattern.
        if (pattern is IRecursivePatternOperation { DeconstructionSubpatterns: { Length: 0 }, PropertySubpatterns: { Length: 1 } properties } long_
            && properties[0] is { Member: IPropertyReferenceOperation { Property: { Name: var measure } }, Pattern: var counted }
            && (measure == "Length" && (of is IArrayTypeSymbol || IsText(of)) || measure == "Count" && Collection(of) == "List") && Arena(of) is string arena
            && counted is IConstantPatternOperation or IRelationalPatternOperation or INegatedPatternOperation or IBinaryPatternOperation)
        {
            string name = (long_.DeclaredSymbol as ILocalSymbol)?.Name ?? Temp("matched");
            if (Pattern(counted, $"(length (local {name}))", model.Compilation.GetSpecialType(SpecialType.System_Int32)) is not string test) return null;
            return $"(seq bool ((let {line} {name} {arena} {Expression(value)})) (andalso (not bool (isnull (local {name}))) {test}))";
        }
        return null;
    }
}
