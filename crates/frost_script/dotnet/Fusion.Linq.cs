// Fusion, queries (`System.Linq`): `xs.Where(x => ...).Select(x => ...).Sum()` over an array,
// a list or a string is written as the one counted loop it means, each lambda's body in
// place: no enumerator, no delegate, and nothing in the arena unless the answer is a list
// or an array. The loop is the one a hand would write, so what the optimiser does with that
// one it does with this.
//
// What .NET does is what the loop does: the items in order, each through the whole chain
// before the next (a `Where` that says no ends the item there); `Any`, `All` and `First` ask
// no further than the item that answers them; a sum of whole numbers stops where .NET
// throws; a sum of `float`s is made in `double` and rounded once, at the end; `Min` gives the
// first NaN it meets and asks no further, `Max` one only when there is nothing else, and
// neither tells 0 from -0.
//
// A query that is no loop where it is written is refused: one kept in a name, handed on or
// given back, which .NET runs again each time it is asked, and a lambda that is not written
// in the call. So is a lambda that may change a list of the items gone over.
using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    const string KeptQuery = "a query that is kept, handed on or given back (.NET runs one each time it is asked; written where its answer is, with `Count`, `Any`, `All`, `First`, `Sum`, `Min`, `Max`, `Average`, `ToArray`, `ToList` or a `foreach` at its end, it is one loop)";

    // What there is no loop for, and what to write in its place.
    static string NoQuery(string name) => $"`{name}` in a query (Fusion has `Where` and `Select`, and at the end `Count`, `Any`, `All`, `First`, `FirstOrDefault`, `Sum`, `Min`, `Max`, `Average`, `ToArray`, `ToList` or a `foreach`; instead: {name switch
    {
        "OrderBy" or "OrderByDescending" or "Order" or "OrderDescending" or "ThenBy" or "ThenByDescending" => "`var list = xs.ToList(); list.Sort((a, b) => a.Hp.CompareTo(b.Hp));`, which does not keep the order of two that compare equal, as `OrderBy` does: compare a second thing then",
        "GroupBy" or "ToLookup" or "CountBy" or "AggregateBy" => "a `Dictionary` from the key to a `List`, or to a number, filled in a `foreach`",
        "Join" or "GroupJoin" or "ToDictionary" => "a `Dictionary` of one side by its key, filled in a `foreach`, and `TryGetValue` for each of the other",
        "Distinct" or "DistinctBy" or "Union" or "Intersect" or "Except" or "ToHashSet" => "a `HashSet`: its `Add` says whether the item is new",
        "MinBy" or "MaxBy" => "a `foreach` that keeps the best item so far",
        "Take" or "Skip" => "`Where((x, i) => i < 3)`, or `>=`",
        "Contains" => "`Any(x => x == wanted)`",
        "Last" or "LastOrDefault" => "`xs[^1]` of an array, `list[list.Count - 1]` of a list",
        "Range" or "Repeat" => "a `for`",
        _ => "a `foreach`",
    }})";

    // `Enumerable`'s, and the two C# now finds before them for an array: `xs.Min()` and `Max()` of a span.
    static bool IsLinq(IMethodSymbol method) => method.ContainingType?.ToDisplayString() is string of
        && (of == "System.Linq.Enumerable" || of == "System.MemoryExtensions" && method.Name is "Min" or "Max" && method.Parameters.Length <= 1);

    // The query a value is, under the parentheses, the conversion to a sequence, and `from`.
    static IOperation UnderQuery(IOperation op)
    {
        while (true)
        {
            switch (op)
            {
                case IParenthesizedOperation inner: op = inner.Operand; break;
                case ITranslatedQueryOperation query: op = query.Operation; break;
                case IConversionOperation { IsImplicit: true } conversion when conversion.OperatorMethod == null || Collection(conversion.Type) == "Span": op = conversion.Operand; break;
                default: return op;
            }
        }
    }

    // The lambda written in a call as what it is given; none for anything else.
    static IAnonymousFunctionOperation? LambdaOf(IOperation given)
    {
        while (given is IDelegateCreationOperation or IConversionOperation or IParenthesizedOperation)
            given = given switch { IDelegateCreationOperation made => made.Target, IConversionOperation turned => turned.Operand, _ => ((IParenthesizedOperation)given).Operand };
        return given as IAnonymousFunctionOperation;
    }

    // The one value a lambda works out; none for one with statements.
    static IOperation? Gives(IAnonymousFunctionOperation lambda) => lambda.Body.Operations.Length > 0 && lambda.Body.Operations[0] is IReturnOperation { ReturnedValue: IOperation value } ? value : null;

    // One step of a query: a `Where` (or, for `All`, one that keeps what the lambda says no to) or a `Select`.
    enum Step { Where, Unless, Select }

    // What is gone over, and what is done with each item, in order.
    sealed class Query
    {
        public IOperation Source = null!;
        public readonly List<(Step How, IAnonymousFunctionOperation Lambda)> Steps = new List<(Step, IAnonymousFunctionOperation)>();
        // Whether there are as many answers as items.
        public bool All => Steps.All(step => step.How == Step.Select);
    }

    // The lambdas of the queries of the method being written, whose bodies are in place.
    readonly HashSet<IMethodSymbol> queried = new HashSet<IMethodSymbol>(SymbolEqualityComparer.Default);

    // Before a method is written: which of the functions inside it are its queries' own.
    void Queried(IOperation root)
    {
        foreach (IOperation op in root.Descendants())
            if (op is IInvocationOperation call && IsLinq(call.TargetMethod))
                foreach (IArgumentOperation given in call.Arguments.Skip(1))
                    if (LambdaOf(given.Value) is IAnonymousFunctionOperation lambda) queried.Add(lambda.Symbol);
    }

    // The query a call ends, or a `foreach` goes over; none, refused, when it is not one loop.
    Query? Queries(IOperation op, Query? query = null)
    {
        query ??= new Query();
        op = UnderQuery(op);
        if (op is IInvocationOperation { TargetMethod: { Name: "Where" or "Select" } } call && IsLinq(call.TargetMethod))
        {
            if (Queries(call.Arguments[0].Value, query) == null) return null;
            return Adds(query, call, call.TargetMethod.Name == "Where" ? Step.Where : Step.Select) ? query : null;
        }
        if (EachOf(op.Type) is not ITypeSymbol element || Arena(op.Type) == null || Value(element) == null || IsStack(op.Type))
        {
            Refuse(op, op is IInvocationOperation other && IsLinq(other.TargetMethod) ? NoQuery(other.TargetMethod.Name)
                : $"a query over a `{op.Type?.ToDisplayString()}` (Fusion has them over an array, a list and a string)");
            return null;
        }
        query.Source = op;
        return query;
    }

    // The step a call adds to a query, its lambda looked at; false, refused, when it is none.
    bool Adds(Query query, IInvocationOperation call, Step how)
    {
        if (LambdaOf(call.Arguments[1].Value) is not IAnonymousFunctionOperation lambda)
        {
            Refuse(call.Arguments[1], $"what `{call.TargetMethod.Name}` asks of each item as anything but a lambda written in the call (`x => {(how == Step.Select ? "x.Hp" : "x.Hp > 0")}`)");
            return false;
        }
        if (Gives(lambda) is not IOperation value)
        {
            Refuse(lambda, "a query's lambda with statements in it (one that is a value is written in the loop)");
            return false;
        }
        if (Value(value.Type) == null)
        {
            Refuse(value, $"a query of `{value.Type?.ToDisplayString()}`");
            return false;
        }
        // .NET goes over some lists as they were when the query began, and stops at others
        // when they change: no lambda may change one of the same items.
        if (Collection(query.Source.Type) == "List" && Disturbing(value, ElementOf(query.Source.Type)!) is IOperation changes)
        {
            Refuse(changes, "changing a list of the same items inside a query over one");
            return false;
        }
        query.Steps.Add((how, lambda));
        return true;
    }

    // The first thing in a lambda that may change a list of `element`s: how long it is, or an item of it.
    IOperation? Disturbing(IOperation value, ITypeSymbol element) =>
        Resizes(value, element, new HashSet<ISymbol>(SymbolEqualityComparer.Default))
        ?? value.DescendantsAndSelf().FirstOrDefault(op => op is IPropertyReferenceOperation { Property.IsIndexer: true, Instance: IOperation of } && Collection(of.Type) == "List" && Writes(op));

    // The statements `write` writes, as the words of a `seq`.
    string Statements(Action write)
    {
        int start = code.Length;
        List<string>? was = held;
        held = null;
        try
        {
            write();
            return code.ToString(start, code.Length - start).Trim();
        }
        finally
        {
            code.Length = start;
            held = was;
        }
    }

    // The loop of a query: `each` writes what is done with an answer, by its name, its type and the item's row
    // (`rows`: whether it reads that).
    void Looped(Query query, string over, Action<string, ITypeSymbol, string> each, bool rows = false)
    {
        // A step that asks where its item is, after one that leaves some out, counts them itself.
        var places = new Dictionary<int, string>();
        bool all = true;
        for (int at = 0; at < query.Steps.Count; at++)
        {
            if (!all && query.Steps[at].Lambda.Symbol.Parameters.Length == 2)
            {
                places[at] = Temp("place");
                Line($"(let {line} {places[at]} i32 (i32 0))");
            }
            all &= query.Steps[at].How == Step.Select;
        }
        string row = Temp("at"), item = Temp("item");
        ITypeSymbol of = EachOf(query.Source.Type)!;
        // A list nobody asks the rows of is gone over as a `foreach` goes over it.
        rows |= Collection(query.Source.Type) != "List" || query.Steps.Where((step, at) => step.Lambda.Symbol.Parameters.Length == 2 && !places.ContainsKey(at)).Any();
        Line(rows ? $"(for {line} {row} (i32 0) (length {over})" : $"(each {line} {item} {Value(of)} {over}");
        depth++;
        if (rows) Line($"(let {line} {item} {Value(of)} (index {over} (local {row})))");
        int ifs = 0, outer = line;
        for (int at = 0; at < query.Steps.Count; at++)
        {
            var (how, lambda) = query.Steps[at];
            IOperation value = Gives(lambda)!;
            Given(lambda, 0, item);
            if (lambda.Symbol.Parameters.Length == 2)
            {
                Given(lambda, 1, places.TryGetValue(at, out string? place) ? place : row, always: place != null);
                if (place != null) Line($"(set {line} (local {place}) (bin add i32 (local {place}) (i32 1)))");
            }
            // .NET names the line the lambda is on when it stops in one.
            line = On(value.Syntax.GetLocation());
            if (how == Step.Select)
            {
                of = Bind(value.Type)!;
                item = Temp("item");
                Line($"(let {line} {item} {Value(of)} {Expression(value)})");
            }
            else
            {
                string asked = Expression(value);
                Line($"(if {line} {(how == Step.Unless ? $"(not bool {asked})" : asked)}");
                Line(" (");
                depth++;
                ifs++;
            }
            line = outer;
        }
        each($"(local {item})", of, row);
        for (; ifs > 0; ifs--)
        {
            depth--;
            Line(" )");
            Line(" ())");
        }
        depth--;
        Line(")");
    }

    // A lambda's parameter is the item's own name, unless the lambda gives it another value.
    void Given(IAnonymousFunctionOperation lambda, int at, string item, bool always = false)
    {
        IParameterSymbol parameter = lambda.Symbol.Parameters[at];
        if (always || lambda.Body.Descendants().Any(op => op is IParameterReferenceOperation use && SymbolEqualityComparer.Default.Equals(use.Parameter, parameter) && Writes(use)))
        {
            string own = Temp(parameter.Name);
            Line($"(let {line} {own} {Value(parameter.Type)} (local {item}))");
            item = own;
        }
        standing[parameter] = item;
    }

    // `foreach (var x in xs.Where(...))`: the query's loop with the body in it.
    bool Each(IForEachLoopOperation loop, IOperation asked)
    {
        if (UnderQuery(asked) is not IInvocationOperation { TargetMethod: { Name: "Where" or "Select" } method } || !IsLinq(method)) return false;
        if (Queries(asked) is not Query query) return true;
        if (loop.LoopControlVariable is not IVariableDeclaratorOperation { Symbol: { RefKind: RefKind.None } name })
        {
            Refuse(loop, "a `foreach` over a query that takes each answer apart");
            return true;
        }
        // .NET looks at the list each time round and stops when the body has changed it.
        if (Collection(query.Source.Type) == "List" && Disturbing(loop.Body, ElementOf(query.Source.Type)!) is IOperation changes)
        {
            Refuse(changes, "changing a list of the same items inside a `foreach` over a query of one");
            return true;
        }
        Looped(query, Source(query), (item, of, _) =>
        {
            if (!SymbolEqualityComparer.Default.Equals(Bind(name.Type), Bind(of))) Refuse(loop, "a `foreach` whose name is not of the answers' own type");
            Line(Let(name, Value(of)!, item));
            loops++;
            Block(loop.Body);
            loops--;
        });
        return true;
    }

    // What a query goes over, worked out once; .NET throws where it is null.
    string Source(Query query)
    {
        string over = Temp("over");
        string source = Expression(query.Source);
        Line($"(let {line} {over} {Arena(query.Source.Type)} {(Collection(query.Source.Type) == "Span" ? source : $"(nonnull {source})")})");
        return $"(local {over})";
    }

    // A query with its end, as a value; none for what is no query.
    string? Linq(IOperation op)
    {
        if (op is ITranslatedQueryOperation) op = UnderQuery(op);
        if (op is not IInvocationOperation call || !IsLinq(call.TargetMethod) || call.Arguments.Length == 0) return null;
        string name = call.TargetMethod.Name;
        if (name is "Where" or "Select") return Refuse(op, KeptQuery);
        bool lambda = call.Arguments.Length == 2 && IsDelegate(call.TargetMethod.Parameters[1].Type);
        bool ends = name switch
        {
            "All" => lambda,
            "Count" or "Any" or "First" or "FirstOrDefault" or "Sum" or "Min" or "Max" or "Average" => lambda || call.Arguments.Length == 1,
            "ToArray" or "ToList" => call.Arguments.Length == 1,
            _ => false,
        };
        if (!ends) return Refuse(op, NoQuery(name));
        if (Value(call.Type) is not string gives) return null;
        if (Queries(call.Arguments[0].Value) is not Query query) return "()";
        if (lambda && !Adds(query, call, name is "Sum" or "Min" or "Max" or "Average" ? Step.Select : name == "All" ? Step.Unless : Step.Where)) return "()";
        string answer = Temp("answer"), local = $"(local {answer})";
        string body = Statements(() =>
        {
            string over = Source(query);
            switch (name)
            {
                case "Count": Counts(query, over, answer); break;
                case "Any" or "All": Answers(query, over, answer, name == "Any"); break;
                case "First" or "FirstOrDefault": Finds(query, over, answer, call.Type!, name == "First"); break;
                case "Sum" or "Average": local = Sums(op, query, over, answer, name == "Average", gives); break;
                case "Min" or "Max": Bounds(op, query, over, answer, name == "Min", gives); break;
                default: local = Collects(query, over, answer, ElementOf(call.Type)!, name == "ToArray"); break;
            }
        });
        return $"(seq {gives} ({body}) {local})";
    }

    void Counts(Query query, string over, string answer)
    {
        if (query.Steps.Count == 0)
        {
            Line($"(let {line} {answer} i32 (length {over}))");
            return;
        }
        Line($"(let {line} {answer} i32 (i32 0))");
        Looped(query, over, (item, of, _) => Line($"(set {line} (local {answer}) (bin add i32 (local {answer}) (i32 1)))"));
    }

    void Answers(Query query, string over, string answer, bool any)
    {
        // An array or a list of which nothing is left out has an answer when it has an item:
        // .NET reads how many there are and asks no `Select` anything.
        if (query.All && !IsText(query.Source.Type) && query.Steps.All(step => step.Lambda.Symbol.Parameters.Length == 1))
        {
            Line($"(let {line} {answer} bool (bin ne i32 (length {over}) (i32 0)))");
            return;
        }
        Line($"(let {line} {answer} bool (bool {(any ? 0 : 1)}))");
        Looped(query, over, (item, of, _) =>
        {
            Line($"(set {line} (local {answer}) (bool {(any ? 1 : 0)}))");
            Line($"(break {line})");
        });
    }

    void Finds(Query query, string over, string answer, ITypeSymbol type, bool must)
    {
        string found = Temp("found");
        Line($"(let {line} {answer} {Value(type)} {Zero(type)})");
        if (must) Line($"(let {line} {found} bool (bool 0))");
        Looped(query, over, (item, of, _) =>
        {
            Line($"(set {line} (local {answer}) {item})");
            if (must) Line($"(set {line} (local {found}) (bool 1))");
            Line($"(break {line})");
        });
        if (must) Line(StopIf($"(not bool (local {found}))"));
    }

    // The sum, or the mean, of the answers: the value that is it.
    string Sums(IOperation op, Query query, string over, string answer, bool mean, string gives)
    {
        string? summed = null;
        string count = Temp("count");
        string body = Statements(() => Looped(query, over, (item, of, _) =>
        {
            string? kind = of.TypeKind == TypeKind.Enum ? null : Number(of);
            // .NET sums an `int` as an `int`, and for the mean as a `long`; a `float` as a `double`.
            summed = kind switch { "i32" => mean ? "i64" : "i32", "i64" => "i64", "f32" or "f64" => "f64", _ => null };
            if (summed == null)
            {
                Refuse(op, $"a sum of `{of.ToDisplayString()}` (Fusion has it of `int`, `long`, `float` and `double`)");
                return;
            }
            string one = kind == summed ? item : $"(conv {kind} {summed} {item})";
            // .NET throws where a sum of whole numbers passes the largest or the smallest.
            string next = Temp("next");
            if (summed == "i32")
            {
                Line($"(let {line} {next} i64 (bin add i64 (conv i32 i64 (local {answer})) (conv i32 i64 {one})))");
                Line(StopIf($"(bin ne i64 (local {next}) (conv i32 i64 (conv i64 i32 (local {next}))))"));
                Line($"(set {line} (local {answer}) (conv i64 i32 (local {next})))");
            }
            else if (kind == "i64")
            {
                // Both that were added have one sign and the sum the other.
                Line($"(let {line} {next} i64 (bin add i64 (local {answer}) {one}))");
                Line(StopIf($"(bin lt i64 (bin and i64 (bin xor i64 (local {answer}) (local {next})) (bin xor i64 {one} (local {next}))) (i64 0))"));
                Line($"(set {line} (local {answer}) (local {next}))");
            }
            else Line($"(set {line} (local {answer}) (bin add {summed} (local {answer}) {one}))");
            if (mean && !query.All) Line($"(set {line} (local {count}) (bin add i64 (local {count}) (i64 1)))");
        }));
        if (summed == null) return "()";
        Line($"(let {line} {answer} {summed} ({summed} {(summed == "f64" ? "0x0000000000000000" : "0")}))");
        if (mean) Line($"(let {line} {count} i64 {(query.All ? $"(conv i32 i64 (length {over}))" : "(i64 0)")})");
        Line(body);
        string sum = $"(local {answer})";
        if (mean)
        {
            Line(StopIf($"(bin eq i64 (local {count}) (i64 0))"));
            sum = $"(bin div f64 {(summed == "f64" ? sum : $"(conv {summed} f64 {sum})")} (conv i64 f64 (local {count})))";
            summed = "f64";
        }
        return summed == gives ? sum : $"(conv {summed} {gives} {sum})";
    }

    void Bounds(IOperation op, Query query, string over, string answer, bool least, string gives)
    {
        if (Number(op.Type) == null || gives == "bool" || op.Type!.TypeKind == TypeKind.Enum)
        {
            Refuse(op, $"the {(least ? "least" : "greatest")} of `{op.Type?.ToDisplayString()}` (Fusion has it of numbers)");
            return;
        }
        // It begins as the farthest there is, so an item is asked one thing; whether there was
        // one is asked of how many there are, or kept where some are left out.
        bool floating = gives is "f32" or "f64";
        string? far = gives switch
        {
            "i32" => least ? "2147483647" : "-2147483648",
            "i64" => least ? "9223372036854775807" : "-9223372036854775808",
            "f32" => least ? "0x7f800000" : "0x7fc00000",
            "f64" => least ? "0x7ff0000000000000" : "0x7ff8000000000000",
            _ => null,
        };
        string? found = far != null && query.All && !IsText(query.Source.Type) ? null : Temp("found");
        Line($"(let {line} {answer} {gives} {(far == null ? Zero(op.Type) : $"({gives} {far})")})");
        if (found == null) Line(StopIf($"(bin eq i32 (length {over}) (i32 0))"));
        else Line($"(let {line} {found} bool (bool 0))");
        Looped(query, over, (item, of, _) =>
        {
            if (found != null && far != null) Line($"(set {line} (local {found}) (bool 1))");
            if (floating && least)
            {
                // The least is the first NaN there is, and nothing is asked after it: one question
                // finds both a lesser item and a NaN.
                Line($"(if {line} (not bool (bin ge {gives} {item} (local {answer}))) ((set {line} (local {answer}) {item}) (if {line} (bin ne {gives} {item} {item}) ((break {line})) ())) ())");
                return;
            }
            string better = $"(bin {(least ? "lt" : "gt")} {gives} {item} (local {answer}))";
            // The greatest is a NaN only until there is a number.
            if (floating) better = $"(orelse {better} (bin ne {gives} (local {answer}) (local {answer})))";
            if (far == null) better = $"(orelse (not bool (local {found})) {better})";
            Line($"(if {line} {better} ((set {line} (local {answer}) {item})) ())");
            if (far == null) Line($"(set {line} (local {found}) (bool 1))");
        });
        if (found != null) Line(StopIf($"(not bool (local {found}))"));
    }

    // The answers as a list or an array of their own: the value that is it.
    string Collects(Query query, string over, string answer, ITypeSymbol element, bool array)
    {
        string of = Value(element)!, room = query.All ? $"(length {over})" : "(i32 0)";
        if (array && query.All)
        {
            // As many as there are items: each is put in its place.
            Line($"(let {line} {answer} {of}[] (newarray {of} {room}))");
            Looped(query, over, (item, type, row) => Line($"(set {line} (index (local {answer}) (local {row})) {item})"), rows: true);
            return $"(local {answer})";
        }
        Line($"(let {line} {answer} {of}[+] (newlist {of} {room}))");
        // By its rows: the list being made is not the one gone over, so nothing asks whether that changed.
        Looped(query, over, (item, type, _) => Line($"(do {line} (list.add (local {answer}) {item}))"), rows: true);
        return array ? $"(call {Fn(Lib("FusedList", element), "ToArray", m => m.Parameters.Length == 1 && Collection(m.Parameters[0].Type) == "List")} (local {answer}))" : $"(local {answer})";
    }
}
