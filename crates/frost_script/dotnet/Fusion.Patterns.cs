// Fusion, patterns: `x is ...`, and the arms of a `switch`, of every kind of value Fusion
// has: a number, a text, an object, a struct, a tuple, an array or a list, and what may be
// none. What is tested is worked out once; each part of a pattern is then a test of what is
// kept, in the order written, and a name (`int c`, `{ } some`, `var p`) is a local given the
// value beside its test. So `Row(me) is >= 0 and int c` asks for the row once.
// See `Fusion.Walk.cs`.
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    // Whether a number matches a pattern of `switch`: a constant, a comparison, anything.
    string? Pattern(IPatternOperation pattern, string value, ITypeSymbol of)
    {
        string? type = Number(of);
        // `var k`: anything, named; after a test of what may be none (`> 1f and var k`), what it has.
        if (pattern is IDeclarationPatternOperation { MatchesNull: true, DeclaredSymbol: ILocalSymbol any } && Value(any.Type) is string kind)
            return $"(seq bool ((let {line} {any.Name} {kind} {(Nullable(of) && !Nullable(any.Type) ? $"(field {value} Value)" : value)})) (bool 1))";
        // An object against a class or an interface, null, or anything.
        if (Classy(of) && pattern is not (IDiscardPatternOperation or INegatedPatternOperation or IBinaryPatternOperation))
        {
            if (pattern is IConstantPatternOperation { Value: var none } && Absent(none)) return $"(isnull {value})";
            if (Typed(of, pattern, value, new List<string>()) is string typed) return typed;
            return Taken(pattern, value, of) ?? Unmatched(pattern);
        }
        // A string against a constant: what it says, or whether it is none.
        if (IsText(of) && pattern is IConstantPatternOperation { Value: var text })
            return Absent(text) ? $"(isnull {value})" : $"(call frost.text.same {value} {Expression(text)})";
        switch (pattern)
        {
            case IDiscardPatternOperation:
                return "(bool 1)";
            case IConstantPatternOperation constant when type != null && constant.Value.ConstantValue is { HasValue: true, Value: object }:
                return Same(type, value, constant.Value, of);
            case IRelationalPatternOperation compared when type != null && type != "bool":
                string? how = compared.OperatorKind switch
                {
                    BinaryOperatorKind.LessThan => "lt",
                    BinaryOperatorKind.LessThanOrEqual => "le",
                    BinaryOperatorKind.GreaterThan => "gt",
                    BinaryOperatorKind.GreaterThanOrEqual => "ge",
                    _ => null,
                };
                return how == null ? null : $"(bin {how} {type} {value} {Converted(compared.Value, of)})";
            case INegatedPatternOperation not when Pattern(not.Pattern, value, of) is string inner:
                return $"(not bool {inner})";
            case IBinaryPatternOperation both when Pattern(both.LeftPattern, value, of) is string left && Pattern(both.RightPattern, value, of) is string right:
                return both.OperatorKind == BinaryOperatorKind.And ? $"(andalso {left} {right})" : $"(orelse {left} {right})";
            default:
                return Taken(pattern, value, of) ?? Unmatched(pattern);
        }
    }

    string? Unmatched(IPatternOperation pattern)
    {
        Refuse(pattern, "this pattern");
        return null;
    }

    // Every other pattern of a value already worked out (`value` reads a local, or a part of
    // one): a type and a name for what it is (`string s`, `Pair p`, `{ } some`), its fields and
    // properties (`{ Weight: > 3, Name: var name }`) and a tuple's items, to any depth, and any
    // of them of what may be none, which then has to have a value. A name is given its value
    // before the test and read only where the test passed. None for what Fusion has not.
    string? Taken(IPatternOperation pattern, string value, ITypeSymbol of)
    {
        of = Bind(of)!;
        if (Nullable(of))
        {
            string has = $"(field {value} Has)";
            if (pattern is IConstantPatternOperation { Value: var none } && Absent(none)) return $"(not bool {has})";
            return Pattern(pattern, $"(field {value} Value)", ((INamedTypeSymbol)of).TypeArguments[0]) is string some ? some == "(bool 1)" ? has : $"(andalso {has} {some})" : null;
        }
        if (InArena(of) && pattern is IConstantPatternOperation { Value: var nothing } && Absent(nothing)) return $"(isnull {value})";
        (ITypeSymbol? to, ISymbol? named) = pattern switch
        {
            IDeclarationPatternOperation { MatchesNull: false } declared => (declared.MatchedType, declared.DeclaredSymbol),
            ITypePatternOperation typed => (typed.MatchedType, null),
            IRecursivePatternOperation { DeconstructSymbol: null } parts => (parts.MatchedType, parts.DeclaredSymbol),
            _ => (null, null),
        };
        if (to == null || Value(to) is not string kind || !(kind == Value(of) || Classy(of) && Classy(to))) return null;
        string test = !InArena(of) ? "(bool 1)" : kind == Value(of) ? $"(not bool (isnull {value}))" : Is(value, of, to);
        var tests = new List<string>();
        string held = value;
        if (named is ILocalSymbol local) held = $"(local {local.Name})";
        else if (kind != Value(of)) held = $"(local {Temp("matched")})";
        if (pattern is IRecursivePatternOperation recursive)
        {
            var items = recursive.DeconstructionSubpatterns;
            if (items.Length > 0 && (Bind(to) is not INamedTypeSymbol { IsTupleType: true } tuple || tuple.TupleElements.Length != items.Length)) return null;
            for (int at = 0; at < items.Length; at++)
                if (Part($"(field {held} Item{at + 1})", ((INamedTypeSymbol)Bind(to)!).TupleElements[at].Type, items[at]) is string item) tests.Add(item);
                else return null;
            foreach (IPropertySubpatternOperation each in recursive.PropertySubpatterns)
                if (each.Member is IMemberReferenceOperation member && Member(held, member) is (string read, ITypeSymbol its) && Part(read, its, each.Pattern) is string one) tests.Add(one);
                else return null;
        }
        if (test != "(bool 1)" || tests.Count == 0) tests.Insert(0, test);
        tests.RemoveAll(one => one == "(bool 1)");
        string all = tests.Count == 0 ? "(bool 1)" : tests.AsEnumerable().Reverse().Aggregate((rest, first) => $"(andalso {first} {rest})");
        // The name is given what an object's class was found to be only as the address it is.
        return held == value ? all : $"(seq bool ((let {line} {held.Substring(7, held.Length - 8)} {kind} {value})) {all})";
    }

    // A pattern of a part of a value: one that a method works out is kept first.
    string? Part(string read, ITypeSymbol of, IPatternOperation pattern)
    {
        if (!read.StartsWith("(call ")) return Pattern(pattern, read, of);
        string kept = Temp("matched");
        return Pattern(pattern, $"(local {kept})", of) is string test ? $"(seq bool ((let {line} {kept} {Value(of)} {read})) {test})" : null;
    }

    // What a pattern reads of a value: a field, a property with one of its own, how long a
    // text, an array or a list is, or a property of the script's worked out when read.
    (string Read, ITypeSymbol Type)? Member(string held, IMemberReferenceOperation member)
    {
        ITypeSymbol on = Bind(member.Instance?.Type)!, its = member.Type!;
        if (Value(its) == null) return null;
        switch (member)
        {
            case IFieldReferenceOperation { Field: { IsStatic: false } field }:
                return ($"(field {held} {field.CorrespondingTupleField?.Name ?? FieldName(field)})", its);
            case IPropertyReferenceOperation { Property: { Name: var measure } } when measure == "Length" && (on is IArrayTypeSymbol { Rank: 1 } || IsText(on)) || measure == "Count" && Collection(on) == "List" && !IsStack(on):
                return ($"(length {held})", its);
            case IPropertyReferenceOperation { Property: { IsIndexer: false, IsStatic: false } property } when !Overridable(property) && (IsObject(on) || IsValue(on)):
                if (Automatic(property)) return ($"(field {held} {property.Name})", its);
                if (property.GetMethod is not IMethodSymbol getter || !Ours(getter) || !Computed(property)) return null;
                current?.Calls.Add(getter.OriginalDefinition);
                return ($"(call {Function(getter)} {held})", its);
            default:
                return null;
        }
    }

    // `x is { } y`, `x is not { } y`, `x is null` of a nullable; a number against a pattern.
    string Matches(IOperation op, IOperation value, IPatternOperation pattern)
    {
        if (pattern is INegatedPatternOperation not) return $"(not bool {Matches(op, value, not.Pattern)})";
        if (Named(value, pattern) is string more) return more;
        // Against a class or an interface: its number tested (`Fusion.Virtual.cs`).
        if (Classy(value.Type) && pattern is IDeclarationPatternOperation or ITypePatternOperation or IRecursivePatternOperation { PropertySubpatterns: { Length: 0 }, DeconstructionSubpatterns: { Length: 0 } }
            && !(pattern is IRecursivePatternOperation { MatchedType: var same } && SymbolEqualityComparer.Default.Equals(same, value.Type)) && Typed(value, pattern) is string typed)
            return typed;
        if (InArena(value.Type) && Arena(value.Type) is string made)
        {
            if (pattern is IConstantPatternOperation { Value: { ConstantValue: { HasValue: true, Value: null } } }) return $"(isnull {Expression(value)})";
            if (pattern is IRecursivePatternOperation { PropertySubpatterns: { Length: 0 }, DeconstructionSubpatterns: { Length: 0 } } any)
            {
                if (any.DeclaredSymbol is not ILocalSymbol named) return $"(not bool (isnull {Expression(value)}))";
                return $"(seq bool ((let {line} {named.Name} {made} {Expression(value)})) (not bool (isnull (local {named.Name}))))";
            }
        }
        if (Nullable(value.Type) && Value(value.Type) is string held)
        {
            // `x is T` and `x is T name` of a `T?`: whether it has a value, and the value.
            ITypeSymbol under = ((INamedTypeSymbol)Bind(value.Type)!).TypeArguments[0];
            if (pattern is ITypePatternOperation { MatchedType: var wanted } && SymbolEqualityComparer.Default.Equals(Bind(wanted), Bind(under))) return $"(field {Expression(value)} Has)";
            if (pattern is IDeclarationPatternOperation { MatchesNull: false, MatchedType: var declared, DeclaredSymbol: var bound } && SymbolEqualityComparer.Default.Equals(Bind(declared), Bind(under)))
            {
                if (bound is not ILocalSymbol its) return $"(field {Expression(value)} Has)";
                string some = Temp("maybe");
                return $"(seq bool ((let {line} {some} {held} {Expression(value)}) (let {line} {its.Name} {Value(its.Type)} (field (local {some}) Value))) (field (local {some}) Has))";
            }
            if (pattern is IConstantPatternOperation { Value: { ConstantValue: { HasValue: true, Value: null } } }) return $"(not bool (field {Expression(value)} Has))";
            if (pattern is IRecursivePatternOperation { PropertySubpatterns: { Length: 0 }, DeconstructionSubpatterns: { Length: 0 } } any)
            {
                if (any.DeclaredSymbol is not ILocalSymbol named) return $"(field {Expression(value)} Has)";
                // The name is the value when there is one, and never read when there is none.
                string aside = Temp("maybe");
                return $"(seq bool ((let {line} {aside} {held} {Expression(value)}) (let {line} {named.Name} {Value(named.Type)} (field (local {aside}) Value))) (field (local {aside}) Has))";
            }
        }
        if (Number(value.Type) != null && value is ILocalReferenceOperation or IParameterReferenceOperation && Pattern(pattern, Expression(value), value.Type!) is string test) return test;
        // Anything else is worked out once, where it is written, and tested where it is kept.
        if (Value(value.Type) is not string whole) return Refuse(op, "this pattern");
        string once = Temp("tested");
        return Pattern(pattern, $"(local {once})", value.Type!) is string matched ? $"(seq bool ((let {line} {once} {whole} {Expression(value)})) {matched})" : "()";
    }

    // Patterns that name what they matched, of a value that is not an object of a line of
    // classes, each with trees of its own: none when the pattern is another.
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
