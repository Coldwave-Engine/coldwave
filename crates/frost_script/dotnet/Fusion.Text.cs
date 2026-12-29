// Fusion, text: a `string` is an array of `char` in the step's arena (`str` in the trees),
// written once and never changed, so it is held to the arena's escape proof as an array is
// (`Fusion.Heap.cs`). What a script does with one is a call of the engine's text
// (`src/fusion/text/Text.cs`, compiled by this same walk), named `frost.text.*`: `a + b`,
// `$"..."`, `x.ToString()` and `x.ToString("F2")`, `==`, `Substring`, `Contains`, ...; each
// gives what .NET gives under the invariant culture, character for character. What C#
// compares by a culture's rules where no `StringComparison` is named (`StartsWith(string)`,
// `IndexOf(string)`, `CompareTo`) is compared by code units, as the engine's .NET does on
// every route: it has no culture (`Unruled`).
using System.Globalization;
using System.Linq;
using System.Text.RegularExpressions;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    static bool IsText(ITypeSymbol? type) => Bind(type)?.SpecialType == SpecialType.System_String;

    // A string the script writes, as its code units.
    static string Text(string value) => "(text" + string.Concat(value.Select(unit => " " + ((int)unit).ToString("x4", CultureInfo.InvariantCulture))) + ")";

    // A value as .NET writes it with `ToString()` (or as `+` and `$"..."` write it).
    string AsText(IOperation op, string? format = null)
    {
        if (op is IConversionOperation { OperatorMethod: null } boxed && boxed.Type?.SpecialType == SpecialType.System_Object) op = boxed.Operand;
        if (op.ConstantValue is { HasValue: true, Value: null }) return Text("");
        if (IsText(op.Type)) return format == null ? Expression(op) : Refuse(op, "a format of a string");
        if (op.Type is INamedTypeSymbol { TypeKind: TypeKind.Enum }) return Refuse(op, "an `enum` as text (it is written by its name)");
        string? number = Number(op.Type);
        string value = Expression(op);
        if (format != null) return Formatted(op, number, value, format);
        return number switch
        {
            "i32" => $"(call frost.text.ofint {value})",
            "u32" => $"(call frost.text.ofuint {value})",
            "i64" => $"(call frost.text.oflong {value})",
            "u64" => $"(call frost.text.ofulong {value})",
            "f64" => $"(call frost.text.ofdouble {value})",
            "f32" => $"(call frost.text.offloat {value})",
            "bool" => $"(call frost.text.ofbool {value})",
            "char" => $"(call frost.text.ofchar {value})",
            _ => Refuse(op, $"a `{op.Type?.ToDisplayString()}` as text"),
        };
    }

    // `ToString(FORMAT)` and `{x:FORMAT}`: `F<n>` and `0.00` of a float, `D<n>` and `x<n>` of
    // a whole number, `G` and `R` as no format.
    string Formatted(IOperation op, string? number, string value, string format)
    {
        bool whole = number is "i32" or "u32" or "i64" or "u64", floating = number is "f32" or "f64";
        string asDouble = number == "f32" ? $"(conv f32 f64 {value})" : value;
        Match fixedPlaces = Regex.Match(format, "^[Ff]([0-9]?[0-9]?)$"), custom = Regex.Match(format, @"^0(\.(0+))?$");
        Match digits = Regex.Match(format, "^[Dd]([0-9]?[0-9]?)$"), hex = Regex.Match(format, "^([xX])([0-9]?[0-9]?)$");
        int Places(Group group, int otherwise) => group.Value.Length == 0 ? otherwise : int.Parse(group.Value, CultureInfo.InvariantCulture);
        if (floating && format is "G" or "g" or "R" or "r" or "") return AsText(op);
        if (floating && fixedPlaces.Success) return $"(call frost.text.fixed {asDouble} (i32 {Places(fixedPlaces.Groups[1], 2)}) (bool 0))";
        // A `float` is cut at seven significant digits first, a `double` at fifteen: as .NET cuts them.
        string Custom(int places) => number == "f32" ? $"(call frost.text.fixedsingle {asDouble} (i32 {places}))" : $"(call frost.text.fixed {asDouble} (i32 {places}) (bool 1))";
        if (floating && custom.Success) return Custom(custom.Groups[2].Value.Length);
        // `0.#` and its kin: as `0.0` writes it, then without the zeros it ends in, and
        // without the point when nothing is left after it.
        if (floating && Regex.Match(format, @"^0\.(#+)$") is { Success: true } optional)
            return $"(call frost.text.trim (call frost.text.trim {Custom(optional.Groups[1].Value.Length)} (i32 2) (bool 0) (char 48)) (i32 2) (bool 0) (char 46))";
        if (whole && format is "G" or "g" or "D" or "d" or "") return AsText(op);
        if (whole && digits.Success && number is "i32" or "i64")
            return number == "i32" ? $"(call frost.text.ofintdigits {value} (i32 {Places(digits.Groups[1], 1)}))" : $"(call frost.text.oflongdigits {value} (i32 {Places(digits.Groups[1], 1)}))";
        // One with no sign is written in full and padded.
        if (whole && digits.Success) return $"(call frost.text.shaped {AsText(op)} (i32 {Places(digits.Groups[1], 1)}) (i32 0) (bool 0))";
        if (whole && hex.Success)
        {
            string bits = number is "i64" or "u64" ? value : $"(conv {number} u64 {(number == "i32" ? $"(conv i32 u32 {value})" : value)})";
            return $"(call frost.text.hex {bits} (i32 {(number is "i64" or "u64" ? 64 : 32)}) (i32 {Places(hex.Groups[2], 1)}) (bool {(hex.Groups[1].Value == "X" ? 1 : 0)}))";
        }
        return Shaped(op, number, value, format, Custom) ?? Refuse(op, $"the format `{format}` (Fusion writes `F<n>`, `N<n>` and what `0`, `#`, `.` and `,` lay out of any number, `G` and `R` of a float, `D<n>` and `x<n>` of a whole number)");
    }

    // `N<n>`, `F<n>` of a whole number, and a format of `0`, `#`, one point and commas between
    // the digits before it (`000`, `#,##0`, `0.0#`, `.00`): the number written in full to as
    // many places as the format has, then laid out by the engine's text (`Shaped`). None for
    // another: a comma at the end of the digits divides by a thousand.
    string? Shaped(IOperation op, string? number, string value, string format, System.Func<int, string> custom)
    {
        bool whole = number is "i32" or "u32" or "i64" or "u64";
        if (!whole && number is not ("f32" or "f64")) return null;
        Match named = Regex.Match(format, "^([NnFf])([0-9]?[0-9]?)$"), laid = Regex.Match(format, @"^((?:[0#]+,+)*[0#]+)?(?:\.([0#]*))?$");
        if (!named.Success && (!laid.Success || !format.Contains('0') && !format.Contains('#'))) return null;
        string before = laid.Groups[1].Value.Replace(",", ""), after = laid.Groups[2].Value;
        int first = before.IndexOf('0');
        int places = !named.Success ? after.Length : named.Groups[2].Value.Length == 0 ? 2 : int.Parse(named.Groups[2].Value, CultureInfo.InvariantCulture);
        int least = named.Success ? 1 : first < 0 ? 0 : before.Length - first, keep = named.Success ? places : after.LastIndexOf('0') + 1;
        bool grouped = named.Success ? named.Groups[1].Value is "N" or "n" : laid.Groups[1].Value.Contains(',');
        string full = whole ? AsText(op) : !named.Success ? custom(places)
            : $"(call frost.text.fixed {(number == "f32" ? $"(conv f32 f64 {value})" : value)} (i32 {places}) (bool 0))";
        return $"(call frost.text.shaped {full} (i32 {least}) (i32 {keep}) (bool {(grouped ? 1 : 0)}))";
    }

    // A piece `{x}`, `{x:FORMAT}` or `{x,WIDTH}` of a `$"..."`: with a width, padded before
    // when it is above zero and after when it is below, as .NET pads it.
    string Hole(IInterpolationOperation hole)
    {
        string text = AsText(hole.Expression, hole.FormatString?.ConstantValue.Value as string);
        if (hole.Alignment == null) return text;
        if (hole.Alignment.ConstantValue is not { HasValue: true, Value: int width } || width == int.MinValue) return Refuse(hole, "this part of `$\"...\"` (its width is not a constant)");
        // A string that is none is written as nothing, and padded.
        if (IsText(hole.Expression.Type)) text = $"(call frost.text.concat {text} {Text("")})";
        return $"(call frost.text.pad {text} (i32 {System.Math.Abs(width)}) (char 32) (bool {(width > 0 ? 1 : 0)}))";
    }

    // Expressions of strings; none for anything else.
    string? Texts(IOperation op)
    {
        switch (op)
        {
            case ILiteralOperation or IFieldReferenceOperation or ILocalReferenceOperation when op.ConstantValue is { HasValue: true, Value: string written }:
                return Text(written);
            case IBinaryOperation { OperatorKind: BinaryOperatorKind.Add } joined when IsText(joined.Type):
                return $"(call frost.text.concat {AsText(joined.LeftOperand)} {AsText(joined.RightOperand)})";
            // `==` of two strings compares what they say; of one with `null`, whether it is none.
            case IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals, OperatorMethod: var method } same
                when IsText(Under(same.LeftOperand).Type) || IsText(Under(same.RightOperand).Type) || method?.ContainingType.SpecialType == SpecialType.System_String:
                string test = Absent(same.RightOperand) ? $"(isnull {Expression(same.LeftOperand)})"
                    : Absent(same.LeftOperand) ? $"(isnull {Expression(same.RightOperand)})"
                    : $"(call frost.text.same {Expression(same.LeftOperand)} {Expression(same.RightOperand)})";
                return same.OperatorKind == BinaryOperatorKind.Equals ? test : $"(not bool {test})";
            case IInterpolatedStringOperation interpolated:
                string? all = null;
                foreach (IInterpolatedStringContentOperation part in interpolated.Parts)
                {
                    string piece = part switch
                    {
                        IInterpolatedStringTextOperation { Text: { ConstantValue: { HasValue: true, Value: string written } } } => Text(written),
                        IInterpolationOperation hole => Hole(hole),
                        _ => Refuse(part, "this part of `$\"...\"`"),
                    };
                    all = all == null ? piece : $"(call frost.text.concat {all} {piece})";
                }
                // One hole alone is still a string, never none.
                return interpolated.Parts is [IInterpolationOperation] ? $"(call frost.text.concat {Text("")} {all})" : all ?? Text("");
            case IPropertyReferenceOperation { Property: { Name: "Length" }, Instance: IOperation of } when IsText(of.Type):
                return $"(length {Expression(of)})";
            case IPropertyReferenceOperation { Property: { IsIndexer: true }, Arguments: { Length: 1 } given, Instance: IOperation of } when IsText(of.Type):
                return $"(index {Expression(of)} {Expression(given[0].Value)})";
            case IObjectCreationOperation { Constructor: { ContainingType: { SpecialType: SpecialType.System_String } } } made when made.Arguments.Length == 3 && made.Arguments[0].Value.Type is IArrayTypeSymbol:
                return $"(fromchars {Expression(made.Arguments[0].Value)} {Expression(made.Arguments[1].Value)} {Expression(made.Arguments[2].Value)})";
            case IInvocationOperation call when Written(call) is string done:
                return done;
            default:
                return null;
        }
    }

    // `s.StartsWith(what)`, `EndsWith`, `IndexOf` and `LastIndexOf` of two strings with no
    // `StringComparison`, and `s.CompareTo(what)`: C# says by the culture's rules, and the
    // engine's .NET has none (invariant globalization on every route), so each
    // is the code units' own answer, the engine's text's (`Text.cs`). Both texts are worked
    // out first, in the order written, and one that is null stops the step as .NET throws
    // for it (`CompareTo` takes one that is).
    string Unruled(string name, string s, string what)
    {
        string on = Temp("kept"), sought = Temp("kept");
        string first = $"(nonnull (local {on}))", second = name == "CompareTo" ? $"(local {sought})" : $"(nonnull (local {sought}))";
        (string gives, string asked) = name switch
        {
            "StartsWith" => ("bool", $"(call frost.text.starts {first} {second})"),
            "EndsWith" => ("bool", $"(call frost.text.ends {first} {second})"),
            "IndexOf" => ("i32", $"(call frost.text.find {first} {second} (i32 0))"),
            "LastIndexOf" => ("i32", $"(call frost.text.findlast {first} {second})"),
            _ => ("i32", $"(call frost.text.compare {first} {second})"),
        };
        return $"(seq {gives} ((let {line} {on} str {s}) (let {line} {sought} str {what})) {asked})";
    }

    // What a string, a number's `ToString` and the system's `string` do.
    string? Written(IInvocationOperation call)
    {
        IMethodSymbol method = call.TargetMethod;
        var given = call.Arguments.Select(a => a.Value).ToList();
        string Of(IOperation op) => Expression(op);
        // `s.Equals(t)`: unlike `==`, a call on the string, which .NET finds to be none after
        // it has worked out what it is given.
        string Equal(IOperation on, IOperation other)
        {
            if (Idle(other)) return $"(call frost.text.same (nonnull {Of(on)}) {Of(other)})";
            string first = Temp("kept"), second = Temp("kept");
            return $"(seq bool ((let {line} {first} str {Of(on)}) (let {line} {second} str {Of(other)})) (call frost.text.same (nonnull (local {first})) (local {second})))";
        }
        // `StringComparison.Ordinal` itself: a whole number that is 4 is a place to search from (`IndexOf(what, 4)`).
        bool Ordinal(int at) => given.Count > at && given[at].Type?.Name == "StringComparison" && given[at].ConstantValue is { HasValue: true, Value: int kind } && kind == (int)System.StringComparison.Ordinal;
        if (method.Name == "ToString" && call.Instance is IOperation number && Number(number.Type) != null && number.Type is not INamedTypeSymbol { TypeKind: TypeKind.Enum })
        {
            if (given.Count == 0) return AsText(number);
            if (given.Count == 1 && given[0].ConstantValue is { HasValue: true, Value: string format }) return AsText(number, format);
            return Refuse(call, "this `ToString` (Fusion writes a number with no format, or with a constant one)");
        }
        if (call.Instance is IOperation s && IsText(s.Type))
        {
            bool texts = given.All(g => IsText(g.Type) || Number(g.Type) is "i32" or "char" || g.Type?.Name == "StringComparison");
            string? done = (method.Name, given.Count, texts) switch
            {
                ("Substring", 1, true) => $"(call frost.text.rest {Of(s)} {Of(given[0])})",
                ("Substring", 2, true) => $"(call frost.text.part {Of(s)} {Of(given[0])} {Of(given[1])})",
                ("Contains", 1, true) when IsText(given[0].Type) => $"(call frost.text.has {Of(s)} {Of(given[0])})",
                ("Contains", 2, true) when IsText(given[0].Type) && Ordinal(1) => $"(call frost.text.has {Of(s)} {Of(given[0])})",
                ("Equals", 2, true) when IsText(given[0].Type) && Ordinal(1) => Equal(s, given[0]),
                ("Contains", 1, true) => $"(call frost.text.haschar {Of(s)} {Of(given[0])})",
                ("IndexOf", 1, true) when Number(given[0].Type) == "char" => $"(call frost.text.findchar {Of(s)} {Of(given[0])})",
                ("LastIndexOf", 1, true) when Number(given[0].Type) == "char" => $"(call frost.text.findlastchar (nonnull {Of(s)}) {Of(given[0])})",
                ("IndexOf", 2, true) when IsText(given[0].Type) && Ordinal(1) => $"(call frost.text.find {Of(s)} {Of(given[0])} (i32 0))",
                ("LastIndexOf", 2, true) when IsText(given[0].Type) && Ordinal(1) => Unruled(method.Name, Of(s), Of(given[0])),
                ("StartsWith", 1, true) when Number(given[0].Type) == "char" => $"(call frost.text.starts {Of(s)} (call frost.text.ofchar {Of(given[0])}))",
                ("EndsWith", 1, true) when Number(given[0].Type) == "char" => $"(call frost.text.ends {Of(s)} (call frost.text.ofchar {Of(given[0])}))",
                ("StartsWith" or "EndsWith" or "IndexOf" or "LastIndexOf" or "CompareTo", 1, true) when IsText(given[0].Type) => Unruled(method.Name, Of(s), Of(given[0])),
                ("StartsWith", 2, true) when Ordinal(1) => $"(call frost.text.starts {Of(s)} {Of(given[0])})",
                ("EndsWith", 2, true) when Ordinal(1) => $"(call frost.text.ends {Of(s)} {Of(given[0])})",
                ("Equals", 1, true) when IsText(given[0].Type) => Equal(s, given[0]),
                ("ToString", 0, true) => Of(s),
                _ => null,
            };
            return done ?? Worded(call, s, given) ?? Refuse(call, $"`string.{method.Name}` of these (Fusion has `StartsWith`, `EndsWith`, `IndexOf` and `LastIndexOf` of a string with no `StringComparison` or with `Ordinal`, which is how .NET compares here with none, `CompareTo`, `Contains`, `Substring`, `Split`, `Replace`, `Trim`, `TrimStart`, `TrimEnd`, `PadLeft`, `PadRight`, `ToUpperInvariant`, `ToLowerInvariant`, `Length`, `==` and `[i]`)");
        }
        if (method.IsStatic && method.ContainingType.SpecialType == SpecialType.System_String)
            return (method.Name, given.Count) switch
            {
                ("IsNullOrEmpty", 1) => $"(call frost.text.empty {Of(given[0])})",
                ("Equals", 2) when given.All(g => IsText(g.Type)) => $"(call frost.text.same {Of(given[0])} {Of(given[1])})",
                // No rule named: by code units in the engine's .NET, which has no culture.
                ("Compare", 2) when given.All(g => IsText(g.Type)) => $"(call frost.text.compare {Of(given[0])} {Of(given[1])})",
                ("Concat", >= 2) when given.All(g => IsText(g.Type)) => given.Skip(1).Aggregate(Of(given[0]), (all, next) => $"(call frost.text.concat {all} {Of(next)})"),
                _ => Joined(call, given) ?? Refuse(call, $"`string.{method.Name}` of these (Fusion has `string.Join` of strings, `Concat`, `Equals`, `Compare` of two strings, `CompareOrdinal` and `IsNullOrEmpty`)"),
            };
        // The engine's own text reads a double's bits once it is not a not-a-number.
        if (engine && method.ContainingType.Name == "BitConverter" && method.Name is "DoubleToInt64Bits" or "SingleToInt32Bits")
            return method.Name == "DoubleToInt64Bits" ? $"(bits f64 i64 {Of(given[0])})" : $"(bits f32 i32 {Of(given[0])})";
        // The engine's library, which reads them by its rule (`lib/NumberBits.cs`): the cast of
        // bits itself, which only the engine's trees have (`prelude.ir`).
        if (written && method.ContainingType.Name == "BitConverter" && method.Name is "SingleToInt32Bits" or "DoubleToInt64Bits" or "Int32BitsToSingle" or "Int64BitsToDouble")
            return $"(call frost.bits.{method.Name.ToLowerInvariant()} {Of(given[0])})";
        return null;
    }
}
