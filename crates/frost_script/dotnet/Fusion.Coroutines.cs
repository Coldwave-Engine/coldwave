// Coroutines: a method that returns `IEnumerator` and has `yield` in it, run by the
// engine's `Coroutine` (`lib/Coroutine.cs`). Where one has got to is kept in the world on
// every route, so a coroutine is held to a shape both routes keep alike, and this file is
// the one reading of it they share:
//
// - **What is refused** in every script (CW108, `Coroutines` in `Scripts.Refusals.cs`):
//   `Refusals`.
// - **Its slots**: each parameter, then each local that is read after some `yield` before
//   it is written (`Plan`). A coroutine is kept as where it stands (0 not started, k at its
//   k-th `yield` in the source) and each slot: its value where it is read after that
//   `yield` before it is written ("live" there), else zero.
// - **Live**: worked out on Roslyn's own control-flow graph, a field of a struct apart, as
//   C#'s definite assignment counts them. Under .NET (`Fusion.Kept.cs`) only the live
//   slots are read from the compiler's iterator, and in Fusion a slot that is not live is
//   zeroed where the coroutine stops, so both routes write the same run.
// - **Where .NET keeps a local**: in a field `<name>5__N` of the compiler's iterator. A
//   Release build hoists only the locals read after a `yield` (the live ones above) and
//   gives one of them the field of another of the same type whose block has ended
//   (`Owner`, worked out as Roslyn hands its fields out); a Debug build gives each its own.
//   The generated code looks for the local's own field first, then its owner's.
//
// Checked against .NET 11's compiler, Release and Debug: `<>1__state` is the `yield`'s place
// in the source, 1, 2, 3, in both.
using System.Collections.Generic;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.FlowAnalysis;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    /// A coroutine's slots and where each is live.
    public sealed class Resumable
    {
        public IMethodSymbol Method = null!;
        public MethodDeclarationSyntax Syntax = null!;
        /// Each parameter, then each local kept across a `yield`, in the order declared.
        public readonly List<(ISymbol Symbol, string Name, ITypeSymbol Type, bool Parameter, string Owner)> Slots = new();
        /// For each place it can stand (0, then each `yield`), which slots are live there.
        public readonly List<bool[]> Live = new();
        /// The `yield return` statements, or a job's `await`s, in the order written.
        public readonly List<SyntaxNode> Yields = new();
        /// Whether it is a job (`async Job`, `lib/Job.cs`): its places are its `await`s.
        public bool Job;
    }

    /// What a coroutine is in the trees: the class above every coroutine's own.
    const string Routine = "coroutine";

    /// The engine's `Coroutine` (`lib/Coroutine.cs`), whose static fields a script keeps only
    /// when it has a coroutine.
    static bool IsCoroutines(ITypeSymbol? type) => type is INamedTypeSymbol { Name: "Coroutine", Arity: 0, ContainingNamespace: { Name: "Coldwave", ContainingNamespace.IsGlobalNamespace: true } };

    /// The number of the class of the script's `at`-th coroutine: after every class of the
    /// script's own (`Fusion.Virtual.cs`, `Classes`).
    int RoutineId(int at) => Classes().Count + 1 + at;

    /// The script's coroutines, then its jobs: numbered so, a job's class after every coroutine's.
    public static List<IMethodSymbol> Resumables(Compilation compilation) => CoroutineMethods(compilation).Concat(JobMethods(compilation)).ToList();

    /// The engine's `Job` (`lib/Job.cs`), what an `async` method of the script's returns.
    public static bool IsJob(ITypeSymbol? type) => type is INamedTypeSymbol { Name: "Job", Arity: 0, ContainingNamespace: { Name: "Coldwave", ContainingNamespace.IsGlobalNamespace: true } };

    /// The engine's `Awaits`, whose static fields a script keeps only when it has a job.
    public static bool IsAwaits(ITypeSymbol? type) => type is INamedTypeSymbol { Name: "Awaits", Arity: 0, ContainingNamespace: { Name: "Coldwave", ContainingNamespace.IsGlobalNamespace: true } };

    /// Whether a method is a job: `async` and gives back the engine's `Job`.
    public static bool IsJobMethod(IMethodSymbol? method) => method is { IsAsync: true } && IsJob(method.ReturnType);

    /// Whether a method is kept where it stopped: a coroutine or a job.
    public static bool IsResumable(IMethodSymbol? method) => IsCoroutine(method) || IsJobMethod(method);

    /// A frame as the trees have it: a coroutine's `IEnumerator`, or a job's state machine.
    public static bool IsFrame(ITypeSymbol? type) => IsRoutine(type)
        || type is INamedTypeSymbol { Name: "IAsyncStateMachine", ContainingNamespace: { Name: "CompilerServices", ContainingNamespace: { Name: "Runtime", ContainingNamespace: { Name: "System", ContainingNamespace.IsGlobalNamespace: true } } } };

    /// The script's jobs, as numbered: by file, then where each is in its file.
    public static List<IMethodSymbol> JobMethods(Compilation compilation)
    {
        var all = new List<IMethodSymbol>();
        foreach (SyntaxTree tree in compilation.SyntaxTrees)
        {
            SemanticModel at = compilation.GetSemanticModel(tree);
            foreach (MethodDeclarationSyntax method in tree.GetRoot().DescendantNodes().OfType<MethodDeclarationSyntax>())
                if (at.GetDeclaredSymbol(method) is IMethodSymbol symbol && IsJobMethod(symbol) && !all.Contains(symbol, SymbolEqualityComparer.Default)) all.Add(symbol);
        }
        return all;
    }

    /// Whether a script gives a job an owner (`Job.For`), and so has `Awaits.Owners` run before each pass.
    public static bool HasOwners(Compilation compilation) => compilation.SyntaxTrees.Any(tree =>
        tree.GetRoot().DescendantNodes().OfType<InvocationExpressionSyntax>().Any(call => call.Expression is MemberAccessExpressionSyntax { Name.Identifier.Text: "For" }
            // Before the generator has written the columns, a call given one has only candidates.
            && compilation.GetSemanticModel(tree).GetSymbolInfo(call) is var info && (info.Symbol ?? info.CandidateSymbols.FirstOrDefault()) is IMethodSymbol { Name: "For" } method && IsJob(method.ContainingType)));

    /// Whether a script has a job, and so runs and keeps `Awaits`.
    public static bool HasJobs(Compilation compilation) => JobMethods(compilation).Count > 0;

    // The `await`s of a method, not those of a function inside it.
    static IEnumerable<AwaitExpressionSyntax> OwnAwaits(SyntaxNode owner) => owner.DescendantNodes(node => node == owner || !Inner(node)).OfType<AwaitExpressionSyntax>();

    // The coroutine whose body is being written, if one is.
    Resumable? resuming;

    // What the trees say of a coroutine before its function (`fusion/resume.rs`): its class's
    // number, its slots, and which are live at each `yield`.
    string Declaration(Resumable plan)
    {
        int at = Resumables(model.Compilation).FindIndex(m => SymbolEqualityComparer.Default.Equals(m, plan.Method));
        var locals = plan.Slots.Where(s => !s.Parameter).Select(s => s.Name);
        string live = string.Concat(plan.Live.Skip(1).Select((on, k) => $" (live {k + 1}{string.Concat(on.Select((yes, slot) => yes ? " " + slot : ""))})"));
        return $"(coroutine {Function(plan.Method)} {RoutineId(at)} (params{string.Concat(plan.Method.Parameters.Select(p => " " + p.Name))}) (locals{string.Concat(locals.Select(l => " " + l))}){live})";
    }

    // What a `yield return` waits for, as `Coroutine` counts it (`Wait.Asking`): a whole
    // number of steps, at least 1, or the seconds below 0. `null` is the next step.
    string Waiting(IOperation? value)
    {
        while (value is IConversionOperation { IsImplicit: true } turned) value = turned.Operand;
        const string one = "(f32 0x3f800000)";
        if (value == null || value.ConstantValue is { HasValue: true, Value: null }) return one;
        if (value is IInvocationOperation { TargetMethod.Name: "Steps" or "Seconds" } wait && wait.Arguments.Length == 1)
        {
            string given = Temp("waits");
            if (wait.TargetMethod.Name == "Steps")
            {
                Line($"(let {line} {given} i32 {Expression(wait.Arguments[0].Value)})");
                return $"(if f32 (bin lt i32 (local {given}) (i32 1)) {one} (conv i32 f32 (local {given})))";
            }
            Line($"(let {line} {given} f32 {Expression(wait.Arguments[0].Value)})");
            return $"(if f32 (bin gt f32 (local {given}) (f32 0x00000000)) (neg f32 (local {given})) {one})";
        }
        return Refuse(value, "waiting for anything but `null`, `Wait.Steps(n)` or `Wait.Seconds(s)` in a coroutine");
    }

    // A parameter of a method as a call hands it on: `(value dt f32)` as `(local dt)`.
    static string Handing(string parameter)
    {
        string[] words = parameter.Trim('(', ')').Split(' ');
        return words[0] switch { "state" => $"(ref {words[1]})", "columns" => $"(cols {words[1]})", _ => $"(local {words[1]})" };
    }

    /// `System.Collections.IEnumerator`.
    public static bool IsRoutine(ITypeSymbol? type) => type?.SpecialType == SpecialType.System_Collections_IEnumerator;

    /// Whether a method is a coroutine: it gives back the plain `IEnumerator` and has a `yield` of its own.
    public static bool IsCoroutine(IMethodSymbol? method) => method != null && IsRoutine(method.ReturnType)
        && Owned.Declared(method).Any(at => OwnYields(at.GetSyntax()).Any());

    // The `yield` statements of a method, a local function or a lambda, not those of one inside it.
    static IEnumerable<YieldStatementSyntax> OwnYields(SyntaxNode owner) => owner.DescendantNodes(node => node == owner || !Inner(node)).OfType<YieldStatementSyntax>();
    static bool Inner(SyntaxNode node) => node is LocalFunctionStatementSyntax or AnonymousFunctionExpressionSyntax;

    /// The script's coroutines, as numbered: by file, then where each is in its file.
    public static List<IMethodSymbol> CoroutineMethods(Compilation compilation)
    {
        var all = new List<IMethodSymbol>();
        foreach (SyntaxTree tree in compilation.SyntaxTrees)
        {
            SemanticModel at = compilation.GetSemanticModel(tree);
            foreach (MethodDeclarationSyntax method in tree.GetRoot().DescendantNodes().OfType<MethodDeclarationSyntax>())
                if (at.GetDeclaredSymbol(method) is IMethodSymbol symbol && IsCoroutine(symbol) && !all.Contains(symbol, SymbolEqualityComparer.Default)) all.Add(symbol);
        }
        return all;
    }

    /// Whether a script has a coroutine, and so runs and keeps `Coroutine`.
    public static bool HasCoroutines(Compilation compilation) => CoroutineMethods(compilation).Count > 0;

    /// What is wrong with a coroutine, on its line, with what to write instead: nothing for
    /// one the world can keep.
    public static List<(Location Where, string Wrong)> CoroutineRefusals(IMethodSymbol method, SyntaxNode syntax, SemanticModel model)
    {
        var wrong = new List<(Location, string)>();
        string name = method.Name;
        void Say(SyntaxNode at, string what) => wrong.Add((at.GetLocation(), what));
        bool job = IsJobMethod(method);
        string kind = job ? "job" : "coroutine";
        var yields = OwnYields(syntax).ToList();
        if (job)
        {
            SyntaxNode first = (SyntaxNode?)OwnAwaits(syntax).FirstOrDefault() ?? syntax;
            if (syntax is not MethodDeclarationSyntax || !method.IsStatic)
            {
                Say(first, $"`{name}` is a job that is {(syntax is MethodDeclarationSyntax ? "a method of an object" : "a function inside a method")}; a job is a `static async Job` method, handed what it needs: the world keeps where it has got to, and nothing of an object or a method around it");
                return wrong;
            }
            foreach (AwaitExpressionSyntax one in OwnAwaits(syntax))
            {
                SyntaxNode? holder = one.Ancestors().TakeWhile(node => node != syntax).FirstOrDefault(node => node is TryStatementSyntax or UsingStatementSyntax or LockStatementSyntax or CommonForEachStatementSyntax or FixedStatementSyntax);
                if (holder != null)
                    Say(one, $"an `await` inside {Holder(holder)} in the job `{name}`: what it holds (an enumerator, a `finally` still to run) is .NET's and no world keeps it. Go over a list with `for (int i = 0; i < list.Count; i++)`, and let go of what a `using` holds before the `await`");
                else if (one.Parent is not ExpressionStatementSyntax)
                    Say(one, $"`{one}` inside an expression in the job `{name}`: a job awaits as a statement of its own (`await Wait.Seconds(1);`, `await other;`), so nothing half worked out waits with it. Ask what you need after it (`other.Done`)");
                else if (!Awaitable(one.Expression, model))
                    Say(one, $"`{one}` in the job `{name}`: a job waits for the game's time and its other jobs, never .NET's: `await Wait.Steps(n)`, `await Wait.Seconds(s)` (written in the `await` itself), or `await` a `Job`, `Job.All(a, b)` or `Job.Any(a, b)`");
            }
        }
        if (syntax is not MethodDeclarationSyntax declared || !method.IsStatic)
        {
            if (job) return wrong;
            Say(yields[0], $"`{name}` is a coroutine that is {(syntax is MethodDeclarationSyntax ? "a method of an object" : "a function inside a method")}; a coroutine is a `static` method, handed what it needs: the world keeps where it has got to, and nothing of an object or a method around it");
            return wrong;
        }
        if (method.ContainingType.GetMembers(name).OfType<IMethodSymbol>().Count(IsResumable) > 1)
            Say(declared.Identifier.Parent!, $"two {kind}s named `{name}` in `{method.ContainingType.Name}`: the world tells them apart by their names. Give one another name");
        if (method.IsGenericMethod || method.ContainingType.IsGenericType)
        {
            Say(declared.Identifier.Parent!, $"`{name}` is a {kind} with type parameters, or in a class with them; write it for the types it is used with");
            return wrong;
        }
        foreach (YieldStatementSyntax one in job ? Enumerable.Empty<YieldStatementSyntax>() : yields)
        {
            SyntaxNode? holder = one.Ancestors().TakeWhile(node => node != syntax).FirstOrDefault(node => node is TryStatementSyntax or UsingStatementSyntax or LockStatementSyntax or CommonForEachStatementSyntax or FixedStatementSyntax);
            if (holder != null)
                Say(one, $"a `yield` inside {Holder(holder)} in the coroutine `{name}`: what it holds (an enumerator, a `finally` still to run) is .NET's and no world keeps it. Go over a list with `for (int i = 0; i < list.Count; i++)`, and let go of what a `using` holds before the `yield`");
            if (one.IsKind(SyntaxKind.YieldReturnStatement) && !Waits(one.Expression, model))
                Say(one, $"`yield return {one.Expression}` in the coroutine `{name}`: a coroutine waits for `null` (the next step), `Wait.Steps(n)` or `Wait.Seconds(s)`, written in the `yield return` itself. To wait for another coroutine: `int id = Coroutine.Start(Other()); while (Coroutine.Running(id)) yield return null;`");
        }
        var seen = new Dictionary<string, SyntaxToken>();
        foreach (SyntaxToken local in LocalsOf(declared))
        {
            if (method.Parameters.Any(p => p.Name == local.Text) || seen.ContainsKey(local.Text))
                wrong.Add((local.GetLocation(), $"a second local named `{local.Text}` in the {kind} `{name}`: .NET may keep two of one name in one place, so the world could not tell them apart. Give this one another name"));
            seen[local.Text] = local;
        }
        // A function inside it that uses its locals or parameters: .NET keeps those in an object of its own.
        var mine = new HashSet<ISymbol>(SymbolEqualityComparer.Default);
        foreach (var parameter in method.Parameters) mine.Add(parameter);
        foreach (SyntaxNode node in syntax.DescendantNodes())
            if (model.GetDeclaredSymbol(node) is ILocalSymbol local) mine.Add(local);
        foreach (SyntaxNode inner in syntax.DescendantNodes().Where(Inner))
        {
            var used = inner.DescendantNodes().OfType<IdentifierNameSyntax>().Select(n => model.GetSymbolInfo(n).Symbol).FirstOrDefault(s => s != null && mine.Contains(s));
            if (used != null)
                Say(inner, $"a function inside the {kind} `{name}` uses its `{used.Name}`: .NET then keeps `{used.Name}` in an object of its own, which no world keeps. Hand it what it needs as arguments");
        }
        if (wrong.Count > 0) return wrong;
        Resumable plan = Plan(method, declared, model);
        foreach (var slot in plan.Slots.Where(s => !s.Parameter))
        {
            ISymbol local = slot.Symbol;
            SyntaxNode at = Owned.Declared(local)[0].GetSyntax();
            if (at is not VariableDeclaratorSyntax { Parent: VariableDeclarationSyntax { Parent: LocalDeclarationStatementSyntax or ForStatementSyntax } })
                Say(at, $"`{local.Name}` is read after {(job ? "an `await`" : "a `yield`")} of the {kind} `{name}` and declared inside an expression or a `foreach`: declare it on a line of its own before (`{slot.Type.ToDisplayString()} {local.Name};`)");
            else if (slot.Type.IsRefLikeType || slot.Type.TypeKind is TypeKind.Delegate or TypeKind.Pointer or TypeKind.FunctionPointer)
                Say(at, $"`{local.Name}` is read after {(job ? "an `await`" : "a `yield`")} of the {kind} `{name}`, and is a `{slot.Type.ToDisplayString()}`, which no world keeps: keep the numbers it needs");
        }
        return wrong;
    }

    static string Holder(SyntaxNode node) => node switch
    {
        TryStatementSyntax => "a `try`",
        UsingStatementSyntax => "a `using`",
        LockStatementSyntax => "a `lock`",
        FixedStatementSyntax => "a `fixed`",
        _ => "a `foreach`",
    };

    // What a job may await: `Wait.Steps(n)` or `Wait.Seconds(s)` written there, or a `Job`.
    static bool Awaitable(ExpressionSyntax value, SemanticModel model) => WaitAsked(value, model) != null || IsJob(model.GetTypeInfo(value).Type);

    // `null`, `Wait.Steps(n)` or `Wait.Seconds(s)`.
    static bool Waits(ExpressionSyntax? value, SemanticModel model)
    {
        if (value == null) return false;
        if (model.GetConstantValue(value) is { HasValue: true, Value: null }) return true;
        return WaitAsked(value, model) != null;
    }

    /// `Wait.Steps` or `Wait.Seconds` called in a `yield return`, and what it is given.
    public static (string Kind, ExpressionSyntax Given)? WaitAsked(ExpressionSyntax value, SemanticModel model)
    {
        if (value is not InvocationExpressionSyntax { ArgumentList.Arguments.Count: 1 } call) return null;
        if (model.GetSymbolInfo(call).Symbol is not IMethodSymbol { Name: "Steps" or "Seconds", ContainingType: { Name: "Wait", ContainingNamespace.Name: "Coldwave" } } wait) return null;
        return (wait.Name, call.ArgumentList.Arguments[0].Expression);
    }

    // Every local a method declares, in the order written, functions inside it left out.
    static IEnumerable<SyntaxToken> LocalsOf(SyntaxNode syntax) => syntax.DescendantNodes(node => node == syntax || !Inner(node)).Select(node => node switch
    {
        VariableDeclaratorSyntax one => one.Identifier,
        SingleVariableDesignationSyntax one => one.Identifier,
        ForEachStatementSyntax one => one.Identifier,
        CatchDeclarationSyntax one => one.Identifier,
        _ => default,
    }).Where(token => token.RawKind != 0 && token.Text != "");

    /// The slots of a coroutine and where each is live.
    public static Resumable Plan(IMethodSymbol method, MethodDeclarationSyntax syntax, SemanticModel model)
    {
        var plan = new Resumable { Method = method, Syntax = syntax, Job = IsJobMethod(method) };
        if (plan.Job) plan.Yields.AddRange(OwnAwaits(syntax));
        else plan.Yields.AddRange(OwnYields(syntax).Where(y => y.IsKind(SyntaxKind.YieldReturnStatement)));
        var live = Liveness(syntax, model, plan.Yields);
        // Read after some `yield` before written: what a Release build hoists.
        var kept = new HashSet<ISymbol>(live.SelectMany(at => at), SymbolEqualityComparer.Default);
        var locals = LocalsOf(syntax).Select(token => model.GetDeclaredSymbol(token.Parent!)).OfType<ILocalSymbol>().Where(kept.Contains).ToList();
        var owners = Owners(syntax, model, kept);
        foreach (IParameterSymbol parameter in method.Parameters) plan.Slots.Add((parameter, parameter.Name, parameter.Type, true, parameter.Name));
        foreach (ILocalSymbol local in locals) plan.Slots.Add((local, local.Name, local.Type, false, owners.TryGetValue(local, out string? owner) ? owner : local.Name));
        // Not started, every parameter is read.
        plan.Live.Add(plan.Slots.Select(s => s.Parameter).ToArray());
        foreach (var at in live) plan.Live.Add(plan.Slots.Select(s => at.Contains(s.Symbol)).ToArray());
        return plan;
    }

    // A local or a parameter, or a field of a struct one, as a place definite assignment counts.
    readonly struct Spot
    {
        public readonly ISymbol Symbol;
        public readonly string Path;
        public Spot(ISymbol symbol, string path) => (Symbol, Path) = (symbol, path);
    }

    // What definite assignment counts of a variable of this type: its fields, of a struct
    // the script declares, each as far down as structs go; else the whole.
    static List<string> Leaves(ITypeSymbol type, string path = "", int depth = 0)
    {
        if (depth < 6 && type is INamedTypeSymbol { TypeKind: TypeKind.Struct, SpecialType: SpecialType.None } named && Owned.Sourced(named) && !named.IsRefLikeType)
        {
            var fields = named.GetMembers().OfType<IFieldSymbol>().Where(f => !f.IsStatic && !f.IsConst).ToList();
            if (fields.Count > 0) return fields.SelectMany(f => Leaves(f.Type, path + "." + f.Name, depth + 1)).ToList();
        }
        return new List<string> { path };
    }

    // The place an operation is when it is a variable or a field of a struct variable.
    static Spot? Spotted(IOperation? op) => op switch
    {
        ILocalReferenceOperation local => new Spot(local.Local, ""),
        IParameterReferenceOperation parameter => new Spot(parameter.Parameter, ""),
        IFieldReferenceOperation { Field.IsStatic: false, Instance: IOperation on } field when on.Type is { IsValueType: true } && Spotted(on) is Spot whole => new Spot(whole.Symbol, whole.Path + "." + field.Field.Name),
        _ => null,
    };

    // A use of a place, a write of one, or a coroutine stopping at a `yield`, in order.
    readonly struct Event
    {
        public readonly int Kind; // 0 use, 1 write, 2 a yield
        public readonly Spot At;
        public readonly int Yield;
        public Event(int kind, Spot at, int yield = 0) => (Kind, At, Yield) = (kind, at, yield);
    }

    static void Events(IOperation? op, List<Event> into, Dictionary<SyntaxNode, int> yields)
    {
        switch (op)
        {
            case null:
                return;
            case IReturnOperation { Kind: OperationKind.YieldReturn } given:
                Events(given.ReturnedValue, into, yields);
                into.Add(new Event(2, default, yields.TryGetValue(given.Syntax, out int k) ? k : 0));
                return;
            // A job's `await`: what it waits for is worked out, then the job may stop there.
            case IAwaitOperation awaited:
                Events(awaited.Operation, into, yields);
                into.Add(new Event(2, default, yields.TryGetValue(awaited.Syntax, out int a) ? a : 0));
                return;
            case ISimpleAssignmentOperation set when Spotted(set.Target) is Spot to:
                Events(set.Value, into, yields);
                into.Add(new Event(1, to));
                return;
            case ICompoundAssignmentOperation or ICoalesceAssignmentOperation or IIncrementOrDecrementOperation when Spotted(Stepped(op)) is Spot both:
                into.Add(new Event(0, both));
                foreach (IOperation child in op.ChildOperations) if (child != Stepped(op)) Events(child, into, yields);
                into.Add(new Event(1, both));
                return;
            case IDeconstructionAssignmentOperation apart:
                Events(apart.Value, into, yields);
                foreach (IOperation part in apart.Target.DescendantsAndSelf())
                    if (Spotted(part) is Spot written && part.Parent is not IFieldReferenceOperation) into.Add(new Event(1, written));
                return;
            case IArgumentOperation { Parameter.RefKind: RefKind.Out } given when Spotted(given.Value) is Spot outed:
                into.Add(new Event(1, outed));
                return;
            case IArgumentOperation { Parameter.RefKind: RefKind.Ref } given when Spotted(given.Value) is Spot handed:
                into.Add(new Event(0, handed));
                into.Add(new Event(1, handed));
                return;
            case ILocalReferenceOperation or IParameterReferenceOperation or IFieldReferenceOperation when Spotted(op) is Spot read:
                into.Add(new Event(0, read));
                return;
        }
        foreach (IOperation child in op.ChildOperations) Events(child, into, yields);
    }

    static IOperation? Stepped(IOperation op) => op switch
    {
        ICompoundAssignmentOperation compound => compound.Target,
        ICoalesceAssignmentOperation coalesce => coalesce.Target,
        IIncrementOrDecrementOperation step => step.Target,
        _ => null,
    };

    // For each `yield return` in order, the locals and parameters read after it before
    // they are written: backwards over the method's control-flow graph, each field of a
    // struct apart.
    static List<HashSet<ISymbol>> Liveness(MethodDeclarationSyntax syntax, SemanticModel model, List<SyntaxNode> written)
    {
        var yields = new Dictionary<SyntaxNode, int>();
        for (int i = 0; i < written.Count; i++) yields[written[i]] = i + 1;
        var found = written.Select(_ => new HashSet<ISymbol>(SymbolEqualityComparer.Default)).ToList();
        if (model.GetOperation(syntax) is not IMethodBodyOperation body) return found;
        ControlFlowGraph graph = ControlFlowGraph.Create(body);
        var blocks = graph.Blocks;
        // Each block's events: its operations, then what it branches on.
        var events = new List<Event>[blocks.Length];
        for (int b = 0; b < blocks.Length; b++)
        {
            events[b] = new List<Event>();
            foreach (IOperation op in blocks[b].Operations) Events(op, events[b], yields);
            Events(blocks[b].BranchValue, events[b], yields);
        }
        var next = Successors(graph);
        // What every place is, as definite assignment counts its parts.
        var leaves = new Dictionary<ISymbol, List<string>>(SymbolEqualityComparer.Default);
        List<string> Of(ISymbol symbol)
        {
            if (!leaves.TryGetValue(symbol, out var all))
                leaves[symbol] = all = Leaves(symbol is ILocalSymbol local ? local.Type : ((IParameterSymbol)symbol).Type);
            return all;
        }
        IEnumerable<(ISymbol, string)> Under(Spot at) => Of(at.Symbol).Where(leaf => at.Path == "" || leaf == at.Path || leaf.StartsWith(at.Path + ".")).Select(leaf => (at.Symbol, leaf));
        var liveIn = new HashSet<(ISymbol, string)>[blocks.Length];
        for (int b = 0; b < blocks.Length; b++) liveIn[b] = new HashSet<(ISymbol, string)>(new Leaf());
        HashSet<(ISymbol, string)> Out(int b)
        {
            var all = new HashSet<(ISymbol, string)>(new Leaf());
            foreach (int to in next[b]) all.UnionWith(liveIn[to]);
            return all;
        }
        bool changed = true;
        while (changed)
        {
            changed = false;
            for (int b = blocks.Length - 1; b >= 0; b--)
            {
                var now = Out(b);
                for (int e = events[b].Count - 1; e >= 0; e--)
                {
                    Event one = events[b][e];
                    if (one.Kind == 0) now.UnionWith(Under(one.At));
                    else if (one.Kind == 1) now.ExceptWith(Under(one.At));
                }
                if (!now.SetEquals(liveIn[b]))
                {
                    liveIn[b] = now;
                    changed = true;
                }
            }
        }
        for (int b = 0; b < blocks.Length; b++)
        {
            if (!blocks[b].IsReachable) continue;
            var now = Out(b);
            for (int e = events[b].Count - 1; e >= 0; e--)
            {
                Event one = events[b][e];
                if (one.Kind == 0) now.UnionWith(Under(one.At));
                else if (one.Kind == 1) now.ExceptWith(Under(one.At));
                else if (one.Yield > 0) found[one.Yield - 1].UnionWith(now.Select(leaf => leaf.Item1));
            }
        }
        return found;
    }

    sealed class Leaf : IEqualityComparer<(ISymbol, string)>
    {
        public bool Equals((ISymbol, string) a, (ISymbol, string) b) => SymbolEqualityComparer.Default.Equals(a.Item1, b.Item1) && a.Item2 == b.Item2;
        public int GetHashCode((ISymbol, string) a) => SymbolEqualityComparer.Default.GetHashCode(a.Item1) * 31 + a.Item2.GetHashCode();
    }

    // Where each block can go next: its branches; through a `finally` on the way out of a
    // `try`, and on to where the branch goes after it; and from inside a `try` to each of
    // its `catch`es, since anything in it can throw.
    static List<int>[] Successors(ControlFlowGraph graph)
    {
        var blocks = graph.Blocks;
        var next = blocks.Select(_ => new List<int>()).ToArray();
        var after = new Dictionary<ControlFlowRegion, List<int>>();
        foreach (BasicBlock block in blocks)
            foreach (ControlFlowBranch? branch in new[] { block.ConditionalSuccessor, block.FallThroughSuccessor })
            {
                if (branch == null) continue;
                if (branch.Destination != null) next[block.Ordinal].Add(branch.Destination.Ordinal);
                var finallies = branch.FinallyRegions;
                for (int f = 0; f < finallies.Length; f++)
                {
                    if (f == 0) next[block.Ordinal].Add(finallies[f].FirstBlockOrdinal);
                    if (!after.TryGetValue(finallies[f], out var then)) after[finallies[f]] = then = new List<int>();
                    if (f + 1 < finallies.Length) then.Add(finallies[f + 1].FirstBlockOrdinal);
                    else if (branch.Destination != null) then.Add(branch.Destination.Ordinal);
                }
            }
        foreach (var (region, then) in after)
            for (int b = region.FirstBlockOrdinal; b <= region.LastBlockOrdinal; b++)
                if (blocks[b].FallThroughSuccessor is { Semantics: ControlFlowBranchSemantics.StructuredExceptionHandling }) next[b].AddRange(then);
        foreach (BasicBlock block in blocks)
            for (ControlFlowRegion? region = block.EnclosingRegion; region != null; region = region.EnclosingRegion)
                if (region.Kind == ControlFlowRegionKind.Try && region.EnclosingRegion is { Kind: ControlFlowRegionKind.TryAndCatch } both)
                    foreach (ControlFlowRegion handler in both.NestedRegions.Where(r => r.Kind is ControlFlowRegionKind.Catch or ControlFlowRegionKind.FilterAndHandler))
                        next[block.Ordinal].Add(handler.FirstBlockOrdinal);
        return next;
    }

    // Which local's field a Release build keeps each kept local in: a block's kept locals
    // are handed fields as it begins, in the order declared, each the field of its type
    // given back last, else a new one named after it; and give them back as it ends.
    static Dictionary<ISymbol, string> Owners(MethodDeclarationSyntax syntax, SemanticModel model, HashSet<ISymbol> kept)
    {
        var owners = new Dictionary<ISymbol, string>(SymbolEqualityComparer.Default);
        var free = new Dictionary<ITypeSymbol, List<string>>(SymbolEqualityComparer.Default);
        List<ILocalSymbol> Here(IEnumerable<SyntaxNode> statements) => statements.OfType<LocalDeclarationStatementSyntax>()
            .SelectMany(d => d.Declaration.Variables).Select(v => model.GetDeclaredSymbol(v)).OfType<ILocalSymbol>().Where(kept.Contains).ToList();
        void Scope(List<ILocalSymbol> locals, IEnumerable<SyntaxNode> inside)
        {
            foreach (ILocalSymbol local in locals)
            {
                if (free.TryGetValue(local.Type, out var given) && given.Count > 0)
                {
                    owners[local] = given[given.Count - 1];
                    given.RemoveAt(given.Count - 1);
                }
                else owners[local] = local.Name;
            }
            foreach (SyntaxNode node in inside) Visit(node);
            foreach (ILocalSymbol local in locals)
            {
                if (!free.TryGetValue(local.Type, out var given)) free[local.Type] = given = new List<string>();
                given.Add(owners[local]);
            }
        }
        void Visit(SyntaxNode node)
        {
            switch (node)
            {
                case BlockSyntax block:
                    Scope(Here(block.Statements), block.Statements);
                    break;
                case ForStatementSyntax loop:
                    var counters = loop.Declaration?.Variables.Select(v => model.GetDeclaredSymbol(v)).OfType<ILocalSymbol>().Where(kept.Contains).ToList() ?? new List<ILocalSymbol>();
                    Scope(counters, new[] { loop.Statement });
                    break;
                case SwitchStatementSyntax choice:
                    var statements = choice.Sections.SelectMany(s => s.Statements).ToList();
                    Scope(Here(statements), statements);
                    break;
                case LocalFunctionStatementSyntax or AnonymousFunctionExpressionSyntax:
                    break;
                default:
                    foreach (SyntaxNode child in node.ChildNodes()) Visit(child);
                    break;
            }
        }
        if (syntax.Body != null) Visit(syntax.Body);
        return owners;
    }
}
