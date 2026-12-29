// Fusion, functions inside methods and delegates: a local function, a lambda, and a
// method, a local function or a lambda given where a `Func`, an `Action` or any other
// delegate is wanted. See `Fusion.Walk.cs`.
//
// - **A function inside a method is lifted**: written as a function of its own, named
//   after the method it is in (`blows_ribbon.tip.1`, `game_load.lambda.2`: its place among
//   the functions inside that method), and given what it uses of the method around it.
//   A name it only reads is handed to it by value at each call, under the same name: the
//   method around it is not running meanwhile, so the value at the call is the value.
//   A delegate is handed, as it is made, the names nothing writes after they are declared.
// - **A name a function inside writes, or that a delegate may read later, is boxed**: it
//   lives in a closure object of the step's arena (`(class closure.METHOD.N ...)`), made
//   where its block begins (each turn of a loop has its own, as in C#; a `for`'s own name
//   has one for the whole loop, as in C#), and the method and
//   every function inside reach it there. The function is handed the closure objects.
// - **A delegate is a number and a target**: `(struct delegate.Func<i32,i32> (id i32)
//   (target delegate.target))`. The number says which function, counted from 1 for each
//   delegate type in the order the script gives them (0 is no delegate); the target is an
//   object with what the function is handed before what the call gives it (its closure
//   objects, its `this`), or none. **There are no indirect calls**: a call of a delegate
//   calls its type's chooser, `(fn invoke.Func<i32,i32> ...)`, which goes to each function
//   by its number, as a `virt.` chooser goes by a class's (`Fusion.Virtual.cs`).
// - A delegate holds an address of the arena, so the escape proof holds it as it holds an
//   object (`Holds`): it is never in what a script keeps, nor crosses an entry; and a
//   delegate in a static field is refused.
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Globalization;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    static bool Nested(IMethodSymbol? method) => method is { MethodKind: MethodKind.LocalFunction or MethodKind.AnonymousFunction };

    // A function inside a method, as the trees name it.
    static string Lifted(IMethodSymbol method)
    {
        IMethodSymbol top = method;
        while (Nested(top) && top.ContainingSymbol is IMethodSymbol above) top = above;
        SyntaxNode mine = Owned.Declared(method)[0].GetSyntax();
        SyntaxNode around = (Nested(top) ? null : Owned.Declared(top).FirstOrDefault()?.GetSyntax()) ?? mine.SyntaxTree.GetRoot();
        int at = around.DescendantNodes().Where(node => node is LocalFunctionStatementSyntax or AnonymousFunctionExpressionSyntax).ToList().IndexOf(mine) + 1;
        string outer = Nested(top) ? method.ContainingType.Name.ToLowerInvariant() : Function(top);
        return $"{outer}.{(method.MethodKind == MethodKind.LocalFunction ? method.Name.ToLowerInvariant() : "lambda")}.{at.ToString(CultureInfo.InvariantCulture)}";
    }

    // What is known of the functions inside the method being written, found before it is.
    sealed class Inside
    {
        // The names kept in closure objects, each with the local that holds its object.
        public readonly Dictionary<ISymbol, string> Boxed = new Dictionary<ISymbol, string>(SymbolEqualityComparer.Default);
        // Each closure object: where it is made (a block, or the function whose parameters it holds), its local, its names.
        public readonly List<(object Scope, string Local, string Class, List<ISymbol> Names)> Closures = new List<(object, string, string, List<ISymbol>)>();
        // What each function inside uses of the functions around it, and whether it uses `this`.
        public readonly Dictionary<IMethodSymbol, List<ISymbol>> Uses = new Dictionary<IMethodSymbol, List<ISymbol>>(SymbolEqualityComparer.Default);
        public readonly HashSet<IMethodSymbol> Selves = new HashSet<IMethodSymbol>(SymbolEqualityComparer.Default);
        public readonly HashSet<IMethodSymbol> Written = new HashSet<IMethodSymbol>(SymbolEqualityComparer.Default);
        public readonly Queue<IMethodSymbol> Waiting = new Queue<IMethodSymbol>();
    }
    Inside? inside;
    // The boxed names of the method being written: a loop's end that reads one is read each time round.
    [System.ThreadStatic] static HashSet<ISymbol>? boxedNow;

    static ISymbol? Named(IOperation op, out IMethodSymbol? owner)
    {
        ISymbol? name = op switch { ILocalReferenceOperation local => local.Local, IParameterReferenceOperation parameter => parameter.Parameter, _ => null };
        owner = name?.ContainingSymbol as IMethodSymbol;
        return name;
    }

    // The function an operation is in: the nearest one inside the method, or the method.
    static IMethodSymbol? Within(IOperation op)
    {
        for (IOperation? at = op.Parent; at != null; at = at.Parent)
        {
            if (at is ILocalFunctionOperation local) return local.Symbol;
            if (at is IAnonymousFunctionOperation lambda) return lambda.Symbol;
        }
        return null;
    }

    // Whether a use of a name writes it: it, or a field of the struct it holds, is given a
    // value, stepped, handed by `ref` or `out`, or changed by a method of its own.
    bool Writes(IOperation use)
    {
        IOperation top = use;
        while (top.Parent is IMemberReferenceOperation member && member.Instance == top && top.Type is { IsValueType: true }) top = member;
        return top.Parent switch
        {
            IAssignmentOperation assignment => assignment.Target == top,
            IIncrementOrDecrementOperation => true,
            IArgumentOperation { Parameter: { RefKind: RefKind.Ref or RefKind.Out } } => true,
            ITupleOperation tuple => tuple.Parent is IDeconstructionAssignmentOperation apart && apart.Target == tuple,
            IInvocationOperation call => call.Instance == top && Changes(call.TargetMethod),
            _ => false,
        };
    }

    // Before a method with functions inside it is written: what each uses, and what is boxed.
    void Look(IMethodSymbol method, IOperation root)
    {
        if (Nested(method)) return;
        queried.Clear();
        Queried(root);
        inside = null;
        boxedNow = null;
        var functions = root.Descendants().Select(op => op switch { ILocalFunctionOperation local => local.Symbol, IAnonymousFunctionOperation lambda => lambda.Symbol, _ => null })
            .OfType<IMethodSymbol>().Where(function => !InPlace(function)).ToList();
        if (functions.Count == 0) return;
        var found = inside = new Inside();
        foreach (IMethodSymbol function in functions) found.Uses[function] = new List<ISymbol>();
        var boxed = new List<ISymbol>();
        // The functions between the one that uses a name and the one that owns it all use it.
        void Used(IMethodSymbol? from, ISymbol name, IMethodSymbol? owner)
        {
            for (IMethodSymbol? at = from; at != null && Nested(at) && !SymbolEqualityComparer.Default.Equals(at, owner); at = at.ContainingSymbol as IMethodSymbol)
                if (found.Uses.TryGetValue(at, out var uses) && !uses.Contains(name, SymbolEqualityComparer.Default)) uses.Add(name);
        }
        var given = new HashSet<IMethodSymbol>(SymbolEqualityComparer.Default);
        // The names given a value anywhere but where they are declared.
        var written = new HashSet<ISymbol>(SymbolEqualityComparer.Default);
        var calls = new List<(IMethodSymbol From, IMethodSymbol To)>();
        foreach (IOperation op in root.Descendants())
        {
            IMethodSymbol? from = Around(Within(op));
            if (op is IAnonymousFunctionOperation lambda && !InPlace(lambda.Symbol)) given.Add(lambda.Symbol);
            if (op is IMethodReferenceOperation { Method: { MethodKind: MethodKind.LocalFunction } handed } && op.Parent is not IInvocationOperation) given.Add(handed.OriginalDefinition);
            IMethodSymbol? called = (op as IInvocationOperation)?.TargetMethod ?? (op as IMethodReferenceOperation)?.Method;
            if (from != null && called is { MethodKind: MethodKind.LocalFunction }) calls.Add((from, called.OriginalDefinition));
            if (Named(op, out _) is ISymbol any && Writes(op)) written.Add(any);
            if (from == null) continue;
            // `this`; not what braces after `new` fill (`new Bit { Kind = kind }`), which C# names
            // with an instance reference too.
            if (op is IInstanceReferenceOperation { ReferenceKind: InstanceReferenceKind.ContainingTypeInstance })
                for (IMethodSymbol? at = from; at != null && Nested(at); at = at.ContainingSymbol as IMethodSymbol) found.Selves.Add(at);
            if (op is IInstanceReferenceOperation { ReferenceKind: InstanceReferenceKind.ContainingTypeInstance, Type.IsValueType: true } && Writes(op)) Refuse(op, "a function inside a struct's method that changes the struct");
            if (Named(op, out IMethodSymbol? owner) is not ISymbol name || SymbolEqualityComparer.Default.Equals(Around(owner), from)) continue;
            Used(from, name, owner);
            if (Writes(op) && !boxed.Contains(name, SymbolEqualityComparer.Default)) boxed.Add(name);
        }
        // A function uses what the functions it calls use of the functions around it.
        for (bool more = true; more;)
        {
            more = false;
            foreach (var (from, to) in calls)
            {
                if (!found.Uses.TryGetValue(to, out var theirs)) continue;
                foreach (ISymbol name in theirs.ToList())
                {
                    int before = found.Uses[from].Count;
                    bool mine = false;
                    for (ISymbol? at = name.ContainingSymbol; at != null; at = at.ContainingSymbol) mine |= SymbolEqualityComparer.Default.Equals(at, from);
                    if (!mine) Used(from, name, name.ContainingSymbol as IMethodSymbol);
                    more |= found.Uses[from].Count != before;
                }
                if (found.Selves.Contains(to) && found.Selves.Add(from)) more = true;
            }
        }
        // What a delegate may read later is boxed when anything writes it after it is
        // declared: its function runs when the name may have changed. A name never
        // written again (a `foreach`'s, one given its value where it is declared) is the
        // same value whenever it is read, and is handed to the delegate as it is made.
        foreach (IMethodSymbol function in given)
            foreach (ISymbol name in found.Uses[function])
                if (written.Contains(name) && !boxed.Contains(name, SymbolEqualityComparer.Default)) boxed.Add(name);
        foreach (ISymbol name in boxed)
        {
            object? scope = name switch
            {
                IParameterSymbol { RefKind: RefKind.None } parameter when !InPlace(parameter.ContainingSymbol as IMethodSymbol) => parameter.ContainingSymbol,
                ILocalSymbol local => root.Descendants().OfType<IVariableDeclaratorOperation>().FirstOrDefault(d => SymbolEqualityComparer.Default.Equals(d.Symbol, local))
                    is { Parent: { Parent: IVariableDeclarationGroupOperation { Parent: IBlockOperation or IForLoopOperation } group } } ? group.Parent : null,
                _ => null,
            };
            ITypeSymbol type = name is ILocalSymbol held ? held.Type : ((IParameterSymbol)name).Type;
            if (scope == null || Value(type) == null || (name is ILocalSymbol { RefKind: not RefKind.None }))
            {
                Refuse(name.Locations[0], $"`{name.Name}` is written by a function inside `{method.Name}`, or read by a delegate made there, and is not a plain local or parameter of a type Fusion has (a `foreach`'s name, a `ref`, an `out` or a pattern's name cannot be kept in a closure object): it is not in Fusion, the part of C# that runs with no .NET under it");
                continue;
            }
            scope = Scope(scope);
            int at = found.Closures.FindIndex(one => one.Scope.Equals(scope));
            if (at < 0)
            {
                at = found.Closures.Count;
                string number = (at + 1).ToString(CultureInfo.InvariantCulture);
                found.Closures.Add((scope, "closure." + number, $"closure.{Function(method)}.{number}", new List<ISymbol>()));
            }
            found.Closures[at].Names.Add(name);
            found.Boxed[name] = found.Closures[at].Local;
        }
        foreach (var closure in found.Closures)
            shapes[closure.Class] = $"(class {closure.Class}{string.Concat(closure.Names.Select(name => $" ({name.Name} {Value(name is ILocalSymbol local ? local.Type : ((IParameterSymbol)name).Type)})"))})";
        boxedNow = new HashSet<ISymbol>(found.Boxed.Keys, SymbolEqualityComparer.Default);
    }

    // A boxed name, read or written: a field of its closure object.
    string? Boxed(IOperation op) => inside != null && Named(op, out _) is ISymbol name && inside.Boxed.TryGetValue(name, out string? closure) ? $"(field (local {closure}) {name.Name})" : null;

    // A local as it is declared: a boxed one is given its value where it is.
    string Let(ILocalSymbol local, string type, string first) => inside != null && inside.Boxed.TryGetValue(local, out string? closure)
        ? $"(set {line} (field (local {closure}) {local.Name}) {first})" : $"(let {line} {local.Name} {type} {first})";

    // The closure objects made where `scope` begins: a block, or a function, whose boxed
    // parameters are put into theirs.
    void Opened(object scope)
    {
        if (inside == null) return;
        // Made on the line the block or the function begins on: that line is the stop's if the arena is full.
        int outer = line;
        Location? begins = scope is IOperation block ? block.Syntax.GetLocation() : (scope as ISymbol)?.Locations.FirstOrDefault();
        if (begins != null) line = On(begins);
        try { Open(scope); }
        finally { line = outer; }
    }

    // Where a closure object is made, as something two walks of one method agree on: a
    // block or a loop by where it is written, a function by its own name.
    static object Scope(object scope) => scope switch
    {
        IOperation op => (op.Syntax.SyntaxTree.FilePath, op.Syntax.Span, op.Syntax.RawKind),
        ISymbol symbol => (symbol.Locations.FirstOrDefault()?.SourceTree?.FilePath ?? "", symbol.Locations.FirstOrDefault()?.SourceSpan ?? default, -1),
        _ => scope,
    };

    void Open(object scope)
    {
        foreach (var closure in inside!.Closures)
        {
            if (!closure.Scope.Equals(Scope(scope))) continue;
            Line($"(let {line} {closure.Local} {closure.Class} (newobject {closure.Class}))");
            foreach (ISymbol name in closure.Names.Where(name => name is IParameterSymbol))
                Line($"(set {line} (field (local {closure.Local}) {name.Name}) (local {name.Name}))");
        }
    }

    // What a function inside a method is handed before its own parameters, as names and
    // types: the closure objects it reaches, `this`, and what it only reads, by value.
    List<(string Name, string Type)> HandedTo(IMethodSymbol function)
    {
        var all = new List<(string, string)>();
        if (inside == null || !inside.Uses.TryGetValue(function.OriginalDefinition, out var uses)) return all;
        foreach (var closure in inside.Closures)
            if (uses.Any(name => inside.Boxed.TryGetValue(name, out string? at) && at == closure.Local)) all.Add((closure.Local, closure.Class));
        if (inside.Selves.Contains(function.OriginalDefinition))
            all.Add(("this", Value(function.ContainingType) ?? RefuseAt(function.Locations[0], $"`{function.Name}` uses `this`, which is not a value Fusion has here")));
        foreach (ISymbol name in uses.Where(name => !inside.Boxed.ContainsKey(name)))
        {
            ITypeSymbol type = name is ILocalSymbol local ? local.Type : ((IParameterSymbol)name).Type;
            all.Add((Stands(name), Value(type) ?? RefuseAt(function.Locations[0], $"a function inside a method that uses `{name.Name}`, a `{type.ToDisplayString()}` of the method around it (it is handed what it uses, and this is not a value Fusion hands on)")));
        }
        return all;
    }

    string RefuseAt(Location where, string what)
    {
        Refuse(where, what + ": it is not in Fusion, the part of C# that runs with no .NET under it");
        return "()";
    }

    // A function inside the method being written is to be written after it.
    void Lift(IMethodSymbol function)
    {
        function = function.OriginalDefinition;
        if (inside == null || !inside.Written.Add(function)) return;
        if (binding != null) RefuseAt(function.Locations[0], "a function inside a method of a generic (each copy of the method would need a copy of it)");
        inside.Waiting.Enqueue(function);
    }

    // After a method: the functions inside it, each as a function of its own, and those inside them.
    void Lifts()
    {
        while (inside != null && inside.Waiting.Count > 0)
        {
            IMethodSymbol function = inside.Waiting.Dequeue();
            SyntaxNode syntax = Owned.Declared(function)[0].GetSyntax();
            var kept = inside;
            Body(function, syntax, syntax.GetLocation());
            (inside, boxedNow) = (kept, new HashSet<ISymbol>(kept.Boxed.Keys, SymbolEqualityComparer.Default));
        }
        (inside, boxedNow) = (null, null);
    }

    // ---- Delegates.

    static bool IsDelegate(ITypeSymbol? type) => Bind(type) is INamedTypeSymbol { TypeKind: TypeKind.Delegate };

    readonly HashSet<ITypeSymbol> asked = new HashSet<ITypeSymbol>(SymbolEqualityComparer.Default);

    // The trees' type of a delegate whose function takes and gives values; none for any other.
    string? Delegate(ITypeSymbol? type)
    {
        if (Bind(type) is not INamedTypeSymbol { TypeKind: TypeKind.Delegate, DelegateInvokeMethod: IMethodSymbol invoke } named || !asked.Add(named)) return null;
        try
        {
            if (invoke.ReturnsByRef || invoke.ReturnsByRefReadonly || (!invoke.ReturnsVoid && Value(invoke.ReturnType) == null)) return null;
            if (invoke.Parameters.Any(parameter => parameter.RefKind != RefKind.None || Value(parameter.Type) == null)) return null;
            string name = "delegate." + named.Name + (named.TypeArguments.Length == 0 ? "" : "<" + string.Join(",", named.TypeArguments.Select(one => Value(one))) + ">");
            shapes["delegate.target"] = "(class delegate.target)";
            shapes[name] = $"(struct {name} (id i32) (target delegate.target))";
            return name;
        }
        finally { asked.Remove(named); }
    }

    static string NoDelegate(string kind) => $"(new {kind} (id (i32 0)) (target (null delegate.target)))";

    // One function a delegate type may stand for: its name, what it is handed from the
    // target before the call's own values, and the methods whose trees make such a delegate.
    sealed class Target
    {
        public string Function = "";
        // Whether what it is handed comes after the call's own values (a function inside a method) or before (a method's object).
        public bool Last;
        public List<(string Name, string Type)> Handed = new List<(string, string)>();
        public readonly List<Verdict> Makers = new List<Verdict>();
    }
    // By delegate type, in the order met: the type's parameters and return, and its functions (the number of one is its place, from 1).
    readonly Dictionary<string, (List<string> Takes, string? Gives, List<Target> Targets)> delegates = new Dictionary<string, (List<string>, string?, List<Target>)>();
    readonly List<string> invoked = new List<string>();

    (List<string> Takes, string? Gives, List<Target> Targets) Known(string kind, IMethodSymbol invoke)
    {
        if (!delegates.TryGetValue(kind, out var known))
            delegates[kind] = known = (invoke.Parameters.Select(parameter => Value(parameter.Type)!).ToList(), invoke.ReturnsVoid ? null : Value(invoke.ReturnType), new List<Target>());
        return known;
    }

    // A delegate of `kind` that stands for `function`, handed `values` (by the names of what it is handed).
    string Make(string kind, IMethodSymbol invoke, string function, List<(string Name, string Type)> handed, List<string> values, bool last = true)
    {
        var targets = Known(kind, invoke).Targets;
        int at = targets.FindIndex(one => one.Function == function);
        if (at < 0)
        {
            at = targets.Count;
            targets.Add(new Target { Function = function, Handed = handed, Last = last });
        }
        if (current != null && !targets[at].Makers.Contains(current)) targets[at].Makers.Add(current);
        string id = $"(id (i32 {(at + 1).ToString(CultureInfo.InvariantCulture)}))";
        if (handed.Count == 0) return $"(new {kind} {id} (target (null delegate.target)))";
        string held = Temp("env"), env = "env." + function;
        // What it is handed has a type Fusion has, or the method that makes it is refused
        // already (a function in a method of a class Fusion has not, which holds `this`):
        // such a class is not written, where it would be one no reader of the trees takes.
        if (handed.All(one => one.Type is not (null or "" or "()"))) shapes[env] = $"(class {env}{string.Concat(handed.Select(one => $" ({one.Name} {one.Type})"))})";
        var parts = new List<string> { $"(let {line} {held} {env} (newobject {env}))" };
        for (int each = 0; each < handed.Count; each++) parts.Add($"(set {line} (field (local {held}) {handed[each].Name}) {values[each]})");
        return $"(seq {kind} ({string.Join(" ", parts)}) (new {kind} {id} (target (seq delegate.target () (local {held})))))";
    }

    static bool SameTypes(IMethodSymbol function, IMethodSymbol invoke) => function.Parameters.Length == invoke.Parameters.Length
        && function.Parameters.Zip(invoke.Parameters, (a, b) => a.RefKind == RefKind.None && SymbolEqualityComparer.Default.Equals(Bind(a.Type), Bind(b.Type))).All(same => same)
        && function.ReturnsVoid == invoke.ReturnsVoid && (function.ReturnsVoid || SymbolEqualityComparer.Default.Equals(Bind(function.ReturnType), Bind(invoke.ReturnType)));

    // Expressions of delegates and of functions inside methods; none for anything else.
    string? Delegated(IOperation op)
    {
        switch (op)
        {
            case IDelegateCreationOperation made when made.Type is INamedTypeSymbol { DelegateInvokeMethod: IMethodSymbol invoke }:
                if (Delegate(made.Type) is not string kind) return Refuse(op, $"a delegate of type `{made.Type.ToDisplayString()}` (its function takes or gives what is not a value)");
                switch (made.Target)
                {
                    case IAnonymousFunctionOperation lambda:
                        if (inside == null) return Refuse(op, "a lambda outside a method");
                        Lift(lambda.Symbol);
                        var handed = HandedTo(lambda.Symbol);
                        return Make(kind, invoke, Lifted(lambda.Symbol), handed, handed.Select(one => $"(local {one.Name})").ToList());
                    case IMethodReferenceOperation { Method: { MethodKind: MethodKind.LocalFunction } local }:
                        if (!SameTypes(local, invoke)) return Refuse(op, "a function given as a delegate of other types than its own");
                        var carried = HandedTo(local);
                        return Make(kind, invoke, Lifted(local.OriginalDefinition), carried, carried.Select(one => $"(local {one.Name})").ToList());
                    case IMethodReferenceOperation { Method: var method, Instance: var on } when Ours(method) && !IsEngine(method):
                        if (method.IsGenericMethod || Generic(method.ContainingType) || !SameTypes(method, invoke)) return Refuse(op, "a method with type parameters, or of other types than the delegate's, given as a delegate");
                        if (method.IsStatic)
                        {
                            current?.Calls.Add(method.OriginalDefinition);
                            return Make(kind, invoke, Function(method), new List<(string, string)>(), new List<string>());
                        }
                        if (on == null || !IsObject(on.Type) || Overridable(method) || Arena(on.Type) is not string self)
                            return Refuse(op, "a method of a struct, or one chosen while the step runs (`virtual`, `abstract`, `override`, an interface's), given as a delegate");
                        current?.Calls.Add(method.OriginalDefinition);
                        return Make(kind, invoke, Function(method), new List<(string, string)> { ("this", self) }, new List<string> { on is IInstanceReferenceOperation ? "(local this)" : $"(nonnull {Expression(on)})" }, false);
                    default:
                        return Refuse(op, "this as a delegate (Fusion has a lambda, a function inside the method and a method of the script's own)");
                }
            // A call of a delegate: it, then what it is given, and only then is it found to be none.
            case IInvocationOperation { TargetMethod: { MethodKind: MethodKind.DelegateInvoke } invoke, Instance: IOperation called } call:
                if (Delegate(called.Type) is not string of) return Refuse(op, $"calling a delegate of type `{called.Type?.ToDisplayString()}` (its function takes or gives what is not a value)");
                if (call.Arguments.Any(argument => argument.Parameter == null || argument.Parameter.IsParams) || call.Arguments.Select((argument, at) => argument.Parameter!.Ordinal == at).Any(same => !same))
                    return Refuse(op, "this way of calling a delegate");
                Known(of, invoke);
                if (!invoked.Contains(of)) invoked.Add(of);
                string held = Temp("called");
                var first = new List<string> { $"(let {line} {held} {of} {Expression(called)})" };
                var given = new List<string>();
                foreach (IArgumentOperation argument in call.Arguments)
                {
                    string aside = Temp("given");
                    first.Add($"(let {line} {aside} {Value(argument.Parameter!.Type)} {Converted(argument.Value, argument.Parameter.Type)})");
                    given.Add($" (local {aside})");
                }
                first.Add($"(if {line} (bin eq i32 (field (local {held}) id) (i32 0)) ((stop {line})) ())");
                return $"(seq {(invoke.ReturnsVoid ? "()" : Value(invoke.ReturnType))} ({string.Join(" ", first)}) (call invoke.{of.Substring("delegate.".Length)} (local {held}){string.Concat(given)}))";
            // No delegate, and whether one is none.
            case IConversionOperation none when IsDelegate(none.Type) && Absent(none.Operand) && Delegate(none.Type) is string absent:
                return NoDelegate(absent);
            case IDefaultValueOperation zero when IsDelegate(zero.Type) && Delegate(zero.Type) is string zeroed:
                return NoDelegate(zeroed);
            case IAnonymousFunctionOperation or ILocalFunctionOperation:
                return Refuse(op, "a lambda that is not given where a delegate is wanted");
            default:
                return null;
        }
    }

    // `made == null` and `made != null` of a delegate; two delegates compared are refused.
    string? NoneDelegate(IOperation op)
    {
        static IOperation Bare(IOperation op) => op is IConversionOperation { OperatorMethod: null, IsImplicit: true } conversion ? Bare(conversion.Operand) : op;
        if (op is not IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals } test) return null;
        IOperation left = Bare(test.LeftOperand), right = Bare(test.RightOperand);
        if (!IsDelegate(left.Type) && !IsDelegate(right.Type)) return null;
        IOperation? one = Absent(right) ? left : Absent(left) ? right : null;
        if (one == null || Delegate(one.Type) == null) return Refuse(op, "comparing two delegates (which function one stands for is not a number Fusion gives out)");
        string none = $"(bin eq i32 (field {Expression(one)} id) (i32 0))";
        return test.OperatorKind == BinaryOperatorKind.Equals ? none : $"(not bool {none})";
    }

    // A delegate in a static field: what it stands for was made in a step, and the field is there after it.
    string? KeptDelegate(IOperation op) => op is IFieldReferenceOperation { Field: { IsStatic: true } field } && HoldsDelegate(field.Type, 0)
        ? Refuse(op, $"the static field `{field.Name}`, which holds a delegate (what a delegate stands for is made in a step, in its arena, and a static field is there after the step)") : null;

    bool HoldsDelegate(ITypeSymbol? type, int depth) => type != null && depth < 6 && (IsDelegate(type)
        || (ElementOf(type) is ITypeSymbol of && HoldsDelegate(of, depth + 1))
        || ((IsValue(type) || IsObject(type) || Bind(type) is INamedTypeSymbol { IsTupleType: true } || Nullable(type)) && (IsObject(type) ? ObjectFields(type!).Select(field => field.Type) : Parts(type!).Select(part => part.Type)).Any(part => HoldsDelegate(part, depth + 1))));

    // Each delegate type that is called: its chooser, which goes to the function of the
    // delegate's number. A function whose every maker was left out is left out too: no
    // delegate of its number is ever made.
    void Delegates()
    {
        foreach (string kind in invoked)
        {
            var (takes, gives, targets) = delegates[kind];
            line = 0;
            Line($"(fn invoke.{kind.Substring("delegate.".Length)} (params (value called {kind}){string.Concat(takes.Select((type, at) => $" (value given.{at} {type})"))}) (returns{(gives == null ? "" : " " + gives)})");
            depth++;
            Line("(let 0 id.0 i32 (field (local called) id))");
            var made = targets.Select((target, at) => (target, Id: at + 1)).Where(one => one.target.Makers.Any(maker => maker.Compiled)).ToList();
            for (int at = 0; at < made.Count; at++)
            {
                Target target = made[at].target;
                string env = $"(seq env.{target.Function} () (field (local called) target))";
                // A function inside a method takes what it is handed after its own parameters; a method, its object before.
                string handed = string.Concat(target.Handed.Select(one => $" (field {env} {one.Name})")), own = string.Concat(takes.Select((_, each) => $" (local given.{each})"));
                string ran = $"(call {target.Function}{(target.Last ? own + handed : handed + own)})";
                string done = gives == null ? $"(do 0 {ran}) (return 0)" : $"(return 0 {ran})";
                Line(at == made.Count - 1 ? done : $"(if 0 (bin eq i32 (local id.0) (i32 {made[at].Id})) ({done}) ())");
            }
            // With no function left it is never reached with a delegate: none was made.
            if (made.Count == 0) Line("(stop 0)");
            depth--;
            Line(")");
        }
    }
}
