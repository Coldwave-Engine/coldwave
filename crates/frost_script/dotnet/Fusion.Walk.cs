// Fusion: the part of C# that can be turned into code with no runtime under it. A static
// class marked `[FusionCompile]` is held to it as the script is compiled, and what is outside it
// is an error on its own line (CW100), under .NET as much as anywhere: the class then
// means the same thing wherever it runs.
//
// One walk does both jobs. `Fusion` reads a class as the compiler understands it (the
// tree with its meaning, where every conversion is written out), writes down what it
// knows as trees of its own and refuses what it does not. The analyzer below runs that
// walk and keeps only the refusals; the code generator in `frost` reads the trees. So what
// is refused while typing is exactly what cannot be compiled, by construction.
//
// Its other files: `Fusion.Allowed.cs` (what is in Fusion), `Fusion.Refusals.cs` (what is said of
// what is not), `Fusion.Trees.cs` (the trees and how they are written), `Fusion.Bundle.cs`
// (a `ref struct` of parts' columns, flattened) and `Fusion.Engine.cs` (the engine's calls).
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Globalization;
using System.Linq;
using System.Text;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    /// What the engine may call: each such method, its function's name, and what the
    /// function takes in order: `value`, `state TYPE`, or `column PARAMETER FIELD ELEMENT`
    /// followed by `mut` when the method writes that column.
    public readonly List<(IMethodSymbol Method, string Function, List<string> Takes)> Entries = new List<(IMethodSymbol, string, List<string>)>();

    /// `plain` writes every `for` as the general loop, to measure the two forms against each other.
    /// `auto` tries every method of the script, marked or not, and says of each whether it
    /// compiled (`Verdicts`): only what a marked class has outside Fusion is then an error.
    /// `engine` is for the engine's own C# (`src/fusion/text/Text.cs`), which may read a
    /// double's bits: no script's may.
    public Fusion(bool plain = false, bool auto = false, bool engine = false) => (this.plain, this.auto, this.engine) = (plain, auto, engine);

    // The meaning of the file being walked.
    SemanticModel model = null!;
    readonly bool plain, auto, engine;
    readonly StringBuilder code = new StringBuilder();
    // The script's line of the statement being written now.
    int line;
    // Whether the file being walked is one the engine wrote for the script: its statements
    // have line 0, which is "the line of whoever called", so that a stop inside a part's
    // `Row` or `Thing` names the script's own line, as it does under .NET.
    bool written;
    // The script's structs the methods used, in the order they were met.
    readonly List<INamedTypeSymbol> structs = new List<INamedTypeSymbol>();
    // How deep the writing is, how many loops it is inside, how many rows were set aside.
    int depth, loops, rows;

    /// Every `[FusionCompile]` class of one file, given with its meaning.
    public void Walk(SemanticModel file)
    {
        model = file;
        binder = file.Compilation;
        written = Owned.Written(file.SyntaxTree);
        foreach (var type in file.SyntaxTree.GetRoot().DescendantNodes().OfType<TypeDeclarationSyntax>())
            if (type is ClassDeclarationSyntax or StructDeclarationSyntax) Class(type);
    }

    /// After the last file: the structs the methods used.
    public void Finish()
    {
        do Instances(); while (Beginnings());
        Namesakes();
        Begun();
        Settle();
        Spared();
        Choosers();
        Delegates();
        Statics();
        for (int at = 0; at < structs.Count; at++) Struct(structs[at]);
        foreach (string shape in shapes.Values) Line(shape);
        // The engine calls the script's `OnScene` as a scene starts: in a class Fusion does
        // not compile, beside a step it does, it would never run.
        foreach (IMethodSymbol scene in unmarked)
            if (Entries.Any(e => e.Method.Name == "Step" && e.Method.Locations.Any(l => l.SourceTree == scene.Locations[0].SourceTree)))
                Refuse(scene.Locations[0], $"`OnScene` in a class not marked `[FusionCompile]` (the engine calls it as a scene starts, and Fusion compiles a marked class alone) is not in Fusion, the part of C# that runs with no .NET under it: `{scene.ContainingType.Name}.OnScene`");
    }

    // The `OnScene`s of classes not marked: refused in Fusion's script (`Finish`).
    readonly List<IMethodSymbol> unmarked = new List<IMethodSymbol>();

    void Class(TypeDeclarationSyntax syntax)
    {
        if (model.GetDeclaredSymbol(syntax) is not INamedTypeSymbol type) return;
        if (!IsFusion(type))
        {
            // Not marked: each method is tried, and what is outside Fusion is its verdict, not an error.
            if (auto && !written && (!type.IsGenericType || within != null)) Unmarked(syntax);
            // The script's `OnScene`, which a script whose step Fusion compiles would never run.
            else if (!auto && type.GetMembers("OnScene").OfType<IMethodSymbol>().FirstOrDefault(Scene) is IMethodSymbol scene) unmarked.Add(scene);
            return;
        }
        // The engine's own table and sorted set are written only into a script that uses one (`Fusion.Data.cs`).
        if ((IsFusedTable(type) || IsFusedSorted(type)) && within == null) return;
        // The engine's coroutines are written only into a script that has one (`Fusion.Coroutines.cs`).
        if (IsCoroutines(type) && !HasCoroutines(model.Compilation)) return;
        // And its jobs only into a script that has one (`lib/Job.cs`).
        if ((IsAwaits(type) || IsJob(type)) && !HasJobs(model.Compilation)) return;
        // And the maths no module has an instruction for only into one that calls some (`lib/Exact.cs`).
        if (IsExact(type) && !HasExact(type)) return;
        // A generic class is written once for each list of types it is used with (`Fusion.Generic.cs`).
        if (type.IsGenericType && within == null)
        {
            if (type.TypeKind == TypeKind.Class && !type.IsStatic && (type.BaseType?.SpecialType != SpecialType.System_Object || !Plain(type)))
                Refuse(syntax.Identifier.GetLocation(), $"a `[FusionCompile]` class with type parameters that is abstract, has something virtual, a class above it or one of the script's interfaces (the classes a call may run are counted from the script's declarations, and a generic class is another class for each list of types): `{type.Name}` is not in Fusion, the part of C# that runs with no .NET under it");
            return;
        }
        if (!type.IsStatic && !IsObject(type) && !IsValue(type) && !IsBundle(type)) Refuse(syntax.Identifier.GetLocation(), $"a `[FusionCompile]` class that is not `static` is in Fusion only as a class whose objects a step makes (not a record, no class above it but `object` or another such class, and with type parameters nothing virtual, no class above it and none of the script's interfaces), and `{type.Name}` is not one: it is not in Fusion, the part of C# that runs with no .NET under it");
        // What a class above gives a marked class is compiled with it: it is marked too.
        if (IsObject(type) && type.BaseType is INamedTypeSymbol above && IsObject(above) && !IsFusion(above))
            Refuse(syntax.Identifier.GetLocation(), $"the class above `{type.Name}`, `{above.Name}`, is not marked `[FusionCompile]`: it is not in Fusion, the part of C# that runs with no .NET under it");
        foreach (MemberDeclarationSyntax member in syntax.Members)
        {
            switch (member)
            {
                // What the engine carries out itself has no tree: the module asks the engine for it.
                case MethodDeclarationSyntax carried when model.GetDeclaredSymbol(carried) is IMethodSymbol engines && IsEngine(engines):
                    break;
                // What runs a coroutine to its next `yield` is the coroutine's own code (`Fusion.Coroutines.cs`).
                case MethodDeclarationSyntax next when (IsCoroutines(type) || IsAwaits(type)) && next.Identifier.Text == "Next":
                    break;
                // A method with type parameters of its own is written for each use (`Fusion.Generic.cs`).
                case MethodDeclarationSyntax generic when model.GetDeclaredSymbol(generic) is IMethodSymbol { IsGenericMethod: true }:
                    break;
                case MethodDeclarationSyntax method:
                    if (model.GetDeclaredSymbol(method) is IMethodSymbol declared) Method(In(declared), method, method.Identifier.GetLocation(), true);
                    break;
                // An operator is a static method by another name (`Operator`).
                case OperatorDeclarationSyntax written when model.GetDeclaredSymbol(written) is IMethodSymbol operating:
                    Method(In(operating), written, written.OperatorToken.GetLocation(), true);
                    break;
                case ConversionOperatorDeclarationSyntax written when model.GetDeclaredSymbol(written) is IMethodSymbol turning:
                    Method(In(turning), written, written.Type.GetLocation(), true);
                    break;
                // A constant is folded into the code that reads it.
                case FieldDeclarationSyntax field when field.Modifiers.Any(m => m.Text == "const"):
                    break;
                // A `static readonly` number given a constant is folded in as a constant is.
                case FieldDeclarationSyntax field when field.Declaration.Variables.All(v => model.GetDeclaredSymbol(v) is IFieldSymbol number && Fixed(number) != null):
                    break;
                // A static field is a place of the module's statics area (`Fusion.Statics.cs`).
                case FieldDeclarationSyntax field when field.Modifiers.Any(m => m.Text == "static"):
                    foreach (IFieldSymbol kept in field.Declaration.Variables.Select(v => model.GetDeclaredSymbol(v)).OfType<IFieldSymbol>()) Declared(kept);
                    break;
                // A static constructor is written with what the static fields are given, as the class's beginning.
                case ConstructorDeclarationSyntax begins when begins.Modifiers.Any(m => m.Text == "static"):
                    Keeps(type);
                    break;
                // An object's fields and automatic properties: its constructor gives them their values.
                case FieldDeclarationSyntax field when !type.IsStatic && !field.Modifiers.Any(m => m.Text == "static"):
                    break;
                case PropertyDeclarationSyntax property when !type.IsStatic && model.GetDeclaredSymbol(property) is IPropertySymbol { IsStatic: false } automatic && Automatic(automatic):
                    break;
                case PropertyDeclarationSyntax property when model.GetDeclaredSymbol(property) is IPropertySymbol { GetMethod: not null } coded && !Automatic(coded):
                    Coded(property, coded, true);
                    break;
                // A bundle's is written out where the bundle is made (`Fusion.Bundle.cs`).
                case ConstructorDeclarationSyntax when IsBundle(type):
                    break;
                case ConstructorDeclarationSyntax made when !type.IsStatic && model.GetDeclaredSymbol(made) is IMethodSymbol { IsStatic: false } constructor:
                    Method(In(constructor), made, made.Identifier.GetLocation(), true);
                    break;
                default:
                    Refuse(member.GetLocation(), $"this member is not in Fusion, the part of C# that runs with no .NET under it (a `[FusionCompile]` class holds methods and constants; what it keeps is in the `[State]` struct): `{First(member)}`");
                    break;
            }
        }
    }

    // The line a stop there names: none in the engine's own C#, where it is the caller's.
    int On(Location where) => written || engine ? 0 : where.GetLineSpan().StartLinePosition.Line + 1;

    void Method(IMethodSymbol method, SyntaxNode syntax, Location where, bool marked)
    {
        var verdict = new Verdict(method, Function(method), marked, where);
        // An abstract method has no code: each class below has its own (`Fusion.Virtual.cs`).
        if (method.IsAbstract && !method.IsGenericMethod)
        {
            Verdicts.Add(verdict);
            return;
        }
        // Nor has a constructor of one of the script's exception classes that only hands its
        // message on: Fusion makes no exception object, and a `throw` of one says what it
        // would (`Fusion.Flow.cs`, `HandsOn`).
        if (method.MethodKind == MethodKind.Constructor && IsException(method.ContainingType) && HandsOn(method.ContainingType, method) != null)
        {
            Verdicts.Add(verdict);
            return;
        }
        int start = code.Length;
        current = verdict;
        Body(method, syntax, where);
        Lifts();
        // A method that chooses a place has a second function, which writes it (`Fusion.Chosen.cs`).
        if (method.ReturnsByRef && Picker(method))
        {
            putting = method;
            Body(method, syntax, where);
            putting = null;
        }
        current = null;
        verdict.Text = code.ToString(start, code.Length - start);
        code.Length = start;
        Verdicts.Add(verdict);
    }

    void Body(IMethodSymbol method, SyntaxNode syntax, Location where)
    {
        writing = method;
        resuming = IsResumable(method) && syntax is MethodDeclarationSyntax coroutine ? Plan(method, coroutine, Owned.Model(model.Compilation, coroutine.SyntaxTree)) : null;
        if (method.TypeArguments.Any(Open)) Refuse(where, $"a method with type parameters is not in Fusion, the part of C# that runs with no .NET under it: `{method.Name}`");
        if ((method.IsAsync && !IsJobMethod(method)) || method.IsExtern) Refuse(where, $"an `async` or `extern` method is not in Fusion, the part of C# that runs with no .NET under it: `{method.Name}`");
        IOperation? operation = model.GetOperation(syntax);
        if (operation != null) Look(method, operation);
        IBlockOperation? block = operation switch
        {
            IMethodBodyBaseOperation body => body.BlockBody ?? body.ExpressionBody,
            IBlockOperation whole => whole,
            // A function inside a method, written as one of its own (`Fusion.Delegate.cs`).
            ILocalFunctionOperation within => within.Body,
            IAnonymousFunctionOperation within => within.Body,
            IDelegateCreationOperation { Target: IAnonymousFunctionOperation within } => within.Body,
            _ => null,
        };
        // A constructor that hands on to another of its class. One that hands on to the class
        // above's (`: base(...)`) calls it after its fields' own values, as C# does.
        IInvocationOperation? handed = (operation as IConstructorBodyOperation)?.Initializer is IExpressionStatementOperation { Operation: IInvocationOperation hands } ? hands : null;
        // One that hands on to another of its own class (`: this(...)`) calls it, which gives the
        // fields their values and calls the class above's, and then runs its own body.
        bool own = handed != null && IsObject(method.ContainingType) && SymbolEqualityComparer.Default.Equals(handed.TargetMethod.ContainingType, method.ContainingType) && Ours(handed.TargetMethod);
        bool chained = handed != null && handed.TargetMethod.ContainingType.SpecialType != SpecialType.System_Object && !own
            && !(IsObject(method.ContainingType) && SymbolEqualityComparer.Default.Equals(handed.TargetMethod.ContainingType, method.ContainingType.BaseType));
        if (chained) Refuse(where, $"a constructor that calls another constructor is not in Fusion, the part of C# that runs with no .NET under it: `{method.ContainingType.Name}`");
        if (block == null)
        {
            if (current is { Marked: false }) Refuse(where, $"`{method.Name}` has no body to compile");
            return;
        }
        var parameters = new List<string>();
        var takes = new List<string>();
        if (!method.IsStatic && !Nested(method))
        {
            // A struct's own method takes the struct as a value: it reads it and changes nothing of it.
            if (Value(method.ContainingType) is string self && (method.ContainingType.TypeKind == TypeKind.Struct || IsObject(method.ContainingType))) parameters.Add($"(value this {self})");
            // A bundle's own method takes the bundle as any method handed it does.
            else if (IsBundle(method.ContainingType)) Bundled("this", method.ContainingType, parameters, takes);
            else Refuse(where, $"a method of an object is not in Fusion, the part of C# that runs with no .NET under it: `{method.Name}` of `{method.ContainingType.Name}`");
        }
        var outs = method.Parameters.Where(p => p.RefKind == RefKind.Out).ToList();
        bool byRef = method.Parameters.Any(Handed);
        // The script's `OnScene` is not handed the scene's name: it asks the engine for it as
        // it begins (`Scene.Name`, which under .NET is the name the method is handed), so the
        // name is made where the method runs, as any text it asks for is.
        IParameterSymbol? scene = Scene(method) ? method.Parameters[0] : null;
        foreach (IParameterSymbol parameter in method.Parameters)
        {
            if ((parameter.RefKind == RefKind.Out && Value(parameter.Type) != null) || Lent(parameter) || SymbolEqualityComparer.Default.Equals(parameter, scene)) continue;
            if ((parameter.RefKind == RefKind.None || Handed(parameter) || Shown(parameter)) && Value(parameter.Type) is string value)
            {
                parameters.Add($"(value {parameter.Name} {value})");
                takes.Add("value");
            }
            // What the script keeps, lent by `ref`, or by `in`, which is a `ref` never written.
            else if (parameter.RefKind is RefKind.Ref or RefKind.In && IsState(parameter.Type))
            {
                // What a script keeps outlives the step: nothing the step made may be in it.
                // But a list of numbers or truths, which is made again as each way in begins and
                // handed back by value as it ends, as .NET's host does (`src/fusion/lists.rs`).
                foreach (IFieldSymbol kept in Fields(parameter.Type).Where(f => Holds(f.Type) && !KeptList(f.Type)))
                    Refuse(kept.Locations[0], $"`{FieldName(kept)}` of `{parameter.Type.Name}` is kept from one step to the next, and {Outlives($"a `{kept.Type.ToDisplayString()}`")}: it is not in Fusion, the part of C# that runs with no .NET under it");
                Uses((INamedTypeSymbol)parameter.Type);
                parameters.Add($"(state {parameter.Name} {Named(parameter.Type)})");
                takes.Add("state " + Named(parameter.Type));
            }
            else if (parameter.RefKind == RefKind.None && IsColumns(parameter.Type))
            {
                // Each field the method touches, itself or through a method it hands the
                // columns on to, in the struct's order, and whether it is written; then the
                // part's row count, which every one of them has.
                var touched = Touches(method);
                var fields = new StringBuilder();
                foreach (IFieldSymbol field in parameter.Type.GetMembers().OfType<IFieldSymbol>().Where(f => f.Name != "Rows"))
                {
                    if (!touched.TryGetValue((parameter.Ordinal, field), out bool written)) continue;
                    string element = Number(((INamedTypeSymbol)field.Type).TypeArguments[0]) ?? "()";
                    string how = written ? " mut" : Own(field) ? " own" : "";
                    fields.Append($" ({field.Name} {element}{how})");
                    takes.Add($"column {parameter.Name} {field.Name} {element}{how}");
                }
                parameters.Add($"(columns {parameter.Name}{fields})");
                takes.Add("rows " + parameter.Name);
            }
            else if (parameter.RefKind != RefKind.Out && IsBundle(parameter.Type)) Bundled(parameter.Name, parameter.Type, parameters, takes);
            else
            {
                string how = parameter.RefKind == RefKind.None ? "" : parameter.RefKind.ToString().ToLowerInvariant() + " ";
                Refuse(parameter.Locations[0], $"a parameter of type {(how == "" ? Spoken(parameter.Type) : $"`{how}{parameter.Type.ToDisplayString()}`")} is not in Fusion, the part of C# that runs with no .NET under it: `{parameter.Name}` of `{method.Name}`");
            }
        }
        // A function inside a method is handed what it uses of the method after its own
        // parameters, so that it is read once what the call gives has been worked out.
        if (Nested(method)) parameters.AddRange(HandedTo(method).Select(handed => $"(value {handed.Name} {handed.Type})"));
        string returns = "";
        if (!method.ReturnsVoid)
        {
            // A method that gives back a `ref` and does more than choose a place gives back
            // the place's address (docs/fusion-native.md, "A `ref` given back into an object's memory").
            string? value = Value(method.ReturnType);
            if (value == null && method.ReturnsByRef) Refuse(where, $"{Picks} is not in Fusion, the part of C# that runs with no .NET under it: `{method.Name}`");
            else if (value == null) Refuse(where, $"returning a {Spoken(method.ReturnType)} is not in Fusion, the part of C# that runs with no .NET under it: `{method.Name}`");
            returns = " " + (value ?? "()") + (Addressed(method) ? "&" : "");
            // Its second function takes the value and gives nothing.
            if (putting != null)
            {
                parameters.Add($"(value put.value {value ?? "()"})");
                returns = "";
            }
        }
        // What a method gives back through `out` goes back beside what it returns, and so
        // does the new value of a struct its method changes.
        giving = outs.Count > 0 || byRef || Changes(method) ? method : null;
        if (giving != null && Addressed(method)) Refuse(where, $"a method that gives back a `ref` and gives back through `out` or `ref` too, or changes its struct, is not in Fusion, the part of C# that runs with no .NET under it: `{method.Name}`");
        if (giving != null) returns = " " + Outs(method);
        // What the engine calls: it is public, gives nothing back (the engine calls a `Step`)
        // and takes columns or what the script keeps, or it is the script's `OnScene`, or its
        // `Step(float dt)`, which asks the engine for all it needs. One
        // that gives something back is called by the script alone, as any method is, and so
        // is one that takes what the step makes (an object, an array): the engine, calling
        // from outside the step, has none to give it (`NightIo.Keep(Night n, ref Game g)`).
        bool entry = putting == null && method.DeclaredAccessibility == Accessibility.Public && method.ReturnsVoid
            && (scene != null || Bare(method) || method.Parameters.Any(p => IsColumns(p.Type) || (p.RefKind == RefKind.Ref && IsState(p.Type))))
            && !method.Parameters.Any(p => (Holds(p.Type) || IsBundle(p.Type) && Fields(p.Type).Any(f => Holds(f.Type))) && !SymbolEqualityComparer.Default.Equals(p, scene));
        if (entry) Entries.Add((method, Function(method), takes));
        // The script's step, when it has coroutines: the entry runs it, then resumes them (`lib/Coroutine.cs`).
        // And its jobs, after its coroutines (`lib/Job.cs`).
        var passes = new List<IMethodSymbol>();
        if (entry && method.Name == "Step")
            foreach (var (has, named, way) in new[] { (HasCoroutines(model.Compilation), "Coroutine", "Pass"), (HasOwners(model.Compilation), "Awaits", "Owners"), (HasJobs(model.Compilation), "Awaits", "Pass") })
                if (has && Lib(named)?.GetMembers(way).OfType<IMethodSymbol>().FirstOrDefault() is IMethodSymbol one) passes.Add(one);
        IMethodSymbol? pass = passes.FirstOrDefault();
        if (resuming != null) Line(Declaration(resuming));
        Line($"(fn {Function(method)}{(putting != null ? ".put" : "")}{(pass != null ? ".stepped" : entry ? " entry" : "")} (params{string.Concat(parameters.Select(p => " " + p))}) (returns{returns})");
        depth++;
        foreach (IParameterSymbol given in outs)
            if (Value(given.Type) != null) Line($"(let 0 {given.Name} {Value(given.Type)} {Zero(given.Type)})");
        if (scene != null)
        {
            var asked = new List<string>();
            line = On(where);
            Answered(asked, $"{Ops.SceneName} 0 () ()", scene.Name);
            foreach (string one in asked) Line(one);
        }
        Opened(method.OriginalDefinition);
        // A constructor first gives the fields their own values, where they are declared.
        if (method.MethodKind == MethodKind.Constructor && own)
        {
            line = On(handed!.Syntax.GetLocation());
            Line($"(do {line} {Call(handed!, handed!.TargetMethod, null, handed.Arguments, "(local this)")})");
        }
        else if (method.MethodKind == MethodKind.Constructor && !chained)
        {
            foreach (string set in Initializers(method.ContainingType, "(local this)")) Line(set);
            line = On((handed?.Syntax ?? syntax).GetLocation());
            foreach (string above in Above(method, handed)) Line(above);
        }
        Statement(block);
        if (giving != null && method.ReturnsVoid) Line($"(return 0 {Given(null)})");
        depth--;
        Line(")");
        giving = null;
        resuming = null;
        if (pass != null)
        {
            Line($"(fn {Function(method)} entry (params{string.Concat(parameters.Select(p => " " + p))}) (returns)");
            Line($"  (do 0 (call {Function(method)}.stepped{string.Concat(parameters.Select(p => " " + Handing(p)))}))");
            foreach (IMethodSymbol each in passes)
            {
                current?.Calls.Add(each);
                Line($"  (do 0 (call {Function(each)}{(each.Parameters.Length > 0 ? $" (local {method.Parameters[0].Name})" : "")}))");
            }
            Line(")");
        }
    }

    void Statement(IOperation? op)
    {
        // What is written for a statement is that statement's, and after one inside it
        // (a loop's closing lines, say) its own again.
        int outer = line;
        if (op is not (null or IBlockOperation)) line = On(op.Syntax.GetLocation());
        Write(op);
        line = outer;
    }

    void Write(IOperation? op)
    {
        switch (op)
        {
            case null or IEmptyOperation:
                break;
            case IBlockOperation block:
                Opened(block);
                Following(block.Operations);
                break;
            case ILocalFunctionOperation within:
                Lift(within.Symbol);
                break;
            case IVariableDeclarationGroupOperation group:
                foreach (var declaration in group.Declarations)
                    foreach (var declarator in declaration.Declarators)
                    {
                        IOperation? start = declarator.Initializer?.Value ?? declaration.Initializer?.Value;
                        if (declarator.Symbol.RefKind == RefKind.None && IsBundle(declarator.Symbol.Type))
                        {
                            Make(group, declarator.Symbol, start);
                            continue;
                        }
                        if (declarator.Symbol.RefKind != RefKind.None)
                        {
                            Line(ChosenLocal(declarator.Symbol, start) ?? RefLocal(group, declarator.Symbol, start));
                            continue;
                        }
                        if (IsColumns(declarator.Symbol.Type))
                        {
                            if (!Alias(declarator.Symbol, start)) Refuse(group, NotAlias);
                            continue;
                        }
                        string type = Value(declarator.Symbol.Type) ?? Refuse(group, $"a local of type {Spoken(declarator.Symbol.Type)}");
                        string first = start == null ? (type == "()" ? "()" : Zero(declarator.Symbol.Type)) : Expression(start);
                        Line(Let(declarator.Symbol, type, first));
                    }
                break;
            // A job's `await` (`lib/Job.cs`): of a wait, as a coroutine's `yield return` of it; of a
            // job, stopping only when it has not ended (`Awaits.Holds` says so and what it waits for).
            case IExpressionStatementOperation { Operation: IAwaitOperation awaited } when resuming is { Job: true }:
                int awaitAt = resuming.Yields.FindIndex(y => y == awaited.Syntax) + 1;
                if (!IsJob(awaited.Operation.Type))
                {
                    Line($"(do {line} (call coroutine.yield (i32 {awaitAt}) {Waiting(awaited.Operation)}))");
                    break;
                }
                IMethodSymbol holds = Lib("Awaits")!.GetMembers("Holds").OfType<IMethodSymbol>().First();
                current?.Calls.Add(holds);
                Line($"(if {line} (call {Function(holds)} {Expression(awaited.Operation)})");
                Line($" ((do {line} (call coroutine.yield (i32 {awaitAt}) (f32 0x7f800000))))");
                Line(" ())");
                break;
            // A `return` in a job ends it, as a coroutine's `yield break` does.
            case IReturnOperation { Kind: OperationKind.Return, ReturnedValue: null } when resuming is { Job: true }:
                Line($"(do {line} (call coroutine.break))");
                break;
            case IExpressionStatementOperation { Operation: IInvocationOperation looped } when IsParallel(looped.TargetMethod):
                Parallel(looped);
                break;
            case IExpressionStatementOperation statement:
                Effect(statement.Operation);
                break;
            // `lock (o)`: a step runs on one thread, so no one else holds `o`. It is worked out
            // once and stops the step where it is null, as .NET throws there; then the body.
            case ILockOperation locked when Value(locked.LockedValue.Type) is string held && !locked.LockedValue.Type!.IsValueType:
                Line($"(let {line} {Temp("lock")} {held} (nonnull {Expression(locked.LockedValue)}))");
                Statement(locked.Body);
                break;
            case IConditionalOperation branch:
                Line($"(if {line} {Expression(branch.Condition)}");
                Line(" (");
                Block(branch.WhenTrue);
                Line(" )");
                Line(" (");
                Block(branch.WhenFalse);
                Line(" ))");
                break;
            case IWhileLoopOperation loop when loop.ConditionIsTop && !loop.ConditionIsUntil && loop.Condition != null:
                Line($"(while {line} {Expression(loop.Condition)}");
                loops++;
                Block(loop.Body);
                loops--;
                Line(")");
                break;
            case IForLoopOperation loop:
                For(loop);
                break;
            // A coroutine's `yield return` and `yield break` (`fusion/resume.rs` lowers them).
            case IReturnOperation { Kind: OperationKind.YieldReturn } given when resuming != null:
                Line($"(do {line} (call coroutine.yield (i32 {resuming.Yields.FindIndex(y => y == given.Syntax) + 1}) {Waiting(given.ReturnedValue)}))");
                break;
            case IReturnOperation { Kind: OperationKind.YieldBreak } when resuming != null:
                Line($"(do {line} (call coroutine.break))");
                break;
            // A `return` in a `Parallel` loop's body ends its iteration (`Fusion.Parallel.cs`).
            case IReturnOperation back when Returned(back):
                break;
            // Out of a `try` with a `finally`: the `finally` first (`Fusion.Flow.cs`).
            case IReturnOperation or IBranchOperation when Leaving(op):
                break;
            case IReturnOperation { ReturnedValue: null }:
                Line(giving == null ? $"(return {line})" : $"(return {line} {Given(null)})");
                break;
            case IReturnOperation { ReturnedValue: IOperation place } when putting != null:
                Line($"(set {line} {Place(place, false)} (local put.value))");
                Line($"(return {line})");
                break;
            case IReturnOperation { ReturnedValue: IOperation returned } when writing is IMethodSymbol by && Addressed(by):
                Line($"(return {line} {GivenPlace(returned)})");
                break;
            case IReturnOperation { ReturnedValue: IOperation returned }:
                Line($"(return {line} {(giving == null ? Expression(returned) : Given(Expression(returned)))})");
                break;
            case IBranchOperation { BranchKind: BranchKind.Break } when loops > 0:
                Line($"(break {line})");
                break;
            // In a `for`, the step at the bottom still runs: the loop's own form says so.
            case IBranchOperation { BranchKind: BranchKind.Continue } when loops > 0:
                Line($"(continue {line})");
                break;
            default:
                if (!Further(op)) Refuse(op, Named(op));
                break;
        }
    }

    void Block(IOperation? op)
    {
        depth++;
        Statement(op);
        depth--;
    }

    void For(IForLoopOperation loop)
    {
        Opened(loop);
        if (!plain && Counted(loop, out ILocalSymbol? counter, out IOperation? from, out IOperation? to))
        {
            Line($"(for {line} {counter!.Name} {Expression(from!)} {Expression(to!)}");
            loops++;
            Block(loop.Body);
            loops--;
            Line(")");
            return;
        }
        Line($"(loop {line}");
        Line(" (");
        depth++;
        foreach (IOperation before in loop.Before) Statement(before);
        depth--;
        Line(" )");
        Line($" ({(loop.Condition == null ? "" : Expression(loop.Condition))})");
        Line(" (");
        depth++;
        foreach (IOperation after in loop.AtLoopBottom) Statement(after);
        depth--;
        Line(" )");
        loops++;
        Block(loop.Body);
        loops--;
        Line(")");
    }

    void Effect(IOperation op)
    {
        if (KeyedSet(op) || BoundSet(op) || ChosenSet(op) || CodedSet(op)) return;
        switch (op)
        {
            // An element of an array or a list, or an object's field, given what could change
            // something: C# works the value out before it finds the array or the object null
            // or the index past the end, so the value is kept first (`Fusion.Sound.cs`).
            case ISimpleAssignmentOperation { IsRef: false } assignment when !Idle(assignment.Value) && Late(assignment.Target) && Aside(assignment.Target) is string late:
                var first = new List<string>();
                string given = Kept(assignment.Value, first);
                Line(first[0]);
                Line($"(set {line} {late} {given})");
                break;
            // What the script keeps given a whole new value (`s = new GameState { ... }`): the
            // value worked out first, as C# does, then each field written in its turn.
            case ISimpleAssignmentOperation { IsRef: false, Target: IParameterReferenceOperation { Parameter: { RefKind: RefKind.Ref } kept } } whole when IsState(kept.Type):
                // Each field a local of its own, zero, then what the initializer gives in the
                // order written: what is kept is read as it was until every value is made.
                var news = new Dictionary<string, string>();
                foreach (IFieldSymbol field in Fields(kept.Type))
                {
                    string type = Value(field.Type) ?? Refuse(whole, $"giving what the script keeps a new value with a `{field.Type.ToDisplayString()}` in it");
                    news[field.Name] = Temp("kept");
                    Line($"(let {line} {news[field.Name]} {type} {Zero(field.Type)})");
                }
                switch (whole.Value)
                {
                    case IDefaultValueOperation:
                        break;
                    case IObjectCreationOperation { Arguments.Length: 0 } fresh:
                        foreach (IOperation each in fresh.Initializer?.Initializers ?? System.Collections.Immutable.ImmutableArray<IOperation>.Empty)
                            if (each is ISimpleAssignmentOperation { Target: IMemberReferenceOperation { Member: IFieldSymbol to, Instance: IInstanceReferenceOperation } } set && news.TryGetValue(to.Name, out string? into))
                                Line($"(set {line} (local {into}) {Expression(set.Value)})");
                            else Refuse(each, "this way of giving what the script keeps a new value");
                        break;
                    default:
                        Refuse(whole.Value, "giving what the script keeps a value other than `new` with fields named, or `default`");
                        break;
                }
                foreach (IFieldSymbol field in Fields(kept.Type))
                    Line($"(set {line} (kept {kept.Name} {field.Name}) (local {news[field.Name]}))");
                break;
            case ISimpleAssignmentOperation { IsRef: false } assignment:
                Line($"(set {line} {Place(assignment.Target, Stirring(assignment.Target))} {Expression(assignment.Value)})");
                break;
            case ICompoundAssignmentOperation { IsChecked: true }:
            case IIncrementOrDecrementOperation { IsChecked: true }:
                Refuse(op, Checked);
                break;
            // `text += more`: the two joined, as `text = text + more` is, the place found once.
            case ICompoundAssignmentOperation { OperatorKind: BinaryOperatorKind.Add } joined when joined.InConversion.IsIdentity && joined.OutConversion.IsIdentity && IsText(joined.Target.Type) && IsText(joined.Type):
                string text = Place(joined.Target, true);
                Line($"(set {line} {text} (call frost.text.concat {text} {AsText(joined.Value)}))");
                break;
            case ICompoundAssignmentOperation compound when compound.InConversion.IsIdentity && compound.OutConversion.IsIdentity && compound.OperatorMethod == null:
                string target = Place(compound.Target, true);
                Line($"(set {line} {target} {Binary(compound, compound.OperatorKind, compound.Target.Type, target, Expression(compound.Value))})");
                break;
            // `v += w` of vectors, the place found once.
            case ICompoundAssignmentOperation { OperatorMethod: IMethodSymbol by } lanes when LaneKind(by.ContainingType) is string vector:
                string place = Place(lanes.Target, true);
                Line($"(set {line} {place} {LanesBinary(lanes, lanes.OperatorKind, vector, lanes.Target, lanes.Value, place)})");
                break;
            // `a += b` of an operator the script writes: the place found once, then `a + b`.
            case ICompoundAssignmentOperation { OperatorMethod: IMethodSymbol by, IsLifted: false } written when written.InConversion.IsIdentity && written.OutConversion.IsIdentity && Operator(by) is string function:
                string operated = Place(written.Target, true);
                Line($"(set {line} {operated} (call {function} {operated} {Expression(written.Value)}))");
                break;
            case IInvocationOperation call:
                Line($"(do {line} {Expression(call)})");
                break;
            case IThrowOperation thrown:
                Line(Throw(thrown));
                break;
            case IDeconstructionAssignmentOperation apart:
                Apart(apart);
                break;
            case IConditionalAccessOperation access when Accessed(access):
                break;
            case IIncrementOrDecrementOperation step when step.OperatorMethod == null:
                var kind = step.Kind == OperationKind.Increment ? BinaryOperatorKind.Add : BinaryOperatorKind.Subtract;
                string stepped = Place(step.Target, true);
                if (Number(step.Target.Type) == "char")
                {
                    // A `char` goes up and down as the whole number under it, and wraps at 65,536.
                    Line($"(set {line} {stepped} (conv i32 char (bin {(kind == BinaryOperatorKind.Add ? "add" : "sub")} i32 (conv char i32 {stepped}) (i32 1))))");
                    break;
                }
                string one = Number(step.Target.Type) switch { "i32" => "(i32 1)", "u32" => "(u32 1)", "i64" => "(i64 1)", "u64" => "(u64 1)", "f32" => Literal(1f, "f32"), _ => Literal(1.0, "f64") };
                Line($"(set {line} {stepped} {Binary(step, kind, step.Target.Type, stepped, one)})");
                break;
            default:
                Refuse(op, Named(op));
                break;
        }
    }

    // Something that can be written to. `twice` is for `+=` and `++`, which read it too: a
    // row that is not simply a name or a number is then worked out once and set aside, as
    // C# works it out once.
    string Place(IOperation op, bool twice)
    {
        if (ChosenPlace(op, twice) is string refused) return refused;
        // An element counted from the end is read (`Fusion.Reach.cs`), not written.
        if (op is IImplicitIndexerReferenceOperation || op is IArrayElementReferenceOperation { Indices: { Length: 1 } ends } && ends[0] is IUnaryOperation { OperatorKind: UnaryOperatorKind.Hat })
            return Refuse(op, "writing to an element counted from the end (`a[^1]` is read, and written as `a[a.Length - 1]`)");
        if (op is not (ILocalReferenceOperation or IPropertyReferenceOperation or IFieldReferenceOperation or IParameterReferenceOperation or IArrayElementReferenceOperation or IInstanceReferenceOperation)) return Refuse(op, "writing to this");
        // A virtual property: its setter is chosen while the step runs. One with no setter is
        // written only where its class makes an object, to its own field, as C# does.
        if (op is IPropertyReferenceOperation { Property: var virtually, Instance: IOperation holder } && Overridable(virtually))
            return virtually.SetMethod != null || !Automatic(virtually) || !IsObject(holder.Type) ? Refuse(op, "writing a virtual property (which property runs is chosen while the step runs)")
                : twice ? $"(field {Once(holder)} {virtually.Name})" : $"(field {Expression(holder)} {virtually.Name})";
        // A struct's own method is given the struct's value, and gives its new value back
        // only when it is one that changes it.
        for (IOperation? root = op; root != null; root = (root as IMemberReferenceOperation)?.Instance)
            if (root is IInstanceReferenceOperation && IsValue(root.Type) && !(giving != null && Changes(giving))) return Refuse(op, "a struct's method that changes the struct");
        if (op is IInstanceReferenceOperation && !IsValue(op.Type)) return Refuse(op, "writing to this");
        for (IOperation? root = op; root != null; root = (root as IMemberReferenceOperation)?.Instance)
        {
            // What an object, a list or an array in a bundle holds is the caller's too.
            if (root != op && InArena(root.Type)) break;
            if (BundleField(root, out IOperation bundle, out _) && !IsColumns(root.Type)
                && (bundle is IInstanceReferenceOperation && making == null || bundle is IParameterReferenceOperation { Parameter: { RefKind: RefKind.Ref } })) return Refuse(op, HandedNumber);
        }
        if (op is IArrayElementReferenceOperation { Indices.Length: 2 } grid && IsGrid(grid.ArrayReference.Type)) return GridPlace(grid, twice);
        // A property with code of its own to write it: its `set` is a method, not a place.
        if (op is IPropertyReferenceOperation { Property: { IsIndexer: false } written } && Owned.Sourced(written) && !Automatic(written) && !IsColumns(written.ContainingType))
            return Refuse(op, "writing a property that has code of its own (`set`)");
        // An element read and written (`+=`, `++`): what finds it is worked out once.
        if (twice && Aside(op) is string once) return once;
        if (twice && op is IPropertyReferenceOperation { Property: { IsIndexer: true }, Instance: IFieldReferenceOperation { Instance: IOperation owner } column } element
            && Part(owner) is string part && element.Arguments[0].Value is IOperation row
            && (row is not (ILocalReferenceOperation or IParameterReferenceOperation) || Stirred(row)) && !row.ConstantValue.HasValue)
        {
            string aside = "row." + (++rows).ToString(CultureInfo.InvariantCulture);
            Hold($"(let {line} {aside} i32 {Expression(row)})");
            return $"(at {part} {column.Field.Name} (local {aside}))";
        }
        return Expression(op);
    }

    string Expression(IOperation op)
    {
        if (op.ConstantValue.HasValue && Number(op.Type) is string constant) return Literal(op.ConstantValue.Value!, constant);
        if ((Threw(op) ?? Linq(op) ?? KeptDelegate(op) ?? NoneDelegate(op) ?? Boxed(op) ?? Reached(op) ?? Library(op) ?? Bound(op) ?? Texts(op) ?? Keyed(op) ?? Tables(op) ?? Sorted(op) ?? Lanes(op) ?? Grids(op)) is string special) return special;
        if (op is IFieldReferenceOperation { Field: var settled0 } && Fixed(settled0) == null && Static(op) is string kept) return kept;
        switch (op)
        {
            case IParenthesizedOperation inner:
                return Expression(inner.Operand);
            // A bundle is no value: it is its parts and its numbers, each by name.
            case ILocalReferenceOperation { Local: { RefKind: RefKind.None } } bundle when IsBundle(bundle.Type):
                return Refuse(op, NotMade);
            case IFieldReferenceOperation or IPropertyReferenceOperation when BundleField(op, out IOperation holder, out string number) && !IsColumns(op.Type) && Value(op.Type) != null && Bundle(holder) is string bundle:
                return $"(local {bundle}.{number})";
            case IFieldReferenceOperation { Field: var settled } when Fixed(settled) is string folded:
                return folded;
            case ILocalReferenceOperation local when chosen.TryGetValue(local.Local, out var how):
                return $"(call {how.Function}{how.Given})";
            case ILocalReferenceOperation local:
                return $"(local {local.Local.Name})";
            case IParameterReferenceOperation parameter when Value(parameter.Type) != null && (parameter.Parameter.RefKind is RefKind.None or RefKind.Out or RefKind.In || Handed(parameter.Parameter)):
                return $"(local {Stands(parameter.Parameter)})";
            // One of .NET's methods the engine has its own of: the engine's, as on every route
            // (`Handles.cs`, `Redirects`); not in the engine's own files, whose method calls .NET's.
            case IInvocationOperation call when !written && Bindings.Redirected(call.TargetMethod) is string to
                && model.Compilation.GetTypeByMetadataName(to)?.GetMembers(call.TargetMethod.Name).OfType<IMethodSymbol>()
                    .FirstOrDefault(own => own.Parameters.Select(p => p.Type).SequenceEqual(call.TargetMethod.Parameters.Select(p => p.Type), SymbolEqualityComparer.Default)) is IMethodSymbol own
                && IsFusion(own.ContainingType):
                return Call(op, own, null, call.Arguments);
            // `Coroutine.Next`: the coroutine's own `next`, by its class (`fusion/resume.rs`).
            case IInvocationOperation { TargetMethod: { Name: "Next" } next } call when (IsCoroutines(next.ContainingType) || IsAwaits(next.ContainingType)) && call.Arguments.Length == 1:
                return $"(call coroutine.next {Expression(call.Arguments[0].Value)})";
            // A call of a method of the script's own: of a `[FusionCompile]` class, or of any
            // class when every method is tried. What it is given is worked out in the order written.
            // A call of a job makes its frame and starts it (`Awaits.Start`, `lib/Job.cs`).
            case IInvocationOperation call when IsJobMethod(call.TargetMethod) && Lib("Awaits")?.GetMembers("Start").OfType<IMethodSymbol>().FirstOrDefault() is IMethodSymbol starts:
                current?.Calls.Add(starts);
                return $"(call {Function(starts)} {Call(op, call.TargetMethod, call.Instance, call.Arguments)})";
            case IInvocationOperation call when Ours(call.TargetMethod) && !IsEngine(call.TargetMethod):
                return Call(op, call.TargetMethod, call.Instance, call.Arguments);
            // What the engine carries out: its library's calls and its own maths (`Fusion.Engine.cs`).
            case IInvocationOperation asked when Engine(asked) is string answered:
                return answered;
            // The maths every machine computes to the last bit; the rest of `System.Math` is
            // the system's own and differs from one system to the next.
            case IInvocationOperation { Instance: null } exact when Exact(exact.TargetMethod) is string function && exact.Arguments.All(a => a.ArgumentKind == ArgumentKind.Explicit):
                return $"({function}{string.Concat(exact.Arguments.Select(a => " " + Expression(a.Value)))})";
            // `new T { A = ..., B = ... }` of one of the script's structs: every field named or zero.
            case IObjectCreationOperation { Arguments: { Length: 0 } } made when IsValue(made.Type) && Value(made.Type) != null && (made.Constructor?.IsImplicitlyDeclared ?? true):
                var set = new Dictionary<string, string>();
                var filled = made.Initializer?.Initializers ?? ImmutableArray<IOperation>.Empty;
                // Written in another order than the fields', each value is worked out where
                // it is written and kept, when one could stop the step or change something.
                var order = filled.Select(each => (each as ISimpleAssignmentOperation)?.Target is IFieldReferenceOperation at ? Fields(made.Type).ToList().FindIndex(f => SymbolEqualityComparer.Default.Equals(f, at.Field)) : -1).ToList();
                bool aside = !order.SequenceEqual(order.OrderBy(at => at)) && filled.Any(each => each is ISimpleAssignmentOperation { Value: var given } && !Idle(given));
                var first = new List<string>();
                foreach (IOperation each in filled)
                {
                    if (each is ISimpleAssignmentOperation { Target: IFieldReferenceOperation { Instance: IInstanceReferenceOperation } named } assignment)
                        set[named.Field.Name] = aside ? Kept(assignment.Value, first) : Expression(assignment.Value);
                    else return Refuse(each, "this way of filling a struct");
                }
                string whole = $"(new {Spelled(made.Type!)}{string.Concat(Fields(made.Type).Select(f => $" ({f.Name} {(set.TryGetValue(f.Name, out string? value) ? value : Zero(f.Type))})"))})";
                return aside ? $"(seq {Spelled(made.Type!)} ({string.Join(" ", first)}) {whole})" : whole;
            // `new Vec3(1, 4, -1)` of a record struct that is what it is given and nothing more.
            case IObjectCreationOperation { Initializer: null } given when Recorded(given) is string recorded:
                return recorded;
            case IDefaultValueOperation zero when Value(zero.Type) != null:
                return Zero(zero.Type!);
            // `Pair q = default;`: the bare word takes its type from where it is put.
            case IConversionOperation { Operand: IDefaultValueOperation, OperatorMethod: null } typed when Value(typed.Type) != null:
                return Zero(typed.Type!);
            // A field of one of the script's structs, held in a local, a parameter or another such field.
            case IFieldReferenceOperation { Instance: IOperation holder, Field: { IsStatic: false } } part when IsValue(holder.Type) || holder.Type is { IsTupleType: true }:
                return $"(field {Expression(holder)} {part.Field.CorrespondingTupleField?.Name ?? FieldName(part.Field)})";
            // The struct a method of its own was called on.
            case IInstanceReferenceOperation self when IsValue(self.Type):
                return "(local this)";
            case IConversionOperation { IsChecked: true }:
            case IBinaryOperation { IsChecked: true }:
            case IUnaryOperation { IsChecked: true }:
                return Refuse(op, Checked);
            case IConversionOperation { OperatorMethod: IMethodSymbol by } turned when Turned(turned, by) is string changed:
                return changed;
            case IConversionOperation small when small.OperatorMethod == null && Small(small.Type) && Number(small.Operand.Type) is "f32" or "f64" or "i64" or "u64":
                // .NET stops at 255 where an `int` cut to a `byte` wraps: only the second is here.
                return Refuse(op, "a float or a `long` turned straight into a `byte` (write `(byte)(int)` of it)");
            case IConversionOperation unit when unit.OperatorMethod == null && Number(unit.Type) == "char" && Number(unit.Operand.Type) is "f32" or "f64" or "i64" or "u64":
                // As for a `byte`: what .NET makes of a float out of range differs.
                return Refuse(op, "a float or a `long` turned straight into a `char` (write `(char)(int)` of it)");
            case IConversionOperation single when single.OperatorMethod == null && Number(single.Type) == "f32" && Number(single.Operand.Type) is "i64" or "u64":
                // Rounded once or twice on the way, by the machine: through a `double` it is twice everywhere.
                return Refuse(op, "a `long` turned straight into a `float` (write `(float)(double)` of it)");
            case IConversionOperation narrowed when narrowed.OperatorMethod == null && Small(narrowed.Type) && narrowed.Operand.Type?.SpecialType != SpecialType.System_Byte && Number(narrowed.Operand.Type) is "i32" or "u32":
                // A `byte` is kept as a `uint` that never passes 255.
                return $"(bin and u32 {(Number(narrowed.Operand.Type) == "i32" ? $"(conv i32 u32 {Expression(narrowed.Operand)})" : Expression(narrowed.Operand))} (u32 255))";
            case IConversionOperation conversion when conversion.OperatorMethod == null && Number(conversion.Type) is string to && Number(conversion.Operand.Type) is string from:
                // A float to an `int` or a `uint` goes towards zero and stops at the nearest
                // end, and what is not a number is 0: what .NET 10 and .NET 11 both did where
                // it was measured (arm64). The two differ for `byte` and `short`, which wrap
                // on 10 and stop at the end on 11, and which Fusion has not. Not settled here.
                return from == to ? Expression(conversion.Operand) : $"(conv {from} {to} {Expression(conversion.Operand)})";
            case IBinaryOperation compared when Compared(compared) is string same:
                return same;
            // An operator the script writes (`a - b` of two `Vector3`s): a call of its method,
            // each side worked out first, in the order written, as C# calls it.
            case IBinaryOperation { OperatorMethod: IMethodSymbol by, IsLifted: false } written when Operator(by) is string function:
                return $"(call {function} {Expression(written.LeftOperand)} {Expression(written.RightOperand)})";
            case IUnaryOperation { OperatorMethod: IMethodSymbol by, IsLifted: false } written when Operator(by) is string function:
                return $"(call {function} {Expression(written.Operand)})";
            // A nullable compared with none is whether it has a value, and C# calls no operator
            // for it (`Further`); one of the script's own on two nullables is refused.
            case IBinaryOperation { OperatorMethod: not null, IsLifted: true } lifted when !(lifted.OperatorKind is BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals && Absent(lifted.RightOperand)):
            case IUnaryOperation { OperatorMethod: not null, IsLifted: true }:
                return Refuse(op, "an operator of the script's own on nullables (C# calls it only when each side has a value)");
            case IBinaryOperation binary when binary.OperatorMethod == null && (Number(binary.LeftOperand.Type) != null || !auto):
                return Binary(binary, binary.OperatorKind, binary.LeftOperand.Type, Expression(binary.LeftOperand), Expression(binary.RightOperand));
            case IUnaryOperation { OperatorKind: UnaryOperatorKind.Minus, OperatorMethod: null } minus when Number(minus.Type) != null && Number(minus.Type) != "bool":
                return $"(neg {Number(minus.Type)} {Expression(minus.Operand)})";
            case IUnaryOperation { OperatorKind: UnaryOperatorKind.Plus, OperatorMethod: null } plus when Number(plus.Type) != null:
                return Expression(plus.Operand);
            case IUnaryOperation { OperatorKind: UnaryOperatorKind.BitwiseNegation, OperatorMethod: null } flipped when Number(flipped.Type) is "i32" or "u32" or "i64" or "u64":
                return Cut(flipped.Type, $"(bitnot {Number(flipped.Type)} {Expression(flipped.Operand)})");
            case IUnaryOperation { OperatorKind: UnaryOperatorKind.Not, OperatorMethod: null } not when Number(not.Type) == "bool":
                return $"(not bool {Expression(not.Operand)})";
            case IConditionalOperation { IsRef: false } choice when choice.WhenFalse != null && Value(choice.Type) is string chosen:
                return $"(if {chosen} {Expression(choice.Condition)} {Expression(choice.WhenTrue)} {Expression(choice.WhenFalse)})";
            // `body.X[i]` and `body.X.Length`: a column of a component.
            case IPropertyReferenceOperation { Instance: IFieldReferenceOperation { Instance: IOperation owner } column } element when Part(owner) is string part:
                if (element.Property.Name == "Length") return Own(column.Field) ? $"(len {part} {column.Field.Name})" : $"(rows {part})";
                if (element.Property.IsIndexer) return $"(at {part} {column.Field.Name} {Expression(element.Arguments[0].Value)})";
                return Refuse(op, $"`{element.Property.Name}` of a column");
            case IFieldReferenceOperation { Instance: IOperation owner } field when field.Field.Name == "Rows" && Part(owner) is string part:
                return $"(rows {part})";
            // `Thing.None`: no thing, which is all zeros.
            case IPropertyReferenceOperation { Instance: null, Property: { Name: "None", ContainingType: { Name: "Thing", ContainingNamespace: { Name: "Coldwave" } } } } none:
                Uses((INamedTypeSymbol)none.Type!);
                return Zero(none.Type!);
            case IFieldReferenceOperation { Instance: IParameterReferenceOperation owner } field when IsState(owner.Type):
                return $"(kept {owner.Parameter.Name} {field.Field.Name})";
            default:
                return Further(op, out string? more) ? more! : Refuse(op, Named(op));
        }
    }
}
