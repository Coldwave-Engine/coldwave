// Fusion, classes above classes: `abstract`, `virtual` and `override`, the script's
// interfaces, calls through a class above or an interface, and `is`, `as` and casts to one
// of the script's classes. See `Fusion.Walk.cs`.
//
// The world is closed: every class whose objects a step can make is in the script, and an
// object only ever comes from a `new` in Fusion's code (nothing the step made comes in from
// outside, `Fusion.Heap.cs`). So the classes a value of a type can be are known when the
// script is compiled, and a call is chosen there when they share one method.
//
// - **Numbers for classes.** Each class is given a number in the order of a walk down from
//   each class with none above it but `object` (declaration order), so every class and all
//   below it have numbers next to each other. A class with a class above or below it, or
//   that is abstract, or has one of the script's interfaces, keeps its number in its first
//   field, `class.id`, set by `new` before the constructor runs (C# calls the class's own
//   override from a constructor above it too). An interface is written as a class of that
//   one field. The fields of a class above come first, in its order, so a field is at the
//   same place whichever class of the line holds it. A class of none of those keeps the
//   layout it had.
// - **A call** whose method is virtual, abstract, an override or an interface's is written
//   as a call of the one method when every class the value can be (the classes at and below
//   its type that are not abstract) has the same one. Otherwise it calls a chooser,
//   `(fn virt.TYPE.METHOD ...)`, that reads `class.id` once and goes to the method of each
//   class by the ranges of numbers that have it: the dispatch table, as tests on ranges.
//   `base.M()` is the one method, as C# calls it. The value is checked for null first.
// - **`is`, `as` and a cast** test the number against the ranges of the classes that pass,
//   and nothing when all or none do. `as` gives null where the test fails; a cast stops the
//   step on its line, where .NET throws `InvalidCastException`; null passes a cast as null.
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Globalization;
using System.Linq;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    // One of the script's interfaces: a value of it is an object of one of the script's classes.
    static bool IsFace(ITypeSymbol? type) => Bind(type) is INamedTypeSymbol { TypeKind: TypeKind.Interface, IsGenericType: false } named
        && Owned.Games(named);

    // Whether a call of this method is chosen while the step runs, unless the classes say.
    static bool Overridable(IMethodSymbol method) => !method.IsStatic && (method.IsVirtual || method.IsAbstract || method.IsOverride);

    // Whether a property is read through a method chosen while the step runs.
    static bool Overridable(IPropertySymbol property) => !property.IsStatic && (property.IsVirtual || property.IsAbstract || property.IsOverride);

    static string Number(int whole) => whole.ToString(CultureInfo.InvariantCulture);

    // Every class of the script whose objects a step can make, in the order of the numbers.
    List<INamedTypeSymbol>? classes;
    Dictionary<INamedTypeSymbol, (int Id, int Last)>? numbers;
    Compilation? numbered;

    List<INamedTypeSymbol> Classes()
    {
        if (classes != null && numbered == model.Compilation) return classes;
        var all = new List<INamedTypeSymbol>();
        foreach (SyntaxTree tree in model.Compilation.SyntaxTrees)
        {
            SemanticModel at = tree == model.SyntaxTree ? model : Owned.Model(model.Compilation, tree);
            foreach (ClassDeclarationSyntax declared in tree.GetRoot().DescendantNodes().OfType<ClassDeclarationSyntax>())
                // An instance of a generic is not numbered: it has no class above or below it (`IsObject`).
                if (at.GetDeclaredSymbol(declared) is INamedTypeSymbol type && !Generic(type) && IsObject(type) && !all.Contains(type, SymbolEqualityComparer.Default)) all.Add(type);
        }
        // Against the unit, its classes where their files stood: after the compile's own.
        foreach (INamedTypeSymbol type in UnitClasses(model.Compilation))
            if (type.TypeKind == TypeKind.Class && !Generic(type) && IsObject(type) && !all.Contains(type, SymbolEqualityComparer.Default)) all.Add(type);
        var order = new List<INamedTypeSymbol>();
        var found = new Dictionary<INamedTypeSymbol, (int, int)>(SymbolEqualityComparer.Default);
        void Down(INamedTypeSymbol type)
        {
            int id = order.Count + 1;
            order.Add(type);
            foreach (INamedTypeSymbol below in all.Where(c => SymbolEqualityComparer.Default.Equals(c.BaseType, type))) Down(below);
            found[type] = (id, order.Count);
        }
        foreach (INamedTypeSymbol top in all.Where(c => c.BaseType?.SpecialType == SpecialType.System_Object)) Down(top);
        (classes, numbers, numbered) = (order, found, model.Compilation);
        return classes;
    }

    int Id(INamedTypeSymbol type)
    {
        Classes();
        return numbers![type].Id;
    }

    // A class that keeps its number: one with a class above or below it, an abstract one, or
    // one with an interface of the script's.
    bool Numbered(ITypeSymbol? type) => IsObject(type) && Bind(type) is INamedTypeSymbol named
        && (IsObject(named.BaseType) || named.IsAbstract || named.AllInterfaces.Any(IsFace)
            || Classes().Any(c => SymbolEqualityComparer.Default.Equals(c.BaseType, named)));

    // The fields of an object in memory: those of the class above first, then its own.
    static List<IFieldSymbol> ObjectFields(ITypeSymbol type)
    {
        type = Bind(type)!;
        var all = type.BaseType is INamedTypeSymbol above && IsObject(above) ? ObjectFields(above) : new List<IFieldSymbol>();
        all.AddRange(Fields(type));
        return all;
    }

    // Whether a class is this type, or below it, or has it as an interface.
    static bool Under(INamedTypeSymbol type, ITypeSymbol of)
    {
        of = Bind(of)!;
        if (of.TypeKind == TypeKind.Interface) return type.AllInterfaces.Contains(of, SymbolEqualityComparer.Default);
        for (INamedTypeSymbol? at = type; at != null; at = at.BaseType)
            if (SymbolEqualityComparer.Default.Equals(at, of)) return true;
        return false;
    }

    // The classes a value of this type can be: at and below it, not abstract, by number.
    List<INamedTypeSymbol> Can(ITypeSymbol of) => Classes().Where(c => !c.IsAbstract && Under(c, of)).ToList();

    // Whether the number in `id` is one of `pass` of `can` (both in the order of the numbers):
    // a test on each run of them that has no other between.
    string Ranges(string id, List<INamedTypeSymbol> can, ICollection<INamedTypeSymbol> pass)
    {
        var tests = new List<string>();
        for (int at = 0; at < can.Count;)
        {
            if (!pass.Contains(can[at])) { at++; continue; }
            int end = at;
            while (end + 1 < can.Count && pass.Contains(can[end + 1])) end++;
            int low = Id(can[at]), high = Id(can[end]);
            tests.Add(low == high ? $"(bin eq i32 {id} (i32 {Number(low)}))" : $"(andalso (bin ge i32 {id} (i32 {Number(low)})) (bin le i32 {id} (i32 {Number(high)})))");
            at = end + 1;
        }
        return tests.Count == 0 ? "(bool 0)" : tests.Skip(1).Aggregate(tests[0], (all, one) => $"(orelse {all} {one})");
    }

    // Whether `value` (a local, or `this`) of type `from` is a `to`: false for null.
    string Is(string value, ITypeSymbol from, ITypeSymbol to)
    {
        // An instance of a generic class has no class above or below it and no number: a
        // value of its type is of that class, or null.
        if (Bind(from) is INamedTypeSymbol alone && Generic(alone) && IsObject(alone)) return Under(alone, to) ? $"(not bool (isnull {value}))" : "(bool 0)";
        var can = Can(from);
        var pass = new HashSet<INamedTypeSymbol>(can.Where(c => Under(c, to)), SymbolEqualityComparer.Default);
        if (pass.Count == can.Count && can.Count > 0) return $"(not bool (isnull {value}))";
        if (pass.Count == 0) return "(bool 0)";
        string id = Temp("class"), passed = Temp("is");
        return $"(seq bool ((let {line} {passed} bool (bool 0)) (if {line} (isnull {value}) () ((let {line} {id} i32 (field {value} class.id)) (set {line} (local {passed}) {Ranges($"(local {id})", can, pass)})))) (local {passed}))";
    }

    // A value worked out once: the name of the local that holds it.
    string Held(IOperation op, List<string> before)
    {
        if (op is ILocalReferenceOperation) return Expression(op);
        if (op is IInstanceReferenceOperation) return "(local this)";
        string held = Temp("held");
        before.Add($"(let {line} {held} {Arena(op.Type) ?? Refuse(op, $"a value of type `{op.Type?.ToDisplayString()}`")} {Expression(op)})");
        return $"(local {held})";
    }

    static bool Classy(ITypeSymbol? type) => IsObject(type) || IsFace(type);

    // `x is C`, `x as C` and `(C)x` of the script's classes and interfaces; a class as one
    // above it or as an interface it has is the same address.
    string? Classed(IOperation op)
    {
        switch (op)
        {
            case IIsTypeOperation test when Classy(test.ValueOperand.Type) && Classy(test.TypeOperand) && Arena(test.TypeOperand) != null:
                var before = new List<string>();
                string value = Held(test.ValueOperand, before);
                string body = Is(value, test.ValueOperand.Type!, test.TypeOperand);
                return before.Count == 0 ? body : $"(seq bool ({string.Join(" ", before)}) {body})";
            case IConversionOperation { OperatorMethod: null } cast when Classy(cast.Type) && Classy(cast.Operand.Type) && Arena(cast.Type) is string kind && Arena(cast.Operand.Type) != null:
                if (!cast.IsTryCast && model.Compilation.ClassifyCommonConversion(cast.Operand.Type!, cast.Type!).IsImplicit) return Expression(cast.Operand);
                var first = new List<string>();
                string held = Held(cast.Operand, first);
                string passes = Is(held, cast.Operand.Type!, cast.Type!);
                if (cast.IsTryCast) return $"(seq {kind} ({string.Join(" ", first)}) (if {kind} {passes} {held} (null {kind})))";
                // A cast lets null through, and stops the step where .NET throws.
                first.Add($"(if {line} (isnull {held}) () ((if {line} {passes} () ((stop {line})))))");
                return $"(seq {kind} ({string.Join(" ", first)}) {held})";
            default:
                return null;
        }
    }

    // `x is C c`, `x is C`, `x is C { }` of an object, and `x is var c`: the test of `held`
    // (a local with the value, of type `from`), after `before`, and the name given the
    // value when it passes; none for another pattern.
    string? Typed(ITypeSymbol from, IPatternOperation pattern, string held, List<string> before)
    {
        (ITypeSymbol? to, ISymbol? named, bool any) = pattern switch
        {
            IDeclarationPatternOperation declared => (declared.MatchedType, declared.DeclaredSymbol, declared.MatchesNull),
            ITypePatternOperation typed => (typed.MatchedType, null, false),
            IRecursivePatternOperation { PropertySubpatterns: { Length: 0 }, DeconstructionSubpatterns: { Length: 0 } } recursive => (recursive.MatchedType, recursive.DeclaredSymbol, false),
            _ => (null, null, false),
        };
        if (to == null || !Classy(from) || !Classy(to) || Arena(to) is not string kind) return null;
        if (named is ILocalSymbol local) before.Add($"(let {line} {local.Name} {kind} {held})");
        string test = any ? "(bool 1)" : Is(held, from, to);
        return before.Count == 0 ? test : $"(seq bool ({string.Join(" ", before)}) {test})";
    }

    string? Typed(IOperation value, IPatternOperation pattern)
    {
        var before = new List<string>();
        return Typed(value.Type!, pattern, Held(value, before), before);
    }

    // A chooser to write once the verdicts are settled: its name, its parameters and
    // return, and each class it may be given with what it runs for that class.
    sealed class Chooser
    {
        public string Name = "", Params = "", Returns = "", Gives = "";
        public string Self = "";
        public List<string> Given = new List<string>();
        public List<INamedTypeSymbol> Can = new List<INamedTypeSymbol>();
        public List<IMethodSymbol> Runs = new List<IMethodSymbol>();
        // What it hands back by `ref` and `out`: then it returns the method's struct of them.
        public List<IParameterSymbol> Handed = new List<IParameterSymbol>();
    }
    readonly Dictionary<string, Chooser> choosers = new Dictionary<string, Chooser>();

    // The method a class runs for `slot`: its own or one above it; none when it is abstract
    // or an interface's own body.
    static IMethodSymbol? Runs(INamedTypeSymbol type, IMethodSymbol slot)
    {
        if (slot.ContainingType.TypeKind == TypeKind.Interface)
        {
            if (type.FindImplementationForInterfaceMember(slot) is not IMethodSymbol found || found.ContainingType.TypeKind == TypeKind.Interface) return null;
            return Overridable(found) ? Runs(type, found) : found;
        }
        for (INamedTypeSymbol? at = type; at != null; at = at.BaseType)
            foreach (IMethodSymbol method in at.GetMembers().OfType<IMethodSymbol>())
                for (IMethodSymbol? over = method; over != null; over = over.OverriddenMethod)
                    if (SymbolEqualityComparer.Default.Equals(over.OriginalDefinition, slot.OriginalDefinition))
                        return method.IsAbstract ? null : method;
        return null;
    }

    // An automatic property's getter is its field.
    static IPropertySymbol? Field(IMethodSymbol getter) => getter.AssociatedSymbol is IPropertySymbol { IsIndexer: false } property && getter.MethodKind == MethodKind.PropertyGet && Automatic(property) ? property : null;

    // A call of `method` on `instance` that is chosen while the step runs, or an automatic
    // property read where a method is asked for: the function and what it is called on,
    // or the whole expression; none for a call of one method as before.
    (string? Function, string? Self, string? Whole)? Chosen(IOperation op, IMethodSymbol method, IOperation? instance, string? held = null)
    {
        if (instance == null || method.IsStatic || method.MethodKind == MethodKind.Constructor) return null;
        // In an instance of a generic the value may be of a type parameter: the class bound to it.
        ITypeSymbol of = Bind(instance.Type)!;
        bool through = Overridable(method) && instance.Syntax is not BaseExpressionSyntax;
        if (!through)
        {
            // `base.Area` of an automatic property, or one read where a method would be.
            if (Field(method) is IPropertySymbol own && IsObject(instance.Type))
                return (null, null, $"(field {(instance is IInstanceReferenceOperation ? "(local this)" : $"(nonnull {Expression(instance)})")} {own.Name})");
            return null;
        }
        if (!Classy(instance.Type)) return (null, null, Refuse(op, "calling a method of an object"));
        if (method.IsGenericMethod) return (null, null, Refuse(op, "a virtual method with type parameters (it would need one copy for each type and each class)"));
        // A bundle is its parts and its numbers by name, the same for every method handed one.
        static bool Lent(IParameterSymbol p) => p.RefKind != RefKind.Out && IsBundle(p.Type);
        // A value by `ref` or `out` is handed back as a non-virtual method hands it, in the
        // struct it returns (`Outs`): the chooser hands back what the method it ran did.
        if (method.Parameters.Any(p => !Lent(p) && !Gives(p) && (p.RefKind is not (RefKind.None or RefKind.In) || Value(p.Type) == null)) || (!method.ReturnsVoid && (method.ReturnsByRef || Value(method.ReturnType) == null)))
            return (null, null, Refuse(op, "a virtual method that takes or gives what is not a value or a bundle (columns or what the script keeps)"));
        var can = Can(of);
        var runs = new List<IMethodSymbol>();
        foreach (INamedTypeSymbol type in can)
        {
            IMethodSymbol? run = Runs(type, method);
            if (run == null) return (null, null, Refuse(op, $"calling `{method.Name}` of a `{type.Name}`, whose body for it is not a class's (an interface's own body for a method)"));
            if (Field(run) == null && !Ours(run)) return (null, null, Refuse(op, $"calling `{run.ContainingType.Name}.{run.Name}` (a `[FusionCompile]` class calls only methods of `[FusionCompile]` classes)"));
            if (Field(run) == null) current?.Calls.Add(run.OriginalDefinition);
            runs.Add(run);
        }
        string self = instance is IInstanceReferenceOperation ? "(local this)" : $"(nonnull {held ?? Expression(instance)})";
        string returns = method.ReturnsVoid ? "()" : Value(method.ReturnType)!;
        var distinct = runs.Distinct<IMethodSymbol>(SymbolEqualityComparer.Default).ToList();
        if (distinct.Count == 0)
        {
            // No class can be one: the value is always null, and the call stops the step.
            string never = method.ReturnsVoid ? "" : " " + Zero(method.ReturnType);
            return (null, null, $"(seq {returns} ((do {line} {self}) (stop {line})){never})");
        }
        if (distinct.Count == 1)
            return Field(distinct[0]) is IPropertySymbol only
                ? (null, null, $"(field (seq {Arena(only.ContainingType)} () {self}) {only.Name})")
                : (Function(distinct[0]), self, null);
        string name = $"virt.{(Whole(of) ? Named(of) : of.Name.ToLowerInvariant())}.{Function(method)}";
        if (!choosers.ContainsKey(name))
        {
            bool gives = method.Parameters.Any(Gives);
            var chooser = new Chooser { Name = name, Can = can, Runs = runs, Returns = gives ? " " + Outs(method) : method.ReturnsVoid ? "" : " " + returns, Gives = returns };
            var taken = new List<string> { $"(value this {Arena(of)})" };
            foreach (IParameterSymbol p in method.Parameters)
            {
                if (Gives(p)) chooser.Handed.Add(p);
                // An `out` is a local of the chooser's, begun with nothing, as a method's own is.
                if (p.RefKind == RefKind.Out) continue;
                if (!Lent(p))
                {
                    taken.Add($"(value {p.Name} {Value(p.Type)})");
                    chooser.Given.Add($" (local {p.Name})");
                    continue;
                }
                Bundled(p.Name, p.Type, taken, new List<string>());
                chooser.Given.Add(string.Concat(Fields(p.Type).Select(field => IsColumns(field.Type) ? $" (cols {p.Name}.{field.Name})" : $" (local {p.Name}.{field.Name})")));
            }
            chooser.Params = string.Join(" ", taken);
            choosers[name] = chooser;
        }
        return (name, self, null);
    }

    // Each chooser whose methods were all compiled: one test of the class's number for each
    // method but the last, which is what is left.
    void Choosers()
    {
        var by = new Dictionary<IMethodSymbol, Verdict>(SymbolEqualityComparer.Default);
        foreach (Verdict one in Verdicts) by[one.Method] = one;
        foreach (Chooser chooser in choosers.Values)
        {
            if (chooser.Runs.Any(run => Field(run) == null && (!by.TryGetValue(run.OriginalDefinition, out Verdict? verdict) || !verdict.Compiled))) continue;
            line = 0;
            Line($"(fn {chooser.Name} (params {chooser.Params}) (returns{chooser.Returns})");
            depth++;
            Line("(let 0 class.0 i32 (field (local this) class.id))");
            foreach (IParameterSymbol p in chooser.Handed.Where(p => p.RefKind == RefKind.Out))
                Line($"(let 0 {p.Name} {Value(p.Type)} {Zero(p.Type)})");
            var methods = chooser.Runs.Distinct<IMethodSymbol>(SymbolEqualityComparer.Default).ToList();
            for (int at = 0; at < methods.Count; at++)
            {
                IMethodSymbol run = methods[at];
                string kind = Arena(run.ContainingType)!;
                string ran = Field(run) is IPropertySymbol field
                    ? $"(field (seq {kind} () (local this)) {field.Name})"
                    : $"(call {Function(run)} (local this){string.Concat(chooser.Given)})";
                string done = chooser.Returns == "" ? $"(do 0 {ran}) (return 0)" : $"(return 0 {ran})";
                if (chooser.Handed.Count > 0)
                {
                    // What the method handed back, into the chooser's own names, and on as the
                    // chooser's: a method's way, so a `try` above sees what it had written.
                    string got = $"ran.{at}", slot = chooser.Returns.Trim();
                    string back = string.Concat(chooser.Handed.Select(p => $" (set 0 (local {p.Name}) (field (local {got}) O{p.Ordinal}))"));
                    string result = chooser.Gives == "()" ? "" : $" (R (field (local {got}) R))";
                    done = $"(let 0 {got} {Outs(run)} {ran}){back} (return 0 (new {slot}{result}{string.Concat(chooser.Handed.Select(p => $" (O{p.Ordinal} (local {p.Name}))"))}))";
                }
                if (at == methods.Count - 1)
                {
                    Line(done);
                    break;
                }
                var pass = new HashSet<INamedTypeSymbol>(chooser.Can.Where((c, i) => SymbolEqualityComparer.Default.Equals(chooser.Runs[i], run)), SymbolEqualityComparer.Default);
                Line($"(if 0 {Ranges("(local class.0)", chooser.Can, pass)} ({done}) ())");
            }
            depth--;
            Line(")");
        }
    }

    // What a constructor of a class below another does before its own body: the class
    // above's constructor, given what `: base(...)` gives it, or with nothing.
    IEnumerable<string> Above(IMethodSymbol constructor, IOperation? initializer)
    {
        if (constructor.ContainingType.BaseType is not INamedTypeSymbol above || !IsObject(above)) yield break;
        if (initializer is IInvocationOperation { TargetMethod: { IsImplicitlyDeclared: false } handed } given && Ours(handed))
            yield return $"(do {line} {Call(given, handed, null, given.Arguments, "(local this)")})";
        else foreach (string made in Making(above, "(local this)")) yield return made;
    }

    // An object of `type` made in `self` with no constructor written for it: its fields'
    // own values, then the class above's constructor with nothing.
    IEnumerable<string> Making(INamedTypeSymbol type, string self)
    {
        foreach (string set in Initializers(type, self)) yield return set;
        if (type.BaseType is not INamedTypeSymbol above || !IsObject(above)) yield break;
        // The constructor C# calls with nothing: the one that takes nothing, or the one whose
        // every parameter has a value of its own, given those values.
        var written = above.InstanceConstructors.Where(c => !c.IsImplicitlyDeclared).ToList();
        IMethodSymbol? none = written.FirstOrDefault(c => c.Parameters.Length == 0);
        var left = written.Where(c => c.Parameters.All(p => p.IsOptional || p.IsParams)).ToList();
        if (written.Count == 0) foreach (string made in Making(above, self)) yield return made;
        else if (none == null && (left.Count != 1 || left[0].Parameters.Any(p => !p.HasExplicitDefaultValue || Value(p.Type) == null)))
            Refuse(type.Locations[0], $"`{type.Name}` is made by a constructor of `{above.Name}` that C# chooses and gives values it left out (write a constructor for `{type.Name}` that says `: base(...)`): it is not in Fusion, the part of C# that runs with no .NET under it");
        else if (none == null && Ours(left[0]))
            yield return $"(do {line} {Construct(left[0], self)[..^1]}{string.Concat(left[0].Parameters.Select(p => " " + (p.ExplicitDefaultValue is object value && Number(p.Type) is string number ? Literal(value, number) : Zero(p.Type))))}))";
        else if (none != null && Ours(none)) yield return $"(do {line} {Construct(none, self)})";
        else Refuse(type.Locations[0], $"`{type.Name}` is made by `{above.Name}`'s constructor, which is not of a `[FusionCompile]` class: it is not in Fusion, the part of C# that runs with no .NET under it");
    }

    string Construct(IMethodSymbol made, string self)
    {
        current?.Calls.Add(made.OriginalDefinition);
        return $"(call {Function(made)} {self})";
    }

    // The fields of a class, in memory: its number first when it keeps one. Two of one name
    // in a line of classes are refused: a field is found by its name.
    List<string> ClassFields(INamedTypeSymbol type)
    {
        var fields = new List<string>();
        if (Numbered(type)) fields.Add(" (class.id i32)");
        var seen = new HashSet<string>();
        foreach (IFieldSymbol field in ObjectFields(type))
        {
            string? value = Value(field.Type);
            if (value == null) Refuse(field.Locations[0], $"a field of type `{field.Type.ToDisplayString()}` is not in Fusion, the part of C# that runs with no .NET under it: `{field.Name}` of `{type.Name}`");
            if (!seen.Add(FieldName(field))) Refuse(field.Locations[0], $"`{FieldName(field)}` of `{type.Name}` has the name of a field of a class above it: it is not in Fusion, the part of C# that runs with no .NET under it");
            fields.Add($" ({FieldName(field)} {value ?? "()"})");
        }
        return fields;
    }
}
