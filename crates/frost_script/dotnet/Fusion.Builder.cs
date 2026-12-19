// Fusion, `StringBuilder`: a list of characters. The trees have no builder of their own and
// need none: what a builder holds is its characters in order, and an `Append` puts more at
// their end, as a list's `Add` does, in a buffer that doubles when it is full. So a
// `StringBuilder` is the trees' list of `char` (`Bind` says so, as it says a `Dictionary` is
// the engine's own), kept in a field or a static field, handed to a method and held to the
// escape proof as any list is, and only what a builder does its own way is written here:
// how it is made, `Append` (of a string, a character, a number or a truth, each as its
// text; a string that is null adds nothing), `Clear` and `ToString()`. `Append` and `Clear`
// give the builder back, so they chain. `Length` and `[i]` are a list's count and
// elements. Where .NET throws (a builder that is null, an index outside it), the step
// stops on that line. A text's units go in at once (`list.addall`, `emit/append.rs`), a
// text joined by `+` piece by piece, and `ToString()` is `fromchars` of the list itself.
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    const string HasBuilder = "a `StringBuilder` in Fusion is made empty, with a size or from a string, and has `Append` (of a string, a character, a number or a truth), `Clear`, `Length`, `[i]` and `ToString()`";

    static bool IsBuilder(ITypeSymbol? type) => type is INamedTypeSymbol { Name: "StringBuilder", Arity: 0, ContainingNamespace: { Name: "Text", ContainingNamespace: { Name: "System", ContainingNamespace: { IsGlobalNamespace: true } } } };

    // The list of characters a builder is; none for any other type.
    static ITypeSymbol? Builder(ITypeSymbol type) => IsBuilder(type)
        ? binder?.GetTypeByMetadataName("System.Collections.Generic.List`1")?.Construct(binder.GetSpecialType(SpecialType.System_Char)) : null;

    // `new StringBuilder()`, `new StringBuilder(capacity)` and `new StringBuilder(text)`.
    string BuilderMade(IObjectCreationOperation made)
    {
        string kind = Arena(made.Type)!;
        string of = kind.Substring(0, kind.Length - 3);
        if (made.Initializer != null || made.Arguments.Length > 1) return Refuse(made, $"this way of making a `StringBuilder` ({HasBuilder})");
        if (made.Arguments.Length == 0) return $"(newlist {of} (i32 0))";
        IOperation given = Bare(made.Arguments[0]);
        if (Number(given.Type) == "i32") return $"(newlist {of} {Expression(given)})";
        if (!IsText(given.Type)) return Refuse(made, $"this way of making a `StringBuilder` ({HasBuilder})");
        string held = Temp("builder"), text = Temp("text");
        return $"(seq {kind} ((let {line} {held} {kind} (newlist {of} (i32 0))) (let {line} {text} str {Expression(given)}) (if {line} (isnull (local {text})) () ((do {line} (list.addall (local {held}) (local {text})))))) (local {held}))";
    }

    // A method of a builder. What is appended is worked out before the builder is found to
    // be null, as .NET finds it when the call is made.
    string Built(IInvocationOperation call, IOperation builder)
    {
        string name = call.TargetMethod.Name;
        if (Taken(call) is not { } given) return Refuse(call, "naming what a method is given out of its order");
        string kind = Arena(builder.Type)!;
        string held = Temp("builder");
        switch (name, given.Count)
        {
            case ("Append", 1) when given[0].Type?.SpecialType == SpecialType.System_Char:
                return $"(seq {kind} ((let {line} {held} {kind} {Expression(builder)}) (do {line} (list.add (local {held}) {Expression(given[0])}))) (local {held}))";
            // A text made of pieces by `+` (`b.Append("row " + i)`) is appended piece by
            // piece: the same characters, each piece worked out in its turn as the joining
            // would, and no joined text made. Each piece's units go in at once
            // (`list.addall`, a `memory.copy`); a piece that is none adds nothing, as a
            // piece that is none joins as nothing.
            case ("Append", 1) when IsText(given[0].Type) || Number(given[0].Type) != null:
                var pieces = new List<IOperation>();
                Pieces(given[0], pieces);
                var worked = new List<string> { $"(let {line} {held} {kind} {Expression(builder)})" };
                var added = new List<string>();
                foreach (IOperation piece in pieces)
                {
                    // A text written in the code goes in from the module's own bytes
                    // (`emit/append.rs`): no text is made of it to be copied again.
                    if (piece.ConstantValue is { HasValue: true, Value: string written })
                    {
                        added.Add($"(do {line} (list.addall (local {held}) {Text(written)}))");
                        continue;
                    }
                    string text = Temp("text");
                    if (piece.Type?.SpecialType == SpecialType.System_Char)
                    {
                        worked.Add($"(let {line} {text} char {Expression(piece)})");
                        added.Add($"(do {line} (list.add (local {held}) (local {text})))");
                        continue;
                    }
                    // A whole number's digits go straight into the builder: the characters
                    // its text has, and no text made. A `ulong`'s are added at once
                    // (`list.addall`, `emit/append.rs`); the others are one, after their
                    // minus (`Text.cs`, `AppendWhole`).
                    if (piece.Type is not INamedTypeSymbol { TypeKind: TypeKind.Enum } && Number(piece.Type) is "i32" or "u32" or "i64" or "u64")
                    {
                        string of = Number(piece.Type)!;
                        string how = of switch { "i32" => "call frost.text.appendint", "u32" => "call frost.text.appenduint", "i64" => "call frost.text.appendlong", _ => "list.addall" };
                        worked.Add($"(let {line} {text} {of} {Expression(piece)})");
                        added.Add($"(do {line} ({how} (local {held}) (local {text})))");
                        continue;
                    }
                    worked.Add($"(let {line} {text} str {AsText(piece)})");
                    string add = $"(do {line} (list.addall (local {held}) (local {text})))";
                    // A number's text is never none.
                    bool some = !IsText(piece.Type);
                    added.Add(some ? add : $"(if {line} (isnull (local {text})) () ({add}))");
                }
                return $"(seq {kind} ({string.Join(" ", worked)} {StopIf($"(isnull (local {held}))")} {string.Join(" ", added)}) (local {held}))";
            case ("Clear", 0):
                return $"(seq {kind} ((let {line} {held} {kind} (nonnull {Expression(builder)})) (do {line} (list.clear (local {held})))) (local {held}))";
            // What it holds, copied once from its array into a text.
            case ("ToString", 0):
                return $"(seq str ((let {line} {held} {kind} (nonnull {Expression(builder)}))) (fromchars (local {held}) (i32 0) (length (local {held}))))";
            default:
                return Refuse(call, $"`StringBuilder.{name}` of these ({HasBuilder})");
        }
    }

    // The pieces a text joined by `+` is made of, left to right (a text written whole is one);
    // a piece made an `object` to be joined is the piece itself.
    static void Pieces(IOperation op, List<IOperation> pieces)
    {
        if (op is IConversionOperation { OperatorMethod: null } boxed && boxed.Type?.SpecialType == SpecialType.System_Object) op = boxed.Operand;
        if (op is IBinaryOperation { OperatorKind: BinaryOperatorKind.Add, OperatorMethod: null or { ContainingType.SpecialType: SpecialType.System_String } } joined
            && IsText(joined.Type) && !op.ConstantValue.HasValue)
        {
            Pieces(joined.LeftOperand, pieces);
            Pieces(joined.RightOperand, pieces);
            return;
        }
        pieces.Add(op);
    }
}
