// Fusion, exceptions: `throw` with what it says, `try`, `catch`, `finally` and `using`.
// See `Fusion.Walk.cs`; the engine's side is `fusion/emit/caught.rs`.
//
// Fusion has no exception objects. What is thrown is kept as three things: the line it
// was thrown on, its kind (a number for its class) and its words (what the .NET host
// would say of it: the class's name, a colon and the message). In the trees:
//
//   (stop LINE)                 a stop with nothing said: one of .NET's own exceptions
//   (throw LINE KIND SAID)      `throw new X(message)`: X's kind, and "X: message"
//   (try LINE NAME BODY...)     BODY; NAME is then 0, or the kind of the stop that ended it
//   (rethrow LINE NAME)         what NAME caught, again as it was
//   (leave LINE NAME)           out of NAME's BODY with nothing caught
//
// - **Kinds.** 1 is every stop of Fusion's own checks and every exception of .NET's a
//   script throws (an index past the end, no object, `InvalidOperationException`): which of
//   .NET's it would be is not kept. 2 is the engine refusing a call (`EngineError`). From 3
//   up, each of the script's own exception classes, in the order the script declares them.
// - **`catch`** is therefore of one of the script's own exception classes or of
//   `EngineError`: a clause that could catch one of .NET's (`catch`, `catch (Exception)`)
//   is refused, since it would have to catch what Fusion does not tell apart. The caught
//   exception is not an object: a clause that reads the one it names is refused, and so is
//   `when`, which .NET runs before the `finally`s between the throw and the clause.
// - **`finally`** is written once, after the `try`: the body's stops come to it as
//   everything else does (the emitter makes every stop inside a `try` a branch), and a
//   `return`, `break` or `continue` out of the body leaves a number saying which, goes on to
//   the `finally`, and is done after it. What stopped the body is thrown again after the
//   `finally`, so the step stops on the first line with the first words, as under .NET,
//   where the host sees an exception only after the `finally`s have run.
// - **`using`** is a `try` and a `finally` that calls `Dispose`, of the script's own
//   classes and structs.
using System;
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Globalization;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    // The kinds of a stop, as `fusion/tree.rs` has them.
    const int CheckedKind = 1, RefusedKind = 2, FirstThrown = 3;

    // The method being written.
    IMethodSymbol? writing;

    static bool IsException(ITypeSymbol? type)
    {
        for (ITypeSymbol? at = type; at != null; at = at.BaseType)
            if (at.ToDisplayString() == "System.Exception") return true;
        return false;
    }

    static bool IsEngineError(ITypeSymbol? type) => type is { Name: "EngineError", ContainingNamespace: { Name: "Coldwave", ContainingNamespace: { IsGlobalNamespace: true } } };

    // Declared in the script's own files.
    static bool Scripted(ISymbol symbol) => Owned.Games(symbol);

    SemanticModel Model(SyntaxNode syntax) => syntax.SyntaxTree == model.SyntaxTree ? model : Owned.Model(model.Compilation, syntax.SyntaxTree);

    // The script's own exception classes, in the order it declares them.
    List<INamedTypeSymbol>? thrown;
    Compilation? thrownIn;

    List<INamedTypeSymbol> Thrown()
    {
        if (thrown != null && thrownIn == model.Compilation) return thrown;
        var all = new List<INamedTypeSymbol>();
        foreach (SyntaxTree tree in model.Compilation.SyntaxTrees)
            foreach (ClassDeclarationSyntax declared in tree.GetRoot().DescendantNodes().OfType<ClassDeclarationSyntax>())
                if (Model(declared).GetDeclaredSymbol(declared) is INamedTypeSymbol type && Scripted(type) && IsException(type) && !all.Contains(type, SymbolEqualityComparer.Default)) all.Add(type);
        (thrown, thrownIn) = (all, model.Compilation);
        return all;
    }

    int Kind(ITypeSymbol type) => IsEngineError(type) ? RefusedKind
        : Thrown().FindIndex(one => SymbolEqualityComparer.Default.Equals(one, type.OriginalDefinition)) is int at && at >= 0 ? FirstThrown + at : CheckedKind;

    // .NET's exceptions whose constructor of one string makes that string the message.
    static readonly HashSet<string> Saying = new HashSet<string>
    {
        "System.Exception", "System.SystemException", "System.ApplicationException", "System.InvalidOperationException", "System.ArgumentException",
        "System.NotSupportedException", "System.NotImplementedException", "System.FormatException", "System.ArithmeticException",
        "System.OverflowException", "System.DivideByZeroException", "System.IndexOutOfRangeException", "System.InvalidCastException",
        "System.NullReferenceException", "System.TimeoutException", "System.Collections.Generic.KeyNotFoundException", "System.IO.InvalidDataException",
    };

    // What a constructor of an exception class does when it does nothing but hand on to the
    // class above: which of its parameters becomes the message (-1 when none does); none
    // when it does anything else, or its class keeps something of its own.
    int? HandsOn(INamedTypeSymbol type, IMethodSymbol? made, int depth = 0)
    {
        if (depth > 8) return null;
        // One of .NET's own made another way says what .NET makes of it, which is not kept:
        // it is a stop with nothing said, and what it is made of is written in the code.
        if (!Scripted(type))
            return (IsEngineError(type) || Saying.Contains(type.ToDisplayString())) && made is { Parameters: { Length: 1 } } && IsText(made.Parameters[0].Type) ? 0 : -1;
        if (type.IsGenericType || type.BaseType is not INamedTypeSymbol above) return null;
        if (type.GetMembers().Any(member => member is IFieldSymbol { IsStatic: false } or IPropertySymbol { IsStatic: false })) return null;
        IMethodSymbol? bare = above.InstanceConstructors.FirstOrDefault(one => one.Parameters.Length == 0);
        IInvocationOperation? hands = null;
        if (made is { IsImplicitlyDeclared: false })
        {
            if (Owned.Declared(made).FirstOrDefault()?.GetSyntax() is not ConstructorDeclarationSyntax syntax) return null;
            if (Model(syntax).GetOperation(syntax) is not IConstructorBodyOperation body) return null;
            if ((body.BlockBody ?? body.ExpressionBody) is { Operations: { Length: > 0 } }) return null;
            hands = body.Initializer is IExpressionStatementOperation { Operation: IInvocationOperation handed } ? handed : null;
        }
        if (hands == null || hands.IsImplicit) return HandsOn(above, bare, depth + 1) == -1 ? -1 : null;
        if (!SymbolEqualityComparer.Default.Equals(hands.TargetMethod.ContainingType, above)) return null;
        if (hands.Arguments.Any(given => !(given.Value is IParameterReferenceOperation || given.Value.ConstantValue.HasValue))) return null;
        int? theirs = HandsOn(above, hands.TargetMethod, depth + 1);
        if (theirs is null or -1) return theirs;
        return hands.Arguments.FirstOrDefault(given => given.Parameter?.Ordinal == theirs)?.Value is IParameterReferenceOperation mine ? mine.Parameter.Ordinal : null;
    }

    // A type's name as .NET says it: its namespaces with `.` between, the classes it is in with `+`.
    static string RuntimeName(INamedTypeSymbol type)
    {
        string name = type.MetadataName;
        for (INamedTypeSymbol? at = type.ContainingType; at != null; at = at.ContainingType) name = at.MetadataName + "+" + name;
        for (INamespaceSymbol? at = type.ContainingNamespace; at is { IsGlobalNamespace: false }; at = at.ContainingNamespace) name = at.Name + "." + name;
        return name;
    }

    // `throw new X(...)` and `throw;` as a statement of the trees.
    string Throw(IThrowOperation op)
    {
        IOperation? made = op.Exception;
        while (made is IConversionOperation { OperatorMethod: null } under) made = under.Operand;
        if (made == null)
            return catching.Count > 0 ? $"(rethrow {line} {catching.Peek()})" : Refuse(op, "`throw;` outside a `catch`");
        if (made is not IObjectCreationOperation { Initializer: null, Type: INamedTypeSymbol type } creation || !IsException(type))
            return Refuse(op, "`throw` of what is not made where it is thrown (Fusion keeps what is thrown as its kind, its line and its words, not as an object: write `throw new ...`)");
        // .NET runs a class's static constructor before the first object of the class is
        // made, and what that does or throws is seen then: no object is made here.
        for (INamedTypeSymbol? at = type; at != null && Scripted(at); at = at.BaseType)
            if (at.StaticConstructors.Any(begins => !begins.IsImplicitlyDeclared))
                return Refuse(op, $"throwing a `{type.Name}`, whose class{(SymbolEqualityComparer.Default.Equals(at, type) ? "" : $" is below `{at.Name}`, which")} has a static constructor (.NET runs it before the first `{type.Name}` is made, and throws another exception if it throws; Fusion makes no object of what is thrown, and would not run it: give the class no static constructor)");
        if (HandsOn(type, creation.Constructor) is not int says)
            return Refuse(op, $"throwing a `{type.Name}` this way (Fusion keeps what is thrown as its kind, its line and its words: its class may keep nothing of its own, and its constructor may only hand a message on to the class above)");
        IOperation? message = null;
        // One of .NET's own that says nothing Fusion keeps, made of values: each is worked
        // out, as C# works it out before it throws, and the step stops.
        if (says < 0 && Kind(type) == CheckedKind && Said(made) != null)
            return string.Concat(creation.Arguments.Where(given => !given.Value.ConstantValue.HasValue).Select(given => $"(let {line} {Temp("thrown")} {Value(given.Value.Type)} {Expression(given.Value)}) ")) + $"(stop {line})";
        foreach (IArgumentOperation given in creation.Arguments)
        {
            if (given.Parameter?.Ordinal == says && given.ArgumentKind == ArgumentKind.Explicit) message = given.Value;
            else if (!given.Value.ConstantValue.HasValue) return Refuse(given, "what a thrown exception is made of, other than its message, worked out while the step runs");
        }
        int kind = Kind(type);
        // With nothing said it is its kind alone; one of .NET's own is a stop as any check's.
        if (kind == CheckedKind && (says < 0 || message == null)) return $"(stop {line})";
        // The .NET host says the class and the message; of the engine's own error, the message.
        string named = IsEngineError(type) ? "" : type.Name + ": ";
        string none = Text($"{named}Exception of type '{RuntimeName(type)}' was thrown.");
        // One of the script's own given no message says what .NET says of any such.
        if (says < 0) return $"(throw {line} {kind} {none})";
        if (message == null) return $"(throw {line} {kind})";
        if (message.ConstantValue.HasValue)
            return $"(throw {line} {kind} {(message.ConstantValue.Value is string written ? Text(named + written) : none)})";
        string said = Temp("said");
        string words = named == "" ? $"(local {said})" : $"(call frost.text.concat {Text(named)} (local {said}))";
        return $"(throw {line} {kind} (seq str ((let {line} {said} str {Expression(message)})) (if str (isnull (local {said})) {none} {words})))";
    }

    // `x ?? throw ...`, `ok ? x : throw ...`: a `throw` where a value is wanted.
    string? Threw(IOperation op)
    {
        IThrowOperation? inner = op as IThrowOperation ?? (op as IConversionOperation)?.Operand as IThrowOperation;
        if (inner == null) return null;
        if (op.Type == null || Value(op.Type) is not string kind) return Refuse(op, "`throw` where a value of this type is wanted");
        return $"(seq {kind} ({Throw(inner)}) {Zero(op.Type)})";
    }

    // A `try` with a `finally` (or a `using`) being written: the name of the `try` an exit
    // leaves, where it says how it left (1 `return`, 2 `break`, 3 `continue`) and what it
    // returns, how many loops were open when it began, and the ways out met so far.
    sealed class Frame
    {
        public string Try = "", Exit = "";
        public string? Returned;
        public int Loops;
        public readonly SortedSet<int> Exits = new SortedSet<int>();
    }
    readonly List<Frame> frames = new List<Frame>();
    // The `try`s whose `catch` is being written, the innermost last: what `throw;` throws again.
    readonly Stack<string> catching = new Stack<string>();

    // A `return`, `break` or `continue` that leaves a `try` with a `finally`: written here.
    bool Leaving(IOperation op)
    {
        if (frames.Count == 0) return false;
        switch (op)
        {
            case IReturnOperation returned:
                Returning(returned.ReturnedValue == null ? null : Expression(returned.ReturnedValue));
                return true;
            case IBranchOperation { BranchKind: BranchKind.Break } when loops > 0 && loops == frames[^1].Loops:
                Out(2);
                return true;
            case IBranchOperation { BranchKind: BranchKind.Continue } when loops > 0 && loops == frames[^1].Loops:
                Out(3);
                return true;
            default:
                return false;
        }
    }

    void Returning(string? value)
    {
        if (frames.Count == 0)
        {
            Line(value == null ? (giving == null ? $"(return {line})" : $"(return {line} {Given(null)})") : $"(return {line} {(giving == null ? value : Given(value))})");
            return;
        }
        if (value != null) Line($"(set {line} (local {frames[^1].Returned}) {value})");
        Out(1);
    }

    void Out(int how)
    {
        Frame frame = frames[^1];
        frame.Exits.Add(how);
        Line($"(set {line} (local {frame.Exit}) (i32 {how}))");
        Line($"(leave {line} {frame.Try})");
    }

    string Again(string caught) => $"(if {line} (bin ne i32 (local {caught}) (i32 0)) ((rethrow {line} {caught})) ())";

    // `body`, what catches its stops, and `last`, which runs whichever way it ends.
    void Guarded(Action body, ImmutableArray<ICatchClauseOperation> catches, Action? last)
    {
        string caught = Temp("caught");
        Frame? frame = null;
        if (last != null)
        {
            frame = new Frame { Try = caught, Exit = Temp("exit"), Loops = loops };
            Line($"(let {line} {frame.Exit} i32 (i32 0))");
            if (writing is { ReturnsVoid: false } method && Value(method.ReturnType) is string kind)
            {
                frame.Returned = Temp("returned");
                Line($"(let {line} {frame.Returned} {kind} {Zero(method.ReturnType)})");
            }
            frames.Add(frame);
        }
        Line($"(try {line} {caught}");
        depth++;
        body();
        depth--;
        Line(")");
        if (catches.Length == 0) Finally(frame!, last!, caught);
        else if (frame == null) Clauses(catches, 0, caught);
        else
        {
            // The clauses run under the `finally` too: what one of them throws comes to it.
            string handled = Temp("caught");
            frame.Try = handled;
            Line($"(try {line} {handled}");
            depth++;
            Clauses(catches, 0, caught);
            depth--;
            Line(")");
            Finally(frame, last!, handled);
        }
    }

    void Finally(Frame frame, Action last, string caught)
    {
        frames.Remove(frame);
        last();
        Line(Again(caught));
        foreach (int how in frame.Exits)
        {
            Line($"(if {line} (bin eq i32 (local {frame.Exit}) (i32 {how}))");
            Line(" (");
            depth++;
            if (how == 1) Returning(frame.Returned == null ? null : $"(local {frame.Returned})");
            else if (frames.Count > 0 && loops == frames[^1].Loops) Out(how);
            else Line(how == 2 ? $"(break {line})" : $"(continue {line})");
            depth--;
            Line(" )");
            Line(" ())");
        }
    }

    // Each clause in turn: the first whose class the kind is of runs; with none, it is thrown again.
    void Clauses(ImmutableArray<ICatchClauseOperation> catches, int at, string caught)
    {
        if (at == catches.Length)
        {
            Line(Again(caught));
            return;
        }
        ICatchClauseOperation clause = catches[at];
        var kinds = IsEngineError(clause.ExceptionType) ? new List<int> { RefusedKind }
            : Thrown().Where(one => Under(one, clause.ExceptionType)).Select(Kind).ToList();
        string matches = kinds.Count == 0 ? "(bool 0)" : kinds.Select(kind => $"(bin eq i32 (local {caught}) (i32 {kind}))").Aggregate((all, one) => $"(orelse {all} {one})");
        Line($"(if {line} {matches}");
        Line(" (");
        catching.Push(caught);
        Block(clause.Handler);
        catching.Pop();
        Line(" )");
        Line(" (");
        depth++;
        Clauses(catches, at + 1, caught);
        depth--;
        Line(" ))");
    }

    bool Try(ITryOperation tried)
    {
        foreach (ICatchClauseOperation clause in tried.Catches)
        {
            ITypeSymbol type = clause.ExceptionType;
            if (clause.Filter != null)
                Refuse(clause.Filter, "a `catch` with `when` (.NET asks it before the `finally`s between the throw and the `catch` have run)");
            else if (clause.Locals.Any(named => clause.Handler.Descendants().Any(inner => inner is ILocalReferenceOperation read && SymbolEqualityComparer.Default.Equals(read.Local, named))))
                Refuse(clause, "reading the exception a `catch` names (Fusion keeps what is thrown as its kind, its line and its words, not as an object)");
            else if (!IsEngineError(type) && !(Scripted(type) && IsException(type)))
                Refuse(clause, $"catching `{(type.SpecialType == SpecialType.System_Object ? "System.Exception" : type.ToDisplayString())}` (Fusion catches the script's own exception classes and the engine's `EngineError`; what .NET throws itself, as for an index past the end, no object or a division by zero, stops the step, and a `catch` that could take one of those is not one Fusion can keep)");
            else continue;
            return true;
        }
        Guarded(() => Statement(tried.Body), tried.Catches, tried.Finally == null ? null : () => Statement(tried.Finally));
        return true;
    }

    // `using (var x = ...) { ... }`, and `using var x = ...;` with what follows it in its block.
    bool Using(IOperation op, IOperation? resources, bool awaited, Action body)
    {
        if (awaited) { Refuse(op, "`await using`"); return true; }
        var held = new List<(string Name, ITypeSymbol Type, IOperation? First)>();
        if (resources is IVariableDeclarationGroupOperation group)
        {
            foreach (var declaration in group.Declarations)
                foreach (var declarator in declaration.Declarators)
                    held.Add((declarator.Symbol.Name, declarator.Symbol.Type, declarator.Initializer?.Value ?? declaration.Initializer?.Value));
        }
        else if (resources != null) held.Add((Temp("using"), resources.Type!, resources));
        foreach (var (_, type, _) in held)
            if (Disposes(type) == null)
            {
                Refuse(op, $"`using` of a `{type.ToDisplayString()}` (Fusion has it of the script's own classes and structs, whose `Dispose` is one method the script wrote)");
                return true;
            }
        Use(held, 0, body);
        return true;
    }

    // The `Dispose` a `using` of this type calls: the script's own, the same for every object of the type.
    IMethodSymbol? Disposes(ITypeSymbol type)
    {
        if (!(IsObject(type) || IsValue(type)) || Value(type) == null || Generic(type)) return null;
        INamedTypeSymbol? disposable = model.Compilation.GetTypeByMetadataName("System.IDisposable");
        if (disposable?.GetMembers("Dispose").FirstOrDefault() is not IMethodSymbol slot) return null;
        if (type.FindImplementationForInterfaceMember(slot) is not IMethodSymbol found || !Ours(found) || Overridable(found) || found.IsGenericMethod) return null;
        return found;
    }

    // The resources one inside the other: each is made, and let go of after those made after it.
    void Use(List<(string Name, ITypeSymbol Type, IOperation? First)> held, int at, Action body)
    {
        if (at == held.Count)
        {
            body();
            return;
        }
        var (name, type, first) = held[at];
        IMethodSymbol dispose = Disposes(type)!;
        Line($"(let {line} {name} {Value(type)} {(first == null ? Zero(type) : Expression(first))})");
        Guarded(() => Use(held, at + 1, body), ImmutableArray<ICatchClauseOperation>.Empty, () =>
        {
            current?.Calls.Add(dispose.OriginalDefinition);
            string call = $"(call {Function(dispose)} (local {name}))";
            if (IsObject(type)) Line($"(if {line} (isnull (local {name})) () ((do {line} {call})))");
            else if (!Changes(dispose)) Line($"(do {line} {call})");
            else
            {
                string after = Temp("call");
                Line($"(let {line} {after} {Outs(dispose)} {call})");
                Line($"(set {line} (local {name}) (field (local {after}) Self))");
            }
        });
    }

    // What follows a `using var x = ...;` in its block: the `using` holds it.
    IReadOnlyList<IOperation>? rest;

    // The statements of a block, in turn.
    void Following(IReadOnlyList<IOperation> statements)
    {
        for (int at = 0; at < statements.Count; at++)
        {
            bool held = statements[at] is IUsingDeclarationOperation;
            rest = held ? statements.Skip(at + 1).ToList() : null;
            Statement(statements[at]);
            if (held) break;
        }
    }
}
