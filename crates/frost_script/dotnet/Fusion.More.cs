// Fusion, every method tried: with `auto`, a class needs no mark. Each method of the script
// is walked on its own and has a verdict: compiled, or the first thing it has that is
// outside Fusion, with its line. A method that calls one that did not compile did not
// compile either. Here too: the shapes C# makes of other types (a tuple, a nullable, what
// a method gives back through `out`), and the calls of the script's own methods.
// See `Fusion.Walk.cs`.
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
    /// One method of the script: its trees, and what it has outside Fusion if anything.
    public sealed class Verdict
    {
        public readonly IMethodSymbol Method;
        public readonly string Function;
        public readonly bool Marked;
        public readonly Location Where;
        public string Text = "";
        public readonly List<(Location Where, string What)> Refusals = new List<(Location, string)>();
        /// The script's own methods it calls.
        public readonly HashSet<IMethodSymbol> Calls = new HashSet<IMethodSymbol>(SymbolEqualityComparer.Default);
        /// Whether its trees are in `Code`. Settled by `Finish`.
        public bool Compiled = true;
        /// For one that did not compile only because of what it calls: that method.
        public IMethodSymbol? Through;
        /// Whether it can be called alone from outside: it is static, or the method of a struct that holds nothing a step made, and takes and gives only numbers and structs of them.
        public bool Alone;
        /// Whether it is a class's beginning (`Fusion.Statics.cs`), which no script names.
        public bool Beginning;
        /// Whether its trees are left out because nothing reaches it: a method of the engine's
        /// own library that no method of the script's calls. Settled by `Finish`.
        public bool Spare;
        public Verdict(IMethodSymbol method, string function, bool marked, Location where) => (Method, Function, Marked, Where) = (method, function, marked, where);
    }

    /// Every method walked, in the order met.
    public readonly List<Verdict> Verdicts = new List<Verdict>();
    Verdict? current;
    // The method being written, when it gives something back through `out`.
    IMethodSymbol? giving;
    // The structs made of types that are not the script's structs, by name: the line that declares each.
    readonly Dictionary<string, string> shapes = new Dictionary<string, string>();
    int temps;

    string Temp(string what) => what + "." + (++temps).ToString(CultureInfo.InvariantCulture);

    // A method the walk writes trees for: of a marked class, or of any of the script's when all are tried.
    bool Ours(IMethodSymbol method) => method.MethodKind == MethodKind.DelegateInvoke ? false : IsFusion(method.ContainingType) || IsFace(method.ContainingType)
        || (auto && Owned.Games(method));

    // The function of an operator the script writes, a static method of its own that takes
    // and gives values; none for any other, which is refused where it is written.
    string? Operator(IMethodSymbol method)
    {
        if (!Ours(method) || IsEngine(method) || Generic(method) || method.Parameters.Any(p => p.RefKind != RefKind.None || Value(p.Type) == null) || Value(method.ReturnType) == null) return null;
        current?.Calls.Add(method.OriginalDefinition);
        return Function(method);
    }

    // Without the mark, a method compiles only if all it calls does: found once all are walked.
    void Settle()
    {
        if (!auto) return;
        var by = new Dictionary<IMethodSymbol, Verdict>(SymbolEqualityComparer.Default);
        foreach (Verdict one in Verdicts) by[one.Method] = one;
        foreach (Verdict one in Verdicts) one.Compiled = one.Refusals.Count == 0;
        for (bool more = true; more;)
        {
            more = false;
            foreach (Verdict one in Verdicts.Where(v => v.Compiled))
                foreach (IMethodSymbol called in one.Calls)
                {
                    if (by.TryGetValue(called, out Verdict? callee) && callee.Compiled) continue;
                    (one.Compiled, one.Through, more) = (false, called, true);
                    break;
                }
        }
        foreach (Verdict one in Verdicts)
            one.Alone = one.Compiled && !one.Beginning && !Generic(one.Method) && !one.Method.Parameters.Any(p => IsColumns(p.Type) || IsBundle(p.Type) || IsState(p.Type) || Holds(p.Type)) && !Holds(one.Method.ReturnType)
                && one.Method.MethodKind != MethodKind.Constructor && (one.Method.IsStatic || (one.Method.ContainingType.TypeKind == TypeKind.Struct && !IsBundle(one.Method.ContainingType) && !Holds(one.Method.ContainingType)));
    }

    // The engine's own library (its static methods: `lib/Maths.cs`, `lib/Musl.cs`,
    // `lib/NumberBits.cs`) is in the trees where a method of the script's reaches it, through
    // however many of the library's own, and nowhere else: a script that asks no sine has
    // none. (Its classes and methods with type parameters are written for each use already,
    // `Fusion.Generic.cs`, `Fusion.Library.cs`.) Found once all are walked.
    void Spared()
    {
        bool library(Verdict one) => one.Method.IsStatic && !one.Beginning && one.Method.MethodKind == MethodKind.Ordinary
            && !one.Method.IsGenericMethod && !one.Method.ContainingType.IsGenericType && Owned.Written(one.Where.SourceTree);
        var by = Verdicts.ToLookup<Verdict, IMethodSymbol>(one => one.Method, SymbolEqualityComparer.Default);
        var reached = new HashSet<Verdict>(Verdicts.Where(one => !library(one)));
        var next = new Stack<Verdict>(reached);
        while (next.Count > 0)
            foreach (IMethodSymbol called in next.Pop().Calls)
                foreach (Verdict callee in by[called])
                    if (reached.Add(callee)) next.Push(callee);
        foreach (Verdict one in Verdicts.Where(one => !reached.Contains(one)))
        {
            one.Spare = true;
            // And the struct it gives its `out`s back in (`Outs`).
            shapes.Remove("R." + one.Function);
        }
    }

    void Unmarked(TypeDeclarationSyntax syntax)
    {
        foreach (MemberDeclarationSyntax member in syntax.Members)
        {
            switch (member)
            {
                case MethodDeclarationSyntax method when model.GetDeclaredSymbol(method) is IMethodSymbol { IsGenericMethod: false } declared && !IsEngine(declared):
                    Method(In(declared), method, method.Identifier.GetLocation(), false);
                    break;
                case OperatorDeclarationSyntax written when model.GetDeclaredSymbol(written) is IMethodSymbol operating:
                    Method(In(operating), written, written.OperatorToken.GetLocation(), false);
                    break;
                case ConstructorDeclarationSyntax made when model.GetDeclaredSymbol(made) is IMethodSymbol { IsStatic: false } constructor:
                    Method(In(constructor), made, made.Identifier.GetLocation(), false);
                    break;
                // A property worked out when read: a method by another name.
                case PropertyDeclarationSyntax property when model.GetDeclaredSymbol(property) is IPropertySymbol { GetMethod: IMethodSymbol getter }:
                    SyntaxNode? body = (SyntaxNode?)property.ExpressionBody
                        ?? property.AccessorList?.Accessors.Where(a => a.Keyword.Text == "get").Select(a => (SyntaxNode?)a.Body ?? a.ExpressionBody).FirstOrDefault();
                    if (body != null) Method(In(getter), body, property.Identifier.GetLocation(), false);
                    break;
            }
        }
    }

    // Whether a struct of the script is made of values all the way down.
    readonly Dictionary<ITypeSymbol, bool> sound = new Dictionary<ITypeSymbol, bool>(SymbolEqualityComparer.Default);
    bool Sound(ITypeSymbol type)
    {
        type = Bind(type)!;
        if (sound.TryGetValue(type, out bool known)) return known;
        // An object holds others by their address, so a class may name itself.
        sound[type] = type.TypeKind == TypeKind.Class;
        return sound[type] = (IsObject(type) ? ObjectFields(type) : Fields(type)).All(f => Value(f.Type) != null);
    }

    // A tuple is a struct of its items, and a nullable a struct of whether it has a value
    // and the value: each named after what it is made of.
    string? Shape(ITypeSymbol type)
    {
        if (Bind(type) is not INamedTypeSymbol named) return null;
        if (named.TypeKind == TypeKind.Delegate) return Delegate(named);
        type = named;
        bool nullable = named.ConstructedFrom.SpecialType == SpecialType.System_Nullable_T;
        if (!nullable && !named.IsTupleType) return null;
        var parts = Parts(type).Select(p => (p.Name, Type: Value(p.Type))).ToList();
        if (parts.Any(p => p.Type == null)) return null;
        string name = Closed(nullable ? "N." + parts[1].Type : $"T{parts.Count}." + string.Join(".", parts.Select(p => p.Type)));
        if (!shapes.ContainsKey(name)) shapes[name] = $"(struct {name}{string.Concat(parts.Select(p => $" ({p.Name} {p.Type})"))})";
        return name;
    }

    // A tuple's or a nullable's name, which ends with its last item's: closed by a `.` when
    // that is an array, a span, a list or a `ref`, which the trees would read it as.
    static string Closed(string name) => name.EndsWith(']') || name.EndsWith('&') ? name + "." : name;

    // What a struct is made of, in order: a tuple's items, a nullable's two, a struct's fields.
    IEnumerable<(string Name, ITypeSymbol Type)> Parts(ITypeSymbol type)
    {
        type = Bind(type)!;
        if (type is INamedTypeSymbol { ConstructedFrom: { SpecialType: SpecialType.System_Nullable_T } } maybe)
            return new[] { ("Has", (ITypeSymbol)model.Compilation.GetSpecialType(SpecialType.System_Boolean)), ("Value", maybe.TypeArguments[0]) };
        if (type is INamedTypeSymbol { IsTupleType: true } tuple)
            return tuple.TupleElements.Select((item, at) => ("Item" + (at + 1).ToString(CultureInfo.InvariantCulture), item.Type));
        return Fields(type).Select(f => (FieldName(f), f.Type));
    }

    // A parameter whose value goes back beside what the method returns: an `out`, and a
    // value handed by `ref` (given in, given back).
    bool Gives(IParameterSymbol parameter) => (parameter.RefKind == RefKind.Out && Value(parameter.Type) != null) || Handed(parameter);
    bool Handed(IParameterSymbol parameter) => parameter.RefKind == RefKind.Ref && !IsState(parameter.Type) && !IsColumns(parameter.Type) && Value(parameter.Type) != null;

    static bool Nullable(ITypeSymbol? type) => Bind(type) is INamedTypeSymbol { ConstructedFrom: { SpecialType: SpecialType.System_Nullable_T } };

    // The struct a method with `out` gives back: `R` what it returns, then each `out` by its place.
    string Outs(IMethodSymbol method)
    {
        string name = "R." + Function(method);
        var parts = new List<string>();
        if (!method.ReturnsVoid) parts.Add($" (R {Value(method.ReturnType) ?? "()"})");
        if (Changes(method)) parts.Add($" (Self {Value(method.ContainingType) ?? "()"})");
        foreach (IParameterSymbol given in method.Parameters.Where(Gives))
            parts.Add($" (O{given.Ordinal} {Value(given.Type) ?? "()"})");
        // A method that takes or gives what Fusion has not is refused where it is declared, and
        // so is whatever calls it: its struct is never read, and is not written down.
        if (!shapes.ContainsKey(name) && !parts.Any(part => part.EndsWith(" ())"))) shapes[name] = $"(struct {name}{string.Concat(parts)})";
        return name;
    }

    // What the method being written gives back: what it returns, and its `out`s as they are now.
    string Given(string? returned)
    {
        IMethodSymbol method = giving!;
        var parts = new StringBuilder();
        if (returned != null) parts.Append($" (R {returned})");
        if (Changes(method)) parts.Append(" (Self (local this))");
        foreach (IParameterSymbol given in method.Parameters.Where(Gives))
            parts.Append($" (O{given.Ordinal} (local {given.Name}))");
        return $"(new {Outs(method)}{parts})";
    }

    // A call of one of the script's own methods. What it is given is worked out in the
    // order written, and handed over in the order the method takes it.
    // `on`, when given, is what a method of an object or a struct's constructor is called
    // on; a struct's constructor then gives the struct it made.
    string Call(IOperation op, IMethodSymbol method, IOperation? instance, ImmutableArray<IArgumentOperation> arguments, string? on = null)
    {
        method = BindMethod(method);
        // A call chosen while the step runs (`Fusion.Virtual.cs`): what it calls, and on what.
        var before = new List<string>();
        var after = new List<string>();
        bool ordered = Ordered(arguments);
        // C# works out what the call is on, then what it is given in the order written, finds
        // the place of each `out`, and only then reads a `ref` or a struct the call is on and
        // finds that an object is null. Where the order can show (`Fusion.Sound.cs`), every
        // value is worked out first and kept.
        bool waits = !method.IsStatic && on == null && instance != null && !IsBundle(instance.Type);
        // An object is found to be null after all it is given; a struct in a name, and a
        // name handed by `ref`, are read after all that could change them.
        bool nulls = waits && instance is not IInstanceReferenceOperation && Classy(instance!.Type);
        bool reads = (waits && IsValue(instance!.Type)) || arguments.Any(a => a.Parameter != null && (Handed(a.Parameter) || Looked(a)));
        bool kept = !ordered || arguments.Any(a => a.Parameter is { RefKind: RefKind.Out } && !QuietPlace(a.Value))
            || arguments.Any(a => a.Parameter != null && Handed(a.Parameter) && a.Value is not (ILocalReferenceOperation or IParameterReferenceOperation))
            || arguments.Any(a => Looked(a) && Mine(a.Value) == null && InElement(a.Value))
            || arguments.Any(a => a.Parameter is { RefKind: RefKind.None or RefKind.In } && !Looked(a) && (nulls || reads) && !Idle(a.Value));
        string? held = kept && nulls ? Kept(instance!, before) : null;
        var chosen = on == null ? Chosen(op, method, instance, held) : null;
        if (chosen is { Whole: string whole }) return before.Count == 0 ? whole : $"(seq {(method.ReturnsVoid ? "()" : Value(method.ReturnType) ?? "()")} ({string.Join(" ", before)}) {whole})";
        if (Generic(method)) Instance(method, op);
        if (chosen == null && !Nested(method)) current?.Calls.Add(Generic(method) ? method : method.OriginalDefinition);
        var given = new string[method.Parameters.Length];
        string self = "";
        // Where a struct whose method changes it is written back after the call.
        string? back = null;
        bool constructing = method.MethodKind == MethodKind.Constructor && IsValue(method.ContainingType);
        if (!method.IsStatic && !Nested(method))
        {
            if (on != null) self = " " + on;
            else if (chosen is { Self: string chosenSelf }) self = " " + chosenSelf;
            else if (Hands(instance) is string bundle) self = bundle;
            else if (instance != null && IsObject(instance.Type)) self = " " + (instance is IInstanceReferenceOperation ? "(local this)" : $"(nonnull {held ?? Expression(instance)})");
            else if (instance == null || !IsValue(instance.Type)) return Refuse(op, "calling a method of an object");
            else if (Changes(method))
            {
                // On a place that is not a name of the method's own, the call would change a
                // copy while the method reads the place itself, and .NET changes it where it is.
                IOperation root = instance;
                while (root is IFieldReferenceOperation { Instance: IOperation within } && IsValue(within.Type)) root = within;
                if (root is IFieldReferenceOperation { Field: { IsStatic: true } } || root is IFieldReferenceOperation { Instance: IOperation holder } && IsObject(holder.Type))
                    return Refuse(op, "a struct's method that changes the struct, called on a static field or an object's field (it would change a copy of it: take it into a local, call the method there, and put it back)");
                (string receiver, back) = Receiver(instance, before);
                self = " " + receiver;
            }
            // A struct in a name is read when the call is made; any other is worked out first.
            else self = " " + (kept && !Idle(instance) ? Kept(instance, before) : Expression(instance));
        }
        // Out of the method's own order, each value is worked out where it is written and
        // kept until the call; columns and what the script keeps are not values to keep so.
        if (!ordered && arguments.Any(a => a.Parameter is IParameterSymbol p && (p.RefKind == RefKind.Ref || Value(p.Type) == null)))
            return Refuse(op, "naming what a method is given out of its order");
        string made = Temp("call");
        // Whether a row of a column or a static field is handed by `ref`.
        bool placed = false;
        foreach (IArgumentOperation argument in arguments)
        {
            IParameterSymbol? to = argument.Parameter;
            // What a `params` array is given: the array itself, or the one C# makes of what
            // is written there, its items worked out in their turn. Any other `params` is refused.
            if (to == null || (to.IsParams && !(to.Type is IArrayTypeSymbol && argument.Value.Type is IArrayTypeSymbol))) return Refuse(op, "this way of calling");
            if (to.RefKind is RefKind.Ref or RefKind.In && IsState(to.Type) && argument.Value is IParameterReferenceOperation lent) given[to.Ordinal] = $" (ref {lent.Parameter.Name})";
            // The method's own columns, or a part of a bundle, handed on: a part may go more than
            // once, in a bundle and alone, as one memory under two names (docs/fusion-native.md,
            // "One part under two names").
            else if (to.RefKind == RefKind.None && IsColumns(to.Type) && Part(argument.Value) is string mine) given[to.Ordinal] = $" (cols {mine})";
            else if (to.RefKind != RefKind.Out && IsBundle(to.Type) && Hands(argument.Value) is string bundle) given[to.Ordinal] = bundle;
            // A value handed by `ref`: its value in, and what the method left in it back, so the
            // place must be the caller's own local, which nothing else can reach meanwhile.
            else if (Handed(to) && argument.Value is not (ILocalReferenceOperation or IParameterReferenceOperation))
            {
                // A row of a column or a static field nothing else can reach while the method
                // runs (`Fusion.Chosen.cs`): found first, read into the call, written after it.
                if (Aliased(method, argument.Value) is string why) return Refuse(argument, why);
                ISymbol what = HandedPlace(argument.Value)!.Value.What;
                string? path = KeptPath(argument.Value);
                if (path != null ? arguments.Count(a => a.Parameter != null && Handed(a.Parameter) && KeptPath(a.Value) is string at && Overlap(at, path)) > 1
                    : arguments.Count(a => a.Parameter != null && Handed(a.Parameter) && HandedPlace(a.Value) is var (other, _) && SymbolEqualityComparer.Default.Equals(other, what)) > 1)
                    return Refuse(argument, $"passing `{what.Name}` twice to one call, by `ref`");
                if (KeptPlace(argument.Value) is IParameterSymbol keeper
                    && arguments.Any(a => a.Value is IParameterReferenceOperation whole && SymbolEqualityComparer.Default.Equals(whole.Parameter, keeper)))
                    return Refuse(argument, $"passing `{what.Name}` by `ref` to a call that is handed what the script keeps too (the method is given the value and gives back what it left in it, which is .NET's result only when nothing else can reach the place while it runs)");
                string place = Temp("out");
                placed = true;
                before.Add($"(let {line} {place} {Value(to.Type)}& (ref {Expression(argument.Value)}))");
                given[to.Ordinal] = $" (local {place})";
                after.Add($"(set {line} (local {place}) (field (local {made}) O{to.Ordinal}))");
            }
            else if (Handed(to))
            {
                ISymbol? named = (argument.Value as ILocalReferenceOperation)?.Local ?? (ISymbol?)(argument.Value as IParameterReferenceOperation)?.Parameter;
                if (arguments.Count(a => a.Value is ILocalReferenceOperation l && SymbolEqualityComparer.Default.Equals(l.Local, named) || a.Value is IParameterReferenceOperation q && SymbolEqualityComparer.Default.Equals(q.Parameter, named)) > 1
                    || (KeptPath(argument.Value) is string bound && arguments.Count(a => a.Parameter != null && Handed(a.Parameter) && KeptPath(a.Value) is string at && Overlap(at, bound)) > 1))
                    return Refuse(argument, "passing one local twice to one call, by `ref`");
                given[to.Ordinal] = " " + Expression(argument.Value);
                after.Add($"(set {line} {Place(argument.Value, false)} (field (local {made}) O{to.Ordinal}))");
            }
            else if (to.RefKind == RefKind.Out && Value(to.Type) is string kind)
            {
                given[to.Ordinal] = "";
                string from = $"(field (local {made}) O{to.Ordinal})";
                switch (argument.Value)
                {
                    case IDiscardOperation:
                        break;
                    case IDeclarationExpressionOperation { Expression: ILocalReferenceOperation fresh }:
                        after.Add($"(let {line} {fresh.Local.Name} {kind} {from})");
                        break;
                    default:
                        after.Add($"(set {line} {(kept ? KeptPlace(argument.Value, before) : Place(argument.Value, false))} {from})");
                        break;
                }
            }
            // A name handed by `in` is read by the method, after all else the call is given
            // was worked out: read here, in the call itself, once those are kept.
            else if (Looked(argument) && Value(to.Type) != null)
            {
                if (Shows(argument, arguments, method, instance) is string why) return Refuse(argument, why);
                if (Mine(argument.Value) == null && InElement(argument.Value))
                {
                    // An element: its place found here, in its turn (no array, an index past
                    // its end, stop the step where .NET throws), read when the call is made.
                    string place = Temp("in");
                    before.Add($"(let {line} {place} {Value(to.Type)}& (ref {Expression(argument.Value)}))");
                    given[to.Ordinal] = $" (local {place})";
                }
                else given[to.Ordinal] = " " + Expression(argument.Value);
            }
            else if ((to.RefKind == RefKind.None || (to.RefKind == RefKind.In && !IsState(to.Type))) && Value(to.Type) is string value)
            {
                string worked = Expression(argument.Value);
                if (!kept) given[to.Ordinal] = " " + worked;
                else
                {
                    string aside = Temp("given");
                    before.Add($"(let {line} {aside} {value} {worked})");
                    given[to.Ordinal] = $" (local {aside})";
                }
            }
            else given[to.Ordinal] = " " + Refuse(argument, $"passing a `{to.Type.ToDisplayString()}` to another method");
        }
        // A function inside the method is handed what it uses of the method, after what the
        // call gives it: read once that has been worked out (`Fusion.Delegate.cs`).
        string used = Nested(method) ? string.Concat(HandedTo(method).Select(handed => $" (local {handed.Name})")) : "";
        string call = $"(call {chosen?.Function ?? Function(method)}{self}{string.Concat(given)}{used})";
        bool outs = method.Parameters.Any(Gives) || Changes(method);
        if (!outs && before.Count == 0) return call;
        string returns = constructing ? Value(method.ContainingType) ?? "()" : method.ReturnsVoid ? "()" : Value(method.ReturnType) ?? "()";
        if (!outs) return $"(seq {returns} ({string.Join(" ", before)}) {call})";
        if (back != null) after.Add($"(set {line} {back} (field (local {made}) Self))");
        string gives = constructing ? $" (field (local {made}) Self)" : method.ReturnsVoid ? "" : $" (field (local {made}) R)";
        if (placed && !constructing)
        {
            // What the method wrote to such a place before it stopped is in the world under
            // .NET, where the `ref` is the place itself: the call is in a `try`, so that
            // what was handed back is written before the stop goes on as it was
            // (`fusion/copies.rs`, the version that gives back what it had written).
            string caught = Temp("handed"), gave = Temp("gave");
            if (!method.ReturnsVoid)
            {
                before.Add($"(let {line} {gave} {returns} {Zero(method.ReturnType)})");
                after.Add($"(set {line} (local {gave}) (field (local {made}) R))");
            }
            before.Add($"(try {line} {caught} (do {line} (seq () ((let {line} {made} {Outs(method)} {call}) {string.Join(" ", after)}))))");
            before.Add($"(if {line} (bin ne i32 (local {caught}) (i32 0)) ((rethrow {line} {caught})) ())");
            return $"(seq {returns} ({string.Join(" ", before)}){(method.ReturnsVoid ? "" : $" (local {gave})")})";
        }
        before.Add($"(let {line} {made} {Outs(method)} {call})");
        return $"(seq {returns} ({string.Join(" ", before.Concat(after))}){gives})";
    }

    // `var (a, b) = pair;` and `(a, b) = pair;`.
    void Apart(IDeconstructionAssignmentOperation apart)
    {
        bool fresh = apart.Target is IDeclarationExpressionOperation;
        IOperation target = apart.Target is IDeclarationExpressionOperation declared ? declared.Expression : apart.Target;
        if (target is not ITupleOperation into || Value(apart.Value.Type) is not string kind || apart.Value.Type is not INamedTypeSymbol { IsTupleType: true })
        {
            Refuse(apart, "taking this apart");
            return;
        }
        string whole = Temp("apart");
        var items = Parts(apart.Value.Type).ToList();
        // Each item goes where it is put as C# converts it: a `float` into a `double` is
        // widened. Anything C# converts another way is refused before a line is written.
        var froms = new string[into.Elements.Length];
        for (int at = 0; at < into.Elements.Length; at++)
        {
            froms[at] = $"(field (local {whole}) Item{at + 1})";
            if (into.Elements[at] is IDiscardOperation || into.Elements[at].Type is not ITypeSymbol wanted) continue;
            string? have = Value(items[at].Type), want = Value(wanted);
            if (have == want) continue;
            if (want == null || Number(items[at].Type) is not string number || Number(wanted) is not string wider || Small(wanted) || wider is "char" or "bool" || number == "bool" || (wider == "f32" && number is "i64" or "u64"))
            {
                Refuse(apart, "taking this apart into names of other types than its items'");
                return;
            }
            froms[at] = number == wider ? froms[at] : $"(conv {number} {wider} {froms[at]})";
        }
        // C# finds every place it will write, in the order written, before it works the
        // value out, and writes them in that order after: an element's array and index and
        // a field's object are found here, and a name among them that the rest may write
        // is read now (`Once`); a name or a struct's field in one needs no finding.
        var places = new string?[into.Elements.Length];
        ILocalSymbol? Made(IOperation element) => element is IDeclarationExpressionOperation { Expression: ILocalReferenceOperation inner } ? inner.Local
            : fresh && element is ILocalReferenceOperation outer ? outer.Local : null;
        for (int at = 0; at < into.Elements.Length; at++)
        {
            IOperation element = into.Elements[at];
            if (element is IDiscardOperation || Made(element) != null || QuietPlace(element)) continue;
            if (element is IPropertyReferenceOperation { Property.IsIndexer: true, Instance: IOperation on } && IsDictionary(on.Type))
            {
                Refuse(element, "taking this apart into a dictionary's entry (take it apart into names, and write `d[key] = value` after)");
                return;
            }
            places[at] = Place(element, true);
        }
        Line($"(let {line} {whole} {kind} {Expression(apart.Value)})");
        for (int at = 0; at < into.Elements.Length; at++)
        {
            string from = froms[at];
            IOperation element = into.Elements[at];
            if (element is IDiscardOperation) continue;
            if (Made(element) is ILocalSymbol made) Line($"(let {line} {made.Name} {Value(made.Type) ?? Refuse(apart, "a local of this type")} {from})");
            else Line($"(set {line} {places[at] ?? Place(element, false)} {from})");
        }
    }

    // Statements the first walk did not have.
    bool Further(IOperation op)
    {
        switch (op)
        {
            // `throw`, `try` and `using` (`Fusion.Flow.cs`): the step stops on the line of
            // a `throw` nothing catches, as it does under .NET.
            case IThrowOperation thrown:
                Line(Throw(thrown));
                return true;
            case ITryOperation tried:
                return Try(tried);
            case IUsingOperation used:
                return Using(used, used.Resources, used.IsAsynchronous, () => Statement(used.Body));
            case IUsingDeclarationOperation used when rest is IReadOnlyList<IOperation> after:
                return Using(used, used.DeclarationGroup, used.IsAsynchronous, () => Following(after));
            case IForEachLoopOperation each:
                return Each(each) || EachEntry(each) || EachPath(each) || EachSorted(each);
            case ISwitchOperation chosen:
                return Switch(chosen);
            default:
                return false;
        }
    }

    // Expressions the first walk did not have.
    bool Further(IOperation op, out string? text)
    {
        text = null;
        switch (op)
        {
            case ITupleOperation tuple when Value(tuple.Type) is string kind:
                var items = Parts(tuple.Type!).ToList();
                text = $"(new {kind}{string.Concat(tuple.Elements.Select((item, at) => $" ({items[at].Name} {Converted(item, items[at].Type)})"))})";
                return true;
            // A tuple by another's names, or a value where a nullable is wanted.
            case IConversionOperation same when same.OperatorMethod == null && Value(same.Type) is string to && to == Value(same.Operand.Type) && Number(same.Type) == null:
                text = Expression(same.Operand);
                return true;
            case IConversionOperation none when Nullable(none.Type) && Value(none.Type) != null && none.Operand.ConstantValue is { HasValue: true, Value: null }:
                text = Zero(none.Type!);
                return true;
            case IConversionOperation some when some.OperatorMethod == null && Nullable(some.Type) && Value(some.Type) is string wrapped && !Nullable(some.Operand.Type):
                text = $"(new {wrapped} (Has (bool 1)) (Value {Converted(some.Operand, ((INamedTypeSymbol)some.Type!).TypeArguments[0])}))";
                return true;
            // `x == null` and `x != null` of a nullable.
            case IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals } test when Absent(test.RightOperand) && Nullable(Under(test.LeftOperand).Type) && Value(Under(test.LeftOperand).Type) != null:
                text = $"(field {Expression(Under(test.LeftOperand))} Has)";
                if (test.OperatorKind == BinaryOperatorKind.Equals) text = $"(not bool {text})";
                return true;
            case IPropertyReferenceOperation { Property: { Name: "HasValue" }, Instance: IOperation maybe } when Nullable(maybe.Type):
                text = $"(field {Expression(maybe)} Has)";
                return true;
            // `.Value` of a nullable with none stops the step, as .NET throws.
            case IPropertyReferenceOperation { Property: { Name: "Value" }, Instance: IOperation maybe } when Nullable(maybe.Type) && Value(maybe.Type) is string held:
                string aside = Temp("maybe");
                text = $"(seq {Value(op.Type)} ((let {line} {aside} {held} {Expression(maybe)}) (if {line} (field (local {aside}) Has) () ((stop {line})))) (field (local {aside}) Value))";
                return true;
            case ICoalesceOperation either when Nullable(either.Value.Type) && Value(either.Value.Type) is string held && Value(either.Type) is string kind && !Nullable(either.Type):
                string first = Temp("maybe");
                text = $"(seq {kind} ((let {line} {first} {held} {Expression(either.Value)})) (if {kind} (field (local {first}) Has) (field (local {first}) Value) {Expression(either.WhenNull)}))";
                return true;
            // A property read through a method chosen while the step runs.
            case IPropertyReferenceOperation { Property: { GetMethod: IMethodSymbol chosen, IsIndexer: false } virtually, Instance: IOperation holder } when Overridable(virtually) && Classy(holder.Type) && Ours(chosen):
                text = Call(op, chosen, holder, ImmutableArray<IArgumentOperation>.Empty);
                return true;
            // A property of the script's worked out when read.
            case IPropertyReferenceOperation { Property: { GetMethod: IMethodSymbol getter } property } read when Ours(getter) && !property.IsIndexer && Computed(property):
                text = Call(op, getter, read.Instance, ImmutableArray<IArgumentOperation>.Empty);
                return true;
            case IIsPatternOperation matched:
                text = Matches(matched, matched.Value, matched.Pattern);
                return true;
            case IConditionalAccessOperation access when Reached(access) is string reached:
                text = reached;
                return true;
            // `a ?? b` of what may be null: `b` is worked out only when `a` is.
            case ICoalesceOperation either when InArena(either.Value.Type) && Value(either.Type) is string kind && Value(either.Value.Type) == kind && Value(either.WhenNull.Type) == kind:
                string perhaps = Temp("maybe");
                text = $"(seq {kind} ((let {line} {perhaps} {kind} {Expression(either.Value)})) (if {kind} (isnull (local {perhaps})) {Expression(either.WhenNull)} (local {perhaps})))";
                return true;
            // `x is T` of a `T?`: whether it has a value.
            case IIsTypeOperation { IsNegated: false } typed when Nullable(typed.ValueOperand.Type) && Value(typed.ValueOperand.Type) != null && SymbolEqualityComparer.Default.Equals(Bind(typed.TypeOperand), Bind(((INamedTypeSymbol)Bind(typed.ValueOperand.Type)!).TypeArguments[0])):
                text = $"(field {Expression(typed.ValueOperand)} Has)";
                return true;
            case IAssignmentOperation assignment when Assigned(assignment) is string assigned:
                text = assigned;
                return true;
            case IInvocationOperation { Instance: null, TargetMethod: { Name: "IsNaN", ContainingType: { SpecialType: SpecialType.System_Double or SpecialType.System_Single } } } unordered when Number(unordered.Arguments[0].Value.Type) is string floating:
                // Not a number is the one value that is not itself.
                string asked = Temp("nan");
                text = $"(seq bool ((let {line} {asked} {floating} {Expression(unordered.Arguments[0].Value)})) (bin ne {floating} (local {asked}) (local {asked})))";
                return true;
            case ISwitchExpressionOperation chosen when Value(chosen.Type) is string kind && (Number(chosen.Value.Type) ?? (IsText(chosen.Value.Type) ? "str" : Classy(chosen.Value.Type) ? Arena(chosen.Value.Type) : null)) is string of:
                string value = Temp("switch");
                string rest = $"(seq {kind} ((stop {line})) {Zero(chosen.Type!)})";
                foreach (ISwitchExpressionArmOperation arm in chosen.Arms.Reverse())
                {
                    string? when = Pattern(arm.Pattern, $"(local {value})", chosen.Value.Type!);
                    if (when == null) return false;
                    if (arm.Guard != null) when = $"(andalso {when} {Expression(arm.Guard)})";
                    rest = when == "(bool 1)" ? Expression(arm.Value) : $"(if {kind} {when} {Expression(arm.Value)} {rest})";
                }
                text = $"(seq {kind} ((let {line} {value} {of} {Expression(chosen.Value)})) {rest})";
                return true;
            case IBinaryOperation binary when binary.OperatorMethod == null:
                text = Refuse(op, $"an operator on `{binary.LeftOperand.Type?.ToDisplayString()}`");
                return true;
            // `a == b` and `a != b` of two tuples of numbers: item by item, each worked out once.
            case ITupleBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals } pair when Value(pair.LeftOperand.Type) is string left && Value(pair.RightOperand.Type) is string right
                && Parts(pair.LeftOperand.Type!).Zip(Parts(pair.RightOperand.Type!), (a, b) => Number(a.Type) != null && SymbolEqualityComparer.Default.Equals(a.Type, b.Type)).All(same => same):
                string one = Temp("pair"), two = Temp("pair");
                var paired = Parts(pair.LeftOperand.Type!).ToList();
                string all = paired.Count == 0 ? "(bool 1)" : string.Join("", paired.Select((item, at) => at + 1 < paired.Count ? $"(andalso (bin eq {Number(item.Type)} (field (local {one}) {item.Name}) (field (local {two}) {item.Name})) " : $"(bin eq {Number(item.Type)} (field (local {one}) {item.Name}) (field (local {two}) {item.Name}))")) + new string(')', paired.Count - 1);
                text = $"(seq bool ((let {line} {one} {left} {Expression(pair.LeftOperand)}) (let {line} {two} {right} {Expression(pair.RightOperand)})) {(pair.OperatorKind == BinaryOperatorKind.Equals ? all : $"(not bool {all})")})";
                return true;
            // `a == b` and `a != b` of two things: the engine's operator, place and uses alike.
            case IBinaryOperation { OperatorKind: BinaryOperatorKind.Equals or BinaryOperatorKind.NotEquals, OperatorMethod: { ContainingType: { Name: "Thing", ContainingNamespace: { Name: "Coldwave" } } } } things when Value(things.LeftOperand.Type) is string thing:
                string a = Temp("thing"), b = Temp("thing");
                string alike = $"(andalso (bin eq i32 (field (local {a}) Place) (field (local {b}) Place)) (bin eq i32 (field (local {a}) Uses) (field (local {b}) Uses)))";
                text = $"(seq bool ((let {line} {a} {thing} {Expression(things.LeftOperand)}) (let {line} {b} {thing} {Expression(things.RightOperand)})) {(things.OperatorKind == BinaryOperatorKind.Equals ? alike : $"(not bool {alike})")})";
                return true;
            // `Math.Abs` of an `int` or a `long`: .NET throws for the least, which has no
            // positive; every other is exact.
            case IInvocationOperation { Instance: null, TargetMethod: { Name: "Abs", ContainingType: { Name: "Math", ContainingNamespace: { Name: "System" } } } abs } absolute when absolute.Arguments.Length == 1 && Number(abs.Parameters[0].Type) is "i32" or "i64" && Number(abs.Parameters[0].Type) is string whole:
                string magnitude = Temp("abs");
                string least = whole == "i32" ? "(i32 -2147483648)" : "(i64 -9223372036854775808)";
                text = $"(seq {whole} ((let {line} {magnitude} {whole} {Expression(absolute.Arguments[0].Value)}) (if {line} (bin eq {whole} (local {magnitude}) {least}) ((stop {line})) ())) (if {whole} (bin lt {whole} (local {magnitude}) ({whole} 0)) (neg {whole} (local {magnitude})) (local {magnitude})))";
                return true;
            // `x++`, `--x` and the rest as a value: the place worked out once, written, and
            // what it was (after) or is now (before).
            case IIncrementOrDecrementOperation { IsChecked: false, OperatorMethod: null } step when Number(step.Type) is string kind && kind != "bool":
                (string lets, string place) = Holding(() => Place(step.Target, true));
                string old = Temp("old");
                string how = step.Kind == OperationKind.Increment ? "add" : "sub";
                string unit = kind switch { "f32" => Literal(1f, "f32"), "f64" => Literal(1.0, "f64"), "char" => "(i32 1)", _ => $"({kind} 1)" };
                string next = kind == "char" ? $"(conv i32 char (bin {how} i32 (conv char i32 (local {old})) {unit}))" : Cut(step.Type, $"(bin {how} {kind} (local {old}) {unit})");
                text = $"(seq {kind} ({lets}(let {line} {old} {kind} {place}) (set {line} {place} {next})) {(step.IsPostfix ? $"(local {old})" : place)})";
                return true;
            // `(a[i] += x) >= y`: a compound assignment as a value, its place and then its value
            // worked out at their turn, the place written, and what it holds now.
            case ICompoundAssignmentOperation { IsChecked: false, OperatorMethod: null } compound when compound.InConversion.IsIdentity && compound.OutConversion.IsIdentity
                && Number(compound.Type) is string kind && kind is not ("bool" or "char") && !Small(compound.Type)
                && !(compound.Target is IPropertyReferenceOperation { Property.IsIndexer: true, Instance: IOperation keyed } && IsDictionary(keyed.Type)):
                (string finding, (string spot, string after)) = Holding(() =>
                {
                    string target = Place(compound.Target, true);
                    return (target, Binary(compound, compound.OperatorKind, compound.Target.Type, target, Expression(compound.Value)));
                });
                text = $"(seq {kind} ({finding}(set {line} {spot} {after})) {spot})";
                return true;
            // A struct with a constructor of its own: the constructor is given zeros and gives the struct.
            case IObjectCreationOperation made when IsValue(made.Type) && Value(made.Type) is string kind && made.Constructor is { IsImplicitlyDeclared: false } constructor && Ours(constructor):
                text = made.Initializer is { Initializers: { Length: > 0 } } ? Refuse(op, "a struct's constructor and braces after it") : Call(op, constructor, null, made.Arguments, Zero(made.Type!));
                return true;
            default:
                text = Heap(op);
                return text != null;
        }
    }

    static IOperation Under(IOperation op) => op is IConversionOperation { OperatorMethod: null } conversion && Nullable(conversion.Type) && Nullable(conversion.Operand.Type) ? conversion.Operand : op;
    static bool Absent(IOperation op) => op.ConstantValue is { HasValue: true, Value: null } || (op is IConversionOperation conversion && Absent(conversion.Operand));
    static bool Computed(IPropertySymbol property) => Owned.Declared(property).FirstOrDefault()?.GetSyntax() is PropertyDeclarationSyntax syntax
        && (syntax.ExpressionBody != null || (syntax.AccessorList?.Accessors.Any(a => a.Body != null || a.ExpressionBody != null) ?? false));

    // An expression as a value of `wanted`: converted when it is a number of another type.
    string Converted(IOperation op, ITypeSymbol wanted)
    {
        string text = Expression(op);
        string? from = Number(op.Type), to = Number(wanted);
        return from != null && to != null && from != to ? $"(conv {from} {to} {text})" : text;
    }

    // Whether a number matches a pattern of `switch`: a constant, a comparison, anything.
    string? Pattern(IPatternOperation pattern, string value, ITypeSymbol of)
    {
        string? type = Number(of);
        // `var k`: anything, named.
        if (pattern is IDeclarationPatternOperation { MatchesNull: true, DeclaredSymbol: ILocalSymbol any } && Value(of) is string kind)
            return $"(seq bool ((let {line} {any.Name} {kind} {value})) (bool 1))";
        // An object against a class or an interface, null, or anything.
        if (Classy(of) && pattern is not (IDiscardPatternOperation or INegatedPatternOperation or IBinaryPatternOperation))
        {
            if (pattern is IConstantPatternOperation { Value: var none } && Absent(none)) return $"(isnull {value})";
            if (Typed(of, pattern, value, new List<string>()) is string typed) return typed;
            Refuse(pattern, "this pattern");
            return null;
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
                Refuse(pattern, "this pattern");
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
            return Refuse(op, "this pattern");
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
            return Refuse(op, "this pattern");
        }
        if (Number(value.Type) != null && value is ILocalReferenceOperation or IParameterReferenceOperation && Pattern(pattern, Expression(value), value.Type!) is string test) return test;
        return Refuse(op, "this pattern");
    }
}
