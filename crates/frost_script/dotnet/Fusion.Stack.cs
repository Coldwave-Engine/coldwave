// Fusion, `Stack<T>`: a list, used from its end. The trees have no stack of their own and
// need none: what .NET keeps in a stack's array, bottom first, is what a list of the same
// pushes holds in the same order, and a push, a pop and a `Clear` are each one change, as
// a list's `Add`, `RemoveAt` and `Clear` are. So a stack is the trees' `T[+]`
// (`Collection`), kept in a static field, handed on and held to the escape proof as any
// list is, and only what a stack does its own way is written here: `Push`, `Pop`, `Peek`,
// `TryPop`, `TryPeek`, `ToArray` and `foreach`, which go from the top down. `Count`,
// `Clear` and `Contains` are a list's. A list or another stack made from a stack, and a
// stack handed to a list's method, would go over it from the top down: refused (its
// `ToArray()` says the order). Where .NET throws (a stack that is null, `Pop` or
// `Peek` of an empty one, a push or a pop while a `foreach` goes over it), the step stops
// on that line.
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    const string HasStack = "a stack in Fusion has `Push`, `Pop`, `Peek`, `TryPop`, `TryPeek`, `Clear`, `Contains`, `ToArray`, `Count` and `foreach` over it";

    static bool IsStack(ITypeSymbol? type) => (Bind(type) as INamedTypeSymbol)?.ConstructedFrom.ToDisplayString() == "System.Collections.Generic.Stack<T>";

    // A method of a stack that is not a list's own; none for `Clear` and `Contains`, which are.
    string? Stacked(IInvocationOperation call, IOperation stack)
    {
        string name = call.TargetMethod.Name;
        if (name is "Clear" or "Contains") return null;
        if (Taken(call) is not { } given) return Refuse(call, "naming what a method is given out of its order");
        ITypeSymbol element = ElementOf(stack.Type)!;
        string kind = Arena(stack.Type)!, item = Value(element)!;
        string held = Temp("stack"), count = Temp("count");
        // The stack and how many it holds, and its top: the last of the list.
        string Has(string of) => $"(let {line} {held} {kind} (nonnull {of})) (let {line} {count} i32 (length (local {held})))";
        string last = $"(bin sub i32 (local {count}) (i32 1))";
        string top = $"(index (local {held}) {last})", drop = $"(do {line} (list.removeat (local {held}) {last}))";
        string some = $"(bin gt i32 (local {count}) (i32 0))";
        switch (name, given.Count)
        {
            case ("Push", 1):
                return $"(list.add {Expression(stack)} {Expression(given[0])})";
            // An empty stack has no top: .NET throws.
            case ("Peek", 0):
                return $"(seq {item} ({Has(Expression(stack))} {StopIf($"(bin eq i32 (local {count}) (i32 0))")}) {top})";
            case ("Pop", 0):
                string popped = Temp("top");
                return $"(seq {item} ({Has(Expression(stack))} {StopIf($"(bin eq i32 (local {count}) (i32 0))")} (let {line} {popped} {item} {top}) {drop}) (local {popped}))";
            // The top when there is one, and the type's zero when there is not; where the
            // `out` goes is found before the stack is looked at, as C# finds it.
            case ("TryPeek" or "TryPop", 1):
                var before = new List<string>();
                string of = QuietPlace(given[0]) ? Expression(stack) : Kept(stack, before);
                string found = $"(if {item} {some} {top} {Zero(element)})";
                string put = given[0] switch
                {
                    IDiscardOperation => "",
                    IDeclarationExpressionOperation { Expression: ILocalReferenceOperation fresh } => $" (let {line} {fresh.Local.Name} {item} {found})",
                    IOperation place => $" (set {line} {KeptPlace(place, before)} {found})",
                };
                string gone = name == "TryPop" ? $" (if {line} {some} ({drop}) ())" : "";
                return $"(seq bool ({string.Concat(before.Select(one => one + " "))}{Has(of)}{put}{gone}) {some})";
            // From the top down, as .NET's.
            case ("ToArray", 0):
                string all = Temp("all"), at = Temp("at");
                return $"(seq {item}[] ({Has(Expression(stack))} (let {line} {all} {item}[] (newarray {item} (local {count})))"
                    + $" (for {line} {at} (i32 0) (local {count}) (set {line} (index (local {all}) (local {at})) (index (local {held}) (bin sub i32 {last} (local {at})))))) (local {all}))";
            default:
                return Refuse(call, $"`Stack.{name}` ({HasStack})");
        }
    }

    // `foreach` over a stack: from the top down. It goes over the list the stack is, whose
    // own `foreach` stops the step when the stack is changed meanwhile, and takes at each
    // turn the item as far from the top as the turn is from the first.
    bool EachPushed(IForEachLoopOperation loop, ITypeSymbol element, IOperation over)
    {
        if (loop.LoopControlVariable is not IVariableDeclaratorOperation { Symbol: { RefKind: RefKind.None } local } || !SymbolEqualityComparer.Default.Equals(Bind(local.Type), element))
        {
            Refuse(loop, "a `foreach` whose name is not of the elements' own type");
            return true;
        }
        string kind = Value(element)!, held = Temp("stack"), at = Temp("at"), turn = Temp("each");
        Line($"(let {line} {held} {Arena(over.Type)} (nonnull {Expression(over)}))");
        Line($"(let {line} {at} i32 (length (local {held})))");
        Line($"(each {line} {turn} {kind} (local {held})");
        depth++;
        Line($"(set {line} (local {at}) (bin sub i32 (local {at}) (i32 1)))");
        Line($"(let {line} {local.Name} {kind} (index (local {held}) (local {at})))");
        depth--;
        loops++;
        Block(loop.Body);
        loops--;
        Line(")");
        return true;
    }
}
