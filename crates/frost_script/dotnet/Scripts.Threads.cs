// What every C# script is refused of threads (CW111), beside `Scripts.Refusals.cs`: one
// analyzer, `Threads`, compiled into one library with the generator (`Generator.cs`).
using System.Collections.Concurrent;
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Diagnostics;
using Microsoft.CodeAnalysis.Operations;

/// A game is the same bits on any number of threads. The engine's `Parallel` (`lib/Parallel.cs`)
/// runs a loop's iterations on its threads, and that is the same only when no iteration can see
/// another: so the body of every `Parallel.For` and `Parallel.ForEach`, and every method of the
/// script it calls, may write only a local of its own, the element at the loop's own index (or
/// the `ref` item of `ForEach`), and what it made itself. Anything else it writes, any element it
/// reads at another index that could be one the loop writes, any engine call but `Maths`, and any
/// call it cannot see into is an error on its line (CW111), with what to write instead.
///
/// Every other way to put a game's code on threads is refused too, with the one to use: .NET's
/// `Task`, `async` and `await`, `Thread`, `ThreadPool`, `System.Threading.Tasks.Parallel` and
/// PLINQ. Within a step `Parallel.For` does what they would; across steps a job (`async Job`,
/// `lib/Job.cs`) or a coroutine does.
[DiagnosticAnalyzer(LanguageNames.CSharp)]
public sealed class Threads : DiagnosticAnalyzer
{
    static readonly DiagnosticDescriptor Shared = new DiagnosticDescriptor(
        "CW111", "Work on threads", "{0}", "Coldwave", DiagnosticSeverity.Error, isEnabledByDefault: true, customTags: SameEverywhere.Unheard);

    public override ImmutableArray<DiagnosticDescriptor> SupportedDiagnostics => ImmutableArray.Create(Shared);

    const string Plain = "keep the loop a plain `for`";
    const string Slots = "write each row's part to its own slot (`parts[i] = ...`) and add the slots after the loop in order, with a plain `for`";

    public override void Initialize(AnalysisContext context)
    {
        context.EnableConcurrentExecution();
        context.ConfigureGeneratedCodeAnalysis(GeneratedCodeAnalysisFlags.None);
        context.RegisterOperationAction(found =>
        {
            var call = (IInvocationOperation)found.Operation;
            IMethodSymbol method = call.TargetMethod;
            if (IsOurs(method)) new Loop(found, call).Check();
            else if (Elsewhere(method.ContainingType) is string instead)
                found.ReportDiagnostic(Diagnostic.Create(Shared, call.Syntax.GetLocation(), $"`{method.ContainingType.Name}.{method.Name}` {instead}"));
        }, OperationKind.Invocation);
        context.RegisterOperationAction(found =>
        {
            var made = (IObjectCreationOperation)found.Operation;
            if (Elsewhere(made.Type as INamedTypeSymbol) is string instead)
                found.ReportDiagnostic(Diagnostic.Create(Shared, made.Syntax.GetLocation(), $"`new {made.Type!.Name}` {instead}"));
        }, OperationKind.ObjectCreation);
        // `ConfigureAwait`: of .NET's tasks refused above; of anything else (a `Job` has none) said in the engine's words.
        context.RegisterSyntaxNodeAction(found =>
        {
            if (found.Node is InvocationExpressionSyntax { Expression: MemberAccessExpressionSyntax { Name.Identifier.Text: "ConfigureAwait" } } asked)
                found.ReportDiagnostic(Diagnostic.Create(Shared, asked.GetLocation(),
                    "`ConfigureAwait` chooses which of .NET's threads goes on after an `await`; a job goes on in the engine's pass, in the step, on the game's one thread, so there is nothing to choose. Write `await job;`"));
        }, SyntaxKind.InvocationExpression);
        context.RegisterSyntaxNodeAction(found =>
        {
            SyntaxToken mark = found.Node switch
            {
                MethodDeclarationSyntax m => m.Modifiers.FirstOrDefault(t => t.IsKind(SyntaxKind.AsyncKeyword)),
                LocalFunctionStatementSyntax f => f.Modifiers.FirstOrDefault(t => t.IsKind(SyntaxKind.AsyncKeyword)),
                AnonymousFunctionExpressionSyntax a => a.AsyncKeyword,
                _ => default,
            };
            if (!mark.IsKind(SyntaxKind.AsyncKeyword)) return;
            // A method that gives back the engine's `Job` is a job, run by the engine in the step (`lib/Job.cs`; CW108 holds the rest of it).
            if (found.Node is MethodDeclarationSyntax && found.SemanticModel.GetDeclaredSymbol(found.Node, found.CancellationToken) is IMethodSymbol job && Fusion.IsJobMethod(job)) return;
            string said = found.Node is MethodDeclarationSyntax { ReturnType: PredefinedTypeSyntax { Keyword.RawKind: (int)SyntaxKind.VoidKeyword } }
                ? "`async void` would go on when .NET's scheduler chooses, outside the world, and nothing could wait for it or stop it. Write `static async Job Open(...)`: the engine's job, run in the step, kept in the world"
                : "`async` and `await` would go on when .NET's scheduler chooses, outside the world, so a snapshot, a replay and another machine would each go another way. Within a step, run the work with `Parallel.For` (the engine's, the same bits on any number of threads); across steps, write a job, `static async Job Open() { await Wait.Seconds(2); ... }`, or a coroutine started with `Coroutine.Start(Open())`";
            found.ReportDiagnostic(Diagnostic.Create(Shared, mark.GetLocation(), said));
        }, SyntaxKind.MethodDeclaration, SyntaxKind.LocalFunctionStatement, SyntaxKind.ParenthesizedLambdaExpression, SyntaxKind.SimpleLambdaExpression, SyntaxKind.AnonymousMethodExpression);
    }

    /// The engine's `Parallel`.
    static bool IsOurs(IMethodSymbol method) =>
        method.ContainingType is { Name: "Parallel", ContainingNamespace: { Name: "Coldwave", ContainingNamespace.IsGlobalNamespace: true } } && method.Name is "For" or "ForEach";

    /// What is said of .NET's other ways onto threads, or null for a type that is none.
    static string? Elsewhere(INamedTypeSymbol? type)
    {
        if (type == null) return null;
        string space = type.ContainingNamespace?.ToDisplayString() ?? "";
        const string tasks = "would run on .NET's own threads, finishing in the order they choose, so the game would differ from run to run and machine to machine. Within a step, run the work with the engine's `Parallel.For(0, n, i => ...)`, whose iterations each write their own row and give the same bits on any number of threads; across steps, write a job (`static async Job Open() { await Wait.Seconds(2); ... }`) or a coroutine (`yield return Wait.Seconds(2)`)";
        return space switch
        {
            "System.Threading.Tasks" when type.Name is "Task" or "ValueTask" or "TaskFactory" or "TaskCompletionSource" => tasks,
            "System.Threading.Tasks" when type.Name == "Parallel" => "is .NET's `Parallel`, which cuts a loop as its scheduler chooses: use the engine's, the same call (`Coldwave.Parallel.For`), whose iterations each write their own row and give the same bits on any number of threads",
            "System.Threading" when type.Name is "Thread" or "ThreadPool" or "Timer" => tasks,
            "System.Linq" when type.Name == "ParallelEnumerable" => "(PLINQ) would run on .NET's own threads in the order they choose: write the loop with the engine's `Parallel.For`, each row into its own slot",
            _ => null,
        };
    }

    /// How a place a loop writes stands to the loop.
    enum Kind
    {
        /// A local of the body's own (or a parameter of a method it calls, given by value).
        Local,
        /// The loop's own row or slot.
        Own,
        /// Inside something the body made itself.
        Fresh,
        /// What other iterations can reach too.
        Shared,
    }

    /// One `Parallel.For` or `Parallel.ForEach`, and what its body (and what it calls) does.
    sealed class Loop
    {
        readonly OperationAnalysisContext found;
        readonly IInvocationOperation call;
        readonly Compilation compilation;
        IParameterSymbol? index;
        readonly Dictionary<ISymbol, Kind> given = new Dictionary<ISymbol, Kind>(SymbolEqualityComparer.Default);
        readonly HashSet<ILocalSymbol> fresh = new HashSet<ILocalSymbol>(SymbolEqualityComparer.Default);
        readonly HashSet<ISymbol> mine = new HashSet<ISymbol>(SymbolEqualityComparer.Default);
        // What the loop writes at its own index, by `Key`, and every read at another, to look at once all are found.
        readonly HashSet<string> written = new HashSet<string>();
        readonly List<(IOperation Read, string Key, string Name)> reads = new List<(IOperation, string, string)>();
        readonly HashSet<Location> said = new HashSet<Location>();
        readonly HashSet<string> seen = new HashSet<string>();
        // The call in the body that the method being looked at now was reached through, for where to say it;
        // how deep in methods of the script's that is, and what `this` stands for there.
        IOperation? through;
        int deep;
        Kind self;

        public Loop(OperationAnalysisContext found, IInvocationOperation call)
        {
            this.found = found;
            this.call = call;
            compilation = found.Compilation;
        }

        void Say(IOperation where, string what)
        {
            Location at = (through ?? where).Syntax.GetLocation();
            if (said.Add(at)) found.ReportDiagnostic(Diagnostic.Create(Shared, at, through == null ? what : $"`{Line(through.Syntax)}` calls a method that {what}"));
        }

        public void Check()
        {
            IOperation? body = call.Arguments.LastOrDefault()?.Value;
            while (body is IDelegateCreationOperation or IConversionOperation)
                body = body is IDelegateCreationOperation made ? made.Target : ((IConversionOperation)body).Operand;
            if (body is not IAnonymousFunctionOperation lambda)
            {
                Say(call, $"`Parallel.{call.TargetMethod.Name}`'s body is not written here, so what it writes cannot be checked: write it as a lambda in the call (`i => Move(i)`)");
                return;
            }
            IMethodSymbol function = lambda.Symbol;
            if (call.TargetMethod.Name == "ForEach") given[function.Parameters[0]] = Kind.Own;
            else
            {
                index = function.Parameters[0];
                given[index] = Kind.Local;
                if (function.Parameters.Length > 1) given[function.Parameters[1]] = Kind.Local;
            }
            Walk(lambda.Body);
            foreach ((IOperation read, string key, string name) in reads)
                if (written.Contains(key))
                    Say(read, key.StartsWith("column ")
                        ? $"`{Line(read.Syntax)}` reads another row of `{name}`, which the loop writes, so what it reads would depend on which thread came first: read the row at the loop's own index, or {Plain}"
                        : $"`{Line(read.Syntax)}` reads another element of {name} while the loop writes one of that type at its own index, and it could be the same one, so what it reads would depend on which thread came first: read the element at the loop's own index, or {Plain}");
        }

        /// Looks at every operation of a body: what it declares, writes, reads and calls.
        void Walk(IOperation body)
        {
            var all = body.Descendants().ToList();
            foreach (IOperation op in all)
                if (op is IVariableDeclaratorOperation declared)
                {
                    mine.Add(declared.Symbol);
                    IOperation? start = declared.GetVariableInitializer()?.Value;
                    if (declared.Symbol.RefKind != RefKind.None && start != null) given[declared.Symbol] = Of(start);
                    else if (start != null && Made(start)) fresh.Add(declared.Symbol);
                }
            // A local stays the body's own object only if nothing else is ever put in it.
            foreach (IOperation op in all)
                if (op is ISimpleAssignmentOperation { Target: ILocalReferenceOperation local } set && !Made(set.Value)) fresh.Remove(local.Local);
            foreach (IOperation op in all)
                Look(op);
        }

        static bool Made(IOperation value)
        {
            while (value is IConversionOperation turned) value = turned.Operand;
            return value is IArrayCreationOperation or IObjectCreationOperation { Type.IsReferenceType: true } or ICollectionExpressionOperation { Type.IsReferenceType: true };
        }

        void Look(IOperation op)
        {
            switch (op)
            {
                case ISimpleAssignmentOperation set:
                    Write(set.Target);
                    break;
                case ICompoundAssignmentOperation compound:
                    Write(compound.Target);
                    break;
                case ICoalesceAssignmentOperation coalesce:
                    Write(coalesce.Target);
                    break;
                case IIncrementOrDecrementOperation step:
                    Write(step.Target);
                    break;
                case IDeconstructionAssignmentOperation parts when parts.Target is ITupleOperation tuple:
                    foreach (IOperation part in tuple.Elements) Write(part);
                    break;
                case ILockOperation:
                    Say(op, $"`lock` in a parallel loop: nothing is shared there to lock, and what it would guard is written in an order the threads choose: {Slots}");
                    break;
                case IArrayElementReferenceOperation element when !Target(element) && element.Indices.Length == 1:
                    Read(element, element.ArrayReference, ((IArrayTypeSymbol)element.ArrayReference.Type!).ElementType, element.Indices[0]);
                    break;
                case IPropertyReferenceOperation { Property.IsIndexer: true, Arguments.Length: 1 } item when !Target(item) && item.Instance != null:
                    Read(item, item.Instance, item.Property.Type, item.Arguments[0].Value);
                    break;
                case IPropertyReferenceOperation property when property.Property.GetMethod is IMethodSymbol getter && !Target(property):
                    Called(property, getter, property.Instance, System.Collections.Immutable.ImmutableArray<IArgumentOperation>.Empty);
                    break;
                case IInvocationOperation invoked:
                    Called(invoked, invoked.TargetMethod, invoked.Instance, invoked.Arguments);
                    break;
                case IObjectCreationOperation made when made.Constructor is IMethodSymbol constructor && Source(constructor) is IOperation:
                    Into(made, constructor, Kind.Fresh, made.Arguments);
                    break;
            }
        }

        /// Whether an operation is the place an assignment writes (looked at by `Write`, not as a read).
        static bool Target(IOperation op) => op.Parent switch
        {
            IAssignmentOperation set => set.Target == op && set is ISimpleAssignmentOperation,
            _ => false,
        };

        void Write(IOperation target)
        {
            Kind kind = Of(target, out string? why);
            if (kind == Kind.Shared) Say(target, why!);
            // A setter of the script's own runs too.
            if (target is IPropertyReferenceOperation { Property.SetMethod: IMethodSymbol setter } property && Source(setter) != null)
                Into(property, setter, property.Instance == null ? Kind.Local : property.Instance.Type?.IsValueType == true ? Of(property.Instance) : Object(property.Instance), property.Arguments);
        }

        Kind Of(IOperation place) => Of(place, out _);

        /// How a place stands to the loop, and when it is shared, why and what to write.
        Kind Of(IOperation place, out string? why)
        {
            why = null;
            switch (place)
            {
                case IConversionOperation turned:
                    return Of(turned.Operand, out why);
                case IParenthesizedOperation within:
                    return Of(within.Operand, out why);
                case ILocalReferenceOperation local when given.TryGetValue(local.Local, out Kind kind):
                    return kind;
                case ILocalReferenceOperation local when mine.Contains(local.Local):
                    return Kind.Local;
                case ILocalReferenceOperation local:
                    why = $"`{local.Local.Name}` is a local of the method around the loop, which every iteration would write at once, in an order the threads choose: {Slots}";
                    return Kind.Shared;
                case IParameterReferenceOperation parameter when SymbolEqualityComparer.Default.Equals(parameter.Parameter, index):
                    why = $"`{parameter.Parameter.Name}` is the loop's own index, which the engine counts: take a local of its value";
                    return Kind.Shared;
                case IParameterReferenceOperation parameter when given.TryGetValue(parameter.Parameter, out Kind kind):
                    return kind;
                case IParameterReferenceOperation parameter when parameter.Parameter.RefKind == RefKind.None:
                    return Kind.Local;
                case IParameterReferenceOperation parameter:
                    why = $"`{parameter.Parameter.Name}` is a parameter of the method around the loop, which every iteration would write at once: {Slots}";
                    return Kind.Shared;
                case IInstanceReferenceOperation when deep > 0:
                    return self;
                case IDeclarationExpressionOperation:
                    return Kind.Local;
                case IFieldReferenceOperation field when field.Field.IsStatic:
                    why = $"`{field.Field.ContainingType.Name}.{field.Field.Name}` is a static field, which every iteration would write at once, in an order the threads choose: {Slots}";
                    return Kind.Shared;
                case IFieldReferenceOperation field when field.Instance != null && field.Instance.Type?.IsValueType == true:
                    return Of(field.Instance, out why);
                case IFieldReferenceOperation field when field.Instance != null:
                    if (Object(field.Instance) is Kind.Fresh or Kind.Local && !Shares(field.Instance)) return Kind.Fresh;
                    why = $"`{Line(field.Syntax)}` is a field of an object reached through a reference, and two rows can hold the same object: keep the values in an array of structs or a column, where each row is its own, or {Plain}";
                    return Kind.Shared;
                case IArrayElementReferenceOperation element when element.Indices.Length == 1:
                    return Slot(element, element.ArrayReference, ((IArrayTypeSymbol)element.ArrayReference.Type!).ElementType, element.Indices[0], out why);
                case IPropertyReferenceOperation { Property.IsIndexer: true, Arguments.Length: 1 } item when item.Instance != null:
                    return Slot(item, item.Instance, item.Property.Type, item.Arguments[0].Value, out why);
                case IPropertyReferenceOperation property when property.Instance != null && property.Instance.Type?.IsValueType == true:
                    return Of(property.Instance, out why);
                case IPropertyReferenceOperation property when property.Instance != null && Object(property.Instance) == Kind.Fresh:
                    return Kind.Fresh;
                default:
                    why = $"`{Line(place.Syntax)}` is written by every iteration at once, in an order the threads choose: {Slots}";
                    return Kind.Shared;
            }
        }

        /// Whether a value is a reference other rows may hold too: anything but an object the body made.
        bool Shares(IOperation value) => Object(value) != Kind.Fresh;

        /// How the object a reference value points at stands to the loop: made by the body, or not.
        Kind Object(IOperation value)
        {
            while (value is IConversionOperation turned) value = turned.Operand;
            if (value is ILocalReferenceOperation local && fresh.Contains(local.Local)) return Kind.Fresh;
            if (value is IInstanceReferenceOperation && deep > 0 && self == Kind.Fresh) return Kind.Fresh;
            if (value is IArrayCreationOperation or IObjectCreationOperation) return Kind.Fresh;
            return Kind.Shared;
        }

        /// An element written: the loop's own, inside what the body made, or another row's.
        Kind Slot(IOperation element, IOperation collection, ITypeSymbol type, IOperation at, out string? why)
        {
            why = null;
            if (Object(collection) == Kind.Fresh) return Kind.Fresh;
            if (IsIndex(at))
            {
                written.Add(Key(collection, type, out _));
                return Kind.Own;
            }
            why = index == null || through != null
                ? $"writes `{Line(element.Syntax)}`, an element of what the loop did not make, which other iterations could write too: write the element at the loop's own index in the loop's body, or {Plain}"
                : $"`{Line(element.Syntax)}` is not the loop's own element: an iteration writes only its own, at `[{index.Name}]`. Write into a second array at `[{index.Name}]`, or {Plain}";
            return Kind.Shared;
        }

        bool IsIndex(IOperation at)
        {
            while (at is IConversionOperation { IsImplicit: true } turned) at = turned.Operand;
            return through == null && index != null && at is IParameterReferenceOperation used && SymbolEqualityComparer.Default.Equals(used.Parameter, index);
        }

        /// Columns are told apart by their field; anything else by the type of its elements.
        static string Key(IOperation collection, ITypeSymbol element, out string name)
        {
            while (collection is IConversionOperation turned) collection = turned.Operand;
            if (collection is IFieldReferenceOperation field && field.Field.ContainingType is { IsRefLikeType: true } part && part.Name.EndsWith("Columns"))
            {
                name = field.Field.Name;
                return $"column {part.Name}.{field.Field.Name}";
            }
            name = $"a `{element.ToDisplayString()}` array, list or span";
            return "element " + element.ToDisplayString();
        }

        void Read(IOperation element, IOperation collection, ITypeSymbol type, IOperation at)
        {
            if (Object(collection) == Kind.Fresh || IsIndex(at)) return;
            reads.Add((through ?? element, Key(collection, type, out string name), name));
        }

        /// A call in the body: into the script's own methods, else what is known of it.
        void Called(IOperation op, IMethodSymbol method, IOperation? instance, ImmutableArray<IArgumentOperation> arguments)
        {
            string name = $"{method.ContainingType?.Name}.{method.Name}";
            if (IsOurs(method))
            {
                Say(op, $"a `Parallel` inside a `Parallel`: make the outer loop the parallel one and the inner a plain `for`");
                return;
            }
            if (method.MethodKind == MethodKind.DelegateInvoke || method.IsVirtual || method.IsAbstract || method.IsOverride && !method.IsSealed || method.ContainingType?.TypeKind == TypeKind.Interface)
            {
                Say(op, $"`{Line(op.Syntax)}` cannot be seen into (a delegate, an interface's or a virtual method), so what it writes cannot be checked: call a method of the script's own, or {Plain}");
                return;
            }
            // Arguments by `ref` or `out` are written by whatever is called.
            foreach (IArgumentOperation argument in arguments)
                if (argument.Parameter?.RefKind is RefKind.Ref or RefKind.Out) Write(argument.Value);
            if (Engine(method) is bool pure)
            {
                if (!pure) Say(op, $"`{name}` asks the engine, which answers the step's own thread, in order: ask before the loop and keep the answers in an array, or {Plain}");
                return;
            }
            // A job is its script's and is started on the step's own thread, as a coroutine is
            // (`Coroutine.Start` asks the engine, above): calling an `async Job` method starts one.
            if (method.IsAsync && method.ReturnType is INamedTypeSymbol { Name: "Job", ContainingNamespace: { Name: "Coldwave", ContainingNamespace.IsGlobalNamespace: true } })
            {
                Say(op, $"`{name}` starts a job, which is its script's and runs on the step's own thread: start it before the loop or after, or {Plain}");
                return;
            }
            Kind receiver = instance == null ? Kind.Local : instance.Type?.IsValueType == true ? Of(instance) : Object(instance);
            if (Source(method) != null)
            {
                Into(op, method, receiver, arguments);
                return;
            }
            if (method.ContainingNamespace?.ToDisplayString() is "System.Threading")
            {
                Say(op, $"`{name}` in a parallel loop: nothing is shared there, and what it would guard is written in an order the threads choose: {Slots}");
                return;
            }
            if (Reads(method)) return;
            // .NET's own, which may write what it is called on and what it is given: only what the body made.
            bool mine = (instance == null || receiver is Kind.Fresh or Kind.Local or Kind.Own && instance.Type?.IsValueType == true || receiver == Kind.Fresh)
                && arguments.All(a => a.Value.Type?.IsReferenceType != true || a.Value.ConstantValue.HasValue || Object(a.Value) == Kind.Fresh || a.Value.Type.SpecialType == SpecialType.System_String);
            if (!mine) Say(op, $"`{name}` is .NET's and may change what it is called on or given, which the loop did not make: change only what the body makes itself, or give each row its own slot (`found[i] = ...`) and gather after the loop in order");
        }

        /// The engine's library: true for what reads alone (`Maths`, a part's `Row` and `Thing`), false for what asks the engine.
        static bool? Engine(IMethodSymbol method)
        {
            if (method.ContainingNamespace is not { Name: "Coldwave", ContainingNamespace.IsGlobalNamespace: true } || !Written(method)) return null;
            string type = method.ContainingType?.Name ?? "";
            return type is "Maths" or "Musl" or "NumberBits" or "NumberBytes" or "Quat" or "Thing" or "Things" || type.EndsWith("Things");
        }

        /// Whether a method is in a file the engine wrote, or in none.
        static bool Written(IMethodSymbol method) =>
            Owned.Declared(method).All(r => Owned.Written(r.SyntaxTree) || r.SyntaxTree.FilePath.Length == 0);

        /// .NET's own that only read: maths, text, vectors, and what reads a collection.
        static bool Reads(IMethodSymbol method)
        {
            string space = method.ContainingNamespace?.ToDisplayString() ?? "";
            if (method.ContainingType?.SpecialType is not SpecialType.None) return true;
            if (method.ContainingType?.Name is "Math" or "MathF" && space == "System") return true;
            if (space is "System.Numerics" or "System.Runtime.Intrinsics" or "System.Runtime.Intrinsics.Arm" or "System.Runtime.Intrinsics.X86") return method.Name is not ("CopyTo" or "TryCopyTo" or "StoreUnsafe" or "Store");
            if (method.MethodKind == MethodKind.PropertyGet) return true;
            return method.Name is "Contains" or "ContainsKey" or "ContainsValue" or "TryGetValue" or "IndexOf" or "LastIndexOf" or "BinarySearch" or "Equals"
                or "CompareTo" or "ToString" or "Slice" or "AsSpan" or "ToArray" or "Peek" or "TryPeek" or "GetValueOrDefault" or "SequenceEqual" or "StartsWith" or "EndsWith";
        }

        /// The body of a method of the script's own, or null for one it does not have.
        IOperation? Source(IMethodSymbol method)
        {
            if (Written(method) && method.ContainingNamespace is { Name: "Coldwave" }) return null;
            SyntaxReference? at = Owned.Declared(method).FirstOrDefault();
            if (at == null) return null;
            SyntaxNode syntax = at.GetSyntax();
            return Owned.Model(compilation, at.SyntaxTree).GetOperation(syntax);
        }

        /// Looks into a method of the script's own, with what its `this` and its `ref`
        /// parameters stand for at this call; said at the call in the body.
        void Into(IOperation op, IMethodSymbol method, Kind receiver, ImmutableArray<IArgumentOperation> arguments)
        {
            IOperation? body = Source(method);
            if (body == null) return;
            var at = new Dictionary<ISymbol, Kind>(SymbolEqualityComparer.Default);
            foreach (IArgumentOperation argument in arguments)
                if (argument.Parameter != null) at[argument.Parameter] = argument.Parameter.RefKind == RefKind.None ? Kind.Local : Of(argument.Value);
            string key = method.ToDisplayString() + ":" + receiver + ":" + string.Join(",", at.Values);
            if (!seen.Add(key) || deep > 16) return;
            var saved = new Dictionary<ISymbol, Kind>(given, SymbolEqualityComparer.Default);
            (IOperation? outer, Kind was) = (through, self);
            through ??= op;
            deep++;
            foreach (var pair in at) given[pair.Key] = pair.Value;
            self = receiver;
            Walk(body);
            deep--;
            (through, self) = (outer, was);
            given.Clear();
            foreach (var pair in saved) given[pair.Key] = pair.Value;
        }

        static string Line(SyntaxNode written) => string.Join(" ", written.ToString().Split((char[]?)null, System.StringSplitOptions.RemoveEmptyEntries));
    }
}
