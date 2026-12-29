// Fusion, the engine's `Parallel` (`lib/Parallel.cs`): `Parallel.For(from, to, i => ...)`
// and `Parallel.For(from, to, part, (i, p) => ...)` are written as the counted loop they are,
// the lambda's body in place and its index the loop's counter, never as a delegate. Every
// script is held as it compiles to each iteration writing only its own row or slot
// (`Scripts.Threads.cs`, CW111), so the iterations in order give what any number of threads
// gives: a page's module and machine code run them on one thread, with the same bits.
//
// `from` and `to` are worked out once, before the first iteration, as .NET does. A `return`
// in the body ends that iteration (`continue`). What the body hands its second parameter is
// a part's columns or a bundle, and the parameter is that part or bundle wherever it is named.
// `Parallel.ForEach` is not in Fusion yet: `Parallel.For(0, items.Length, i => ...)` is.
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    static bool IsParallel(IMethodSymbol method) =>
        method.ContainingType is { Name: "Parallel", ContainingNamespace: { Name: "Coldwave", ContainingNamespace.IsGlobalNamespace: true } } && method.Name is "For" or "ForEach";

    // A lambda that is the body of a `Parallel` loop, by where it is written: it is written in
    // place, so it is no function of its own, and what it names is the method's around it.
    bool InPlace(IMethodSymbol? function) =>
        function is { MethodKind: MethodKind.AnonymousFunction } && (queried.Contains(function) || Owned.Declared(function).FirstOrDefault()?.GetSyntax() is AnonymousFunctionExpressionSyntax lambda
        && lambda.Parent is ArgumentSyntax { Parent: ArgumentListSyntax { Parent: InvocationExpressionSyntax call } }
        && call.Expression is MemberAccessExpressionSyntax { Name.Identifier.ValueText: "For" or "ForEach" } named
        && named.Expression.ToString() is "Parallel" or "Coldwave.Parallel" or "global::Coldwave.Parallel");

    // The function a name or an operation is in, a `Parallel` loop's body being the method around it.
    IMethodSymbol? Around(IMethodSymbol? function)
    {
        while (InPlace(function)) function = function!.ContainingSymbol as IMethodSymbol;
        return function;
    }

    // The parameters of a lambda whose body is written in place, each by the name of what it stands for: the
    // part or bundle a `Parallel` loop hands on, or a query's item (`Fusion.Linq.cs`).
    readonly Dictionary<IParameterSymbol, string> standing = new Dictionary<IParameterSymbol, string>(SymbolEqualityComparer.Default);

    // What a name is called in the trees.
    string Stands(ISymbol name) => name is IParameterSymbol parameter && standing.TryGetValue(parameter, out string? there) ? there : name.Name;

    // The body of the `Parallel` loop being written, and how many loops it is inside.
    IMethodSymbol? parallel;
    int parallelLoops;

    void Parallel(IInvocationOperation call)
    {
        IOperation? given = call.Arguments.LastOrDefault()?.Value;
        while (given is IDelegateCreationOperation or IConversionOperation)
            given = given is IDelegateCreationOperation made ? made.Target : ((IConversionOperation)given).Operand;
        if (given is not IAnonymousFunctionOperation lambda)
        {
            Refuse(call, "a `Parallel` loop whose body is not a lambda written in the call");
            return;
        }
        if (call.TargetMethod.Name == "ForEach")
        {
            Refuse(call, "`Parallel.ForEach` (write `Parallel.For(0, items.Length, i => ...)` with `items[i]`)");
            return;
        }
        IParameterSymbol index = lambda.Symbol.Parameters[0];
        if (Number(index.Type) != "i32") Refuse(call, "a `Parallel` loop whose index is not an `int`");
        string from = Temp("from"), to = Temp("to");
        Line($"(let {line} {from} i32 {Expression(call.Arguments[0].Value)})");
        Line($"(let {line} {to} i32 {Expression(call.Arguments[1].Value)})");
        if (call.Arguments.Length == 4)
        {
            IOperation with = call.Arguments[2].Value;
            while (with is IConversionOperation { IsImplicit: true } turned) with = turned.Operand;
            if ((Part(with) ?? Bundle(with)) is not string named)
            {
                Refuse(with, "a `Parallel` loop handed something other than a part's columns or a bundle");
                return;
            }
            standing[lambda.Symbol.Parameters[1]] = named;
        }
        (IMethodSymbol? outer, int outerLoops) = (parallel, parallelLoops);
        Line($"(for {line} {index.Name} (local {from}) (local {to})");
        loops++;
        (parallel, parallelLoops) = (lambda.Symbol, loops);
        Block(lambda.Body);
        (parallel, parallelLoops) = (outer, outerLoops);
        loops--;
        Line(")");
    }

    // A `return` in a `Parallel` loop's body: that iteration ends.
    bool Returned(IReturnOperation back)
    {
        if (parallel == null || back.ReturnedValue != null || !SymbolEqualityComparer.Default.Equals(Within(back), parallel)) return false;
        if (back.IsImplicit) return true;
        if (loops != parallelLoops) Refuse(back, "a `return` inside a loop of a `Parallel` loop's body (end the inner loop with `break`, then `return`)");
        else Line($"(continue {line})");
        return true;
    }
}
