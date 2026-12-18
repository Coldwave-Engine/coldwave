// Fusion, static fields kept with the world: the C# the engine writes into a script so
// that, under .NET, what the static fields of its `[FusionCompile]` classes hold is handed
// to the world after every step and put back before one when the world keeps others (the
// game was put back to another moment: a snapshot, a seek, a rollback). Fusion's module
// does the same with trees the engine writes from the same fields (`fusion/kept.rs`, which
// says what the run of numbers is), so both routes keep one text in the world.
//
// It crosses to the engine over the script API's one call (`lib/Calls.cs`, `Statics` and
// `StaticsBack`), as text. A field the generated code cannot name (a private one, a
// `readonly` one, an automatic property's) is reached with `UnsafeAccessor`, which is an
// attribute and no `unsafe` code, when it is an object's or a struct's, and by reflection
// when it is a static field. A `static readonly` field is never given another
// object: what it holds is put back in place. What the generated code cannot name at all
// (a type private to a class, and whatever is made of one) or cannot reach that way (a
// private field of a type with type parameters) is walked as it runs, by its fields in
// the order they are declared (`Kept.Dyn`): the same numbers, by shapes and getters made
// once for each type and field (`Fusion.KeptWalk.cs`), which the checking mode holds to the
// reflection walk they replaced.
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Text;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;

public sealed partial class Fusion
{
    /// The file the engine writes into a script for its static fields; nothing when the
    /// script has none in a class Fusion compiles.
    public static string KeptCode(Compilation compilation)
    {
        SyntaxTree? first = compilation.SyntaxTrees.FirstOrDefault();
        if (first == null) return "";
        // The unit (`Owned.cs`) has the kept walk's runtime once for the game, and keeps no
        // script's fields; a script compiled against it has its own fields and none of that.
        if (Mode(compilation, "FROST_UNIT")) return "#nullable enable\n#pragma warning disable\nnamespace Coldwave\n{\n" + Runtime + Walker + "}\n";
        var walk = new Fusion();
        walk.model = compilation.GetSemanticModel(first);
        binder = compilation;
        try
        {
            return walk.KeptFile();
        }
        catch (System.Exception e)
        {
            // Never a script that quietly keeps no static field: the two routes would differ.
            return "#error the engine could not write what keeps this script's static fields: " + e.GetType().Name + ": " + e.Message.Replace('\n', ' ') + "\n";
        }
    }

    /// The static fields the world keeps, in the order the trees declare them: each marked
    /// class in the order the script declares them, its fields in its own.
    List<IFieldSymbol> KeptFields()
    {
        var types = new List<INamedTypeSymbol>();
        foreach (SyntaxTree tree in model.Compilation.SyntaxTrees)
        {
            SemanticModel at = tree == model.SyntaxTree ? model : Owned.Model(model.Compilation, tree);
            foreach (TypeDeclarationSyntax declared in tree.GetRoot().DescendantNodes().OfType<TypeDeclarationSyntax>())
                if (declared is ClassDeclarationSyntax or StructDeclarationSyntax && at.GetDeclaredSymbol(declared) is INamedTypeSymbol type
                    && IsFusion(type) && !Generic(type) && !types.Contains(type, SymbolEqualityComparer.Default)
                    && (!IsCoroutines(type) || HasCoroutines(model.Compilation)) && (!IsAwaits(type) || HasJobs(model.Compilation))) types.Add(type);
        }
        // Against the unit, the engine's classes as the library declares them, in the order their
        // files would have followed the script's: after every class of the compile's own.
        var unit = UnitTypes(model.Compilation).Where(type => IsFusion(type) && !Generic(type)
            && (!IsCoroutines(type) || HasCoroutines(model.Compilation)) && (!IsAwaits(type) || HasJobs(model.Compilation)));
        return types.OrderBy(Stands).Concat(unit).SelectMany(type => type.GetMembers().OfType<IFieldSymbol>().Where(IsKept))
            .Where(field => Unkept(field.Type) == null && Value(field.Type) != null).ToList();
    }

    /// Whether the compile is the unit's (`FROST_UNIT`) or a script's against it (`FROST_USES_UNIT`).
    internal static bool Mode(Compilation compilation, string symbol) =>
        compilation.SyntaxTrees.FirstOrDefault()?.Options.PreprocessorSymbolNames.Contains(symbol) == true;

    /// The engine's classes and structs as a script compiled against the unit has them: the
    /// library's own text bound beside it (`Owned.Beside`), since a class's private fields are
    /// not read from another assembly's metadata. Each file in the generator's order
    /// (`Bindings.Library`), its types in the file's order, as they stood among a compile's
    /// trees when the library was compiled into each script. None for any other compile.
    static List<INamedTypeSymbol> UnitTypes(Compilation compilation)
    {
        var found = new List<INamedTypeSymbol>();
        if (!Mode(compilation, "FROST_USES_UNIT")) return found;
        if (Owned.Beside(Owned.UnitOf(compilation)) is not Compilation library) return found;
        foreach (SyntaxTree tree in library.SyntaxTrees)
        {
            SemanticModel at = library.GetSemanticModel(tree);
            foreach (TypeDeclarationSyntax declared in tree.GetRoot().DescendantNodes().OfType<TypeDeclarationSyntax>())
                if (declared is ClassDeclarationSyntax or StructDeclarationSyntax && at.GetDeclaredSymbol(declared) is INamedTypeSymbol type) found.Add(type);
        }
        return found;
    }

    /// The same types as the script's compile reads them from the unit (its metadata), in the
    /// same order: what the classes' numbers are counted over (`Classes`).
    static IEnumerable<INamedTypeSymbol> UnitClasses(Compilation compilation)
    {
        static string Named(INamedTypeSymbol type) => type.ContainingType is INamedTypeSymbol outer
            ? Named(outer) + "+" + type.MetadataName
            : type.ContainingNamespace.ToDisplayString() + "." + type.MetadataName;
        foreach (INamedTypeSymbol type in UnitTypes(compilation))
            if (compilation.GetTypeByMetadataName(Named(type)) is INamedTypeSymbol read && Owned.InUnit(read)) yield return read;
    }

    /// What tells one script's static fields from another's: a number of their names and
    /// types as the trees declare them, the first of the run.
    static uint KeptMark(IEnumerable<string> declared)
    {
        uint hash = 2166136261;
        foreach (string line in declared)
            foreach (byte unit in Encoding.UTF8.GetBytes(line + "\n")) hash = (hash ^ unit) * 16777619;
        return hash;
    }

    /// The static fields the engine's library has added since a world could be kept, by the
    /// change that added them, oldest first. A run kept before a change (its mark is that of
    /// the fields without those it and every later change added) is put back with each field
    /// it lacks at -1 (a number) or empty (a list), which the library takes for "kept before
    /// it had the field" (`lib/Coroutine.cs`: `passes`, then the heap of waits). The same
    /// list is `ADDED` in `fusion/kept.rs`.
    static readonly string[][] AddedStatics = { new[] { "Coroutine.passes" }, new[] { "Coroutine.free", "Coroutine.order", "Coroutine.later", "Coroutine.ranks" } };

    /// The library's counters: static fields a step changes while everything else of the
    /// library's sleeps, which a step that changed nothing else hands over without a walk,
    /// each written into the last run at its place. The same list is `COUNTERS` in
    /// `fusion/kept.rs`, which a test holds to this one.
    static readonly string[] KeptCounters = { "Coroutine.passes", "Awaits.now" };

    /// The change of `AddedStatics` that added a field, or -1.
    static int Added(IFieldSymbol field) => System.Array.FindIndex(AddedStatics, names => names.Contains(StaticName(field)));

    // The generated file's methods so far, by the type each is for, and its accessors.
    readonly Dictionary<string, string> keepers = new Dictionary<string, string>(), makers = new Dictionary<string, string>();
    readonly Dictionary<string, string> accessors = new Dictionary<string, string>();
    readonly StringBuilder kept = new StringBuilder();

    static string Cs(ITypeSymbol type) => type.WithNullableAnnotation(NullableAnnotation.None).ToDisplayString(SymbolDisplayFormat.FullyQualifiedFormat);

    // Whether the generated file, a class of its own in the script's assembly, can name a type.
    static bool Nameable(ITypeSymbol? type)
    {
        for (ISymbol? at = type; at is INamedTypeSymbol; at = at.ContainingType)
            if (at.DeclaredAccessibility is Accessibility.Private or Accessibility.Protected or Accessibility.ProtectedAndInternal) return false;
        return true;
    }

    // A field of `on` as a place the generated file can read and write: by its name when
    // the file can name it and write it, else through an accessor declared for it.
    string Place(IFieldSymbol field, string on)
    {
        INamedTypeSymbol owner = field.ContainingType;
        bool named = field.DeclaredAccessibility is Accessibility.Public or Accessibility.Internal or Accessibility.ProtectedOrInternal
            && !field.IsReadOnly && field.AssociatedSymbol == null && field.CanBeReferencedByName;
        if (named) return field.IsStatic ? $"{Cs(owner)}.{field.Name}" : $"{on}.{field.Name}";
        string key = Cs(owner) + "." + field.Name;
        if (!accessors.TryGetValue(key, out string? name))
        {
            accessors[key] = name = "A" + accessors.Count.ToString(CultureInfo.InvariantCulture);
            string taken = owner.IsValueType ? $"ref {Cs(owner)} on" : $"{Cs(owner)} on";
            kept.Append($"        [System.Runtime.CompilerServices.UnsafeAccessor(System.Runtime.CompilerServices.UnsafeAccessorKind.Field, Name = \"{field.Name}\")]\n");
            kept.Append($"        static extern ref {Cs(field.Type)} {name}({taken});\n");
        }
        return owner.IsValueType ? $"{name}(ref {on})" : $"{name}({on})";
    }

    // What an array or a list is of, as the script wrote it: .NET's own dictionary stays
    // .NET's here, where the walk has the engine's in its place (`Bind`).
    static ITypeSymbol? Element(ITypeSymbol type) => type is IArrayTypeSymbol array ? array.ElementType
        : Collection(type) == "List" && !IsDictionary(type) ? ((INamedTypeSymbol)type).TypeArguments[0] : null;

    // Whether a value of this type is walked as the script runs (`Kept.Dyn`) and not by
    // code written for it: the generated file cannot name the type, or cannot reach a
    // field of it (a type with type parameters has no accessors).
    static bool Dynamic(ITypeSymbol? type)
    {
        // An array of two ranks, which Fusion keeps as its `FusedGrid` (`Fusion.Grid.cs`).
        if (type is IArrayTypeSymbol { Rank: > 1 }) return true;
        if (type is IArrayTypeSymbol array) return Dynamic(array.ElementType);
        if (type is not INamedTypeSymbol named || type.SpecialType != SpecialType.None) return false;
        if (!Nameable(named) || named.TypeArguments.Any(Dynamic)) return true;
        if (named.IsTupleType || !Generic(named) || !Owned.Sourced(named) || named.TypeKind == TypeKind.Interface) return false;
        return named.GetMembers().OfType<IFieldSymbol>().Any(f => !f.IsStatic && !f.IsConst
            && !(f.DeclaredAccessibility is Accessibility.Public or Accessibility.Internal or Accessibility.ProtectedOrInternal && !f.IsReadOnly && f.AssociatedSymbol == null));
    }

    // A type as an expression of the generated file: by its name, or found in the type it is private to.
    static string TypeOf(INamedTypeSymbol type) => Nameable(type) || type.ContainingType == null ? $"typeof({Cs(type)})"
        : $"{TypeOf(type.ContainingType)}.GetNestedType(\"{type.MetadataName}\", Kept.Any)!";

    // A field found by reflection, once: for what is walked as the script runs.
    readonly Dictionary<string, string> reflected = new Dictionary<string, string>();
    string Reflected(IFieldSymbol field)
    {
        string key = Cs(field.ContainingType) + "." + field.Name;
        if (!reflected.TryGetValue(key, out string? name))
        {
            reflected[key] = name = "R" + reflected.Count.ToString(CultureInfo.InvariantCulture);
            kept.Append($"        static readonly System.Reflection.FieldInfo {name} = {TypeOf(field.ContainingType)}.GetField(\"{field.Name}\", Kept.Any)!;\n");
        }
        return name;
    }

    // A static field the file cannot name, found by reflection once (`Kept.Static`).
    readonly Dictionary<string, string> rooted = new Dictionary<string, string>();
    string Rooted(IFieldSymbol field)
    {
        string key = Cs(field.ContainingType) + "." + field.Name;
        if (!rooted.TryGetValue(key, out string? name))
        {
            rooted[key] = name = "S" + rooted.Count.ToString(CultureInfo.InvariantCulture);
            kept.Append($"        static readonly Kept.Static {name} = new Kept.Static({TypeOf(field.ContainingType)}, \"{field.Name}\");\n");
        }
        return name;
    }

    // The C# number type under a number of the trees, for a cast.
    static string Under(ITypeSymbol type) => (Bind(type) is INamedTypeSymbol { TypeKind: TypeKind.Enum, EnumUnderlyingType: ITypeSymbol under } ? under : Bind(type)!).ToDisplayString();

    // The statement that hands out the value `value` of a type.
    string Keep(ITypeSymbol type, string value)
    {
        switch (Number(type))
        {
            case "bool": return $"s.Add({value} ? 1.0 : 0.0);";
            case "i64" or "u64": return $"s.Wide((ulong)({Under(type)}){value});";
            case string: return $"s.Add((double)({Under(type)}){value});";
        }
        if (IsText(type)) return $"s.Text({value});";
        // A read-only collection is kept as what every value of it is (`Fusion.ReadOnly.cs`).
        if (Behind(type) is ITypeSymbol behind) return Keep(behind, Collection(behind) == "List" ? $"Kept.Listed({value})" : $"(({Cs(behind)}){value})");
        // A data file's table is kept as the engine's own of the same values, which is what
        // it is under Fusion (`lib/Table.cs`, `Fused` and `Of`).
        if (IsTable(type) && Lib("FusedTable") is INamedTypeSymbol fused) return Keep(fused, $"Table.Fused({value})");
        if (Dynamic(type)) return $"Kept.Dyn.Keep(s, {value}, typeof({Cs(type)}));";
        return $"{Keeper(type)}(s, {value});";
    }

    // The expression that makes a value of a type again.
    string Back(ITypeSymbol type)
    {
        switch (Number(type))
        {
            case "bool": return "(s.Next() != 0.0)";
            case "i64" or "u64": return $"(({Cs(type)})({Under(type)})s.Wide())";
            case "char": return "((char)(int)s.Next())";
            case string: return $"(({Cs(type)})({Under(type)})s.Next())";
        }
        if (IsText(type)) return "s.Text()!";
        if (Behind(type) is ITypeSymbol behind) return Back(behind);
        if (IsTable(type) && Lib("FusedTable") is INamedTypeSymbol fused) return $"Table.Of({Back(fused)})!";
        if (Dynamic(type)) return $"(({Cs(type)})Kept.Dyn.Back(s, typeof({Cs(type)}))!)";
        return $"{Maker(type)}(s)";
    }

    // The parts of a struct, a tuple or an object as places of `on`; a part walked as the
    // script runs has no place, and is its field found by reflection.
    List<(ITypeSymbol Type, string Place, string? Field)> Places(ITypeSymbol type, string on)
    {
        if (type is INamedTypeSymbol { IsTupleType: true } tuple)
            return tuple.TupleElements.Select((item, at) => (item.Type, $"{on}.Item{at + 1}", (string?)null)).ToList();
        return (IsObject(type) ? ObjectFields(type) : Fields(type).ToList()).Where(field => !Counts(field))
            .Select(field => Dynamic(field.Type) ? (field.Type, "", Reflected(field)) : (field.Type, Place(field, on), (string?)null)).ToList();
    }

    // Whether a field is the engine table's count of its changes, which a `foreach` over its
    // paths reads and the world does not keep, as it does not keep .NET's own enumerator
    // versions (`fusion/kept.rs`, `kept`, and `Kept.Dyn` leave it out too).
    static bool Counts(IFieldSymbol field) => field.Name == "Version" && SymbolEqualityComparer.Default.Equals(field.ContainingType, Lib("FusedTable"));

    // The statement that hands out a part of `on`, and the one that makes it again.
    string KeepPart((ITypeSymbol Type, string Place, string? Field) part, string on) => part.Field == null ? Keep(part.Type, part.Place)
        : $"Kept.Dyn.Keep(s, {part.Field}.GetValue({on}), {part.Field}.FieldType);";
    string BackPart((ITypeSymbol Type, string Place, string? Field) part, string on) => part.Field == null ? $"{part.Place} = {Back(part.Type)};"
        : $"{part.Field}.SetValue({on}, Kept.Dyn.Back(s, {part.Field}.FieldType));";

    // The classes an object held as this type can be, with the number each keeps.
    List<(INamedTypeSymbol Class, int Id)> Kinds(ITypeSymbol type) => Can(type).Select(one => (one, Id(one))).ToList();

    string Keeper(ITypeSymbol type)
    {
        string key = Cs(type);
        if (keepers.TryGetValue(key, out string? name)) return name;
        keepers[key] = name = "K" + keepers.Count.ToString(CultureInfo.InvariantCulture);
        var body = new StringBuilder();
        void Line(string text) => body.Append("            ").Append(text).Append('\n');
        if (Nullable(type))
        {
            ITypeSymbol of = ((INamedTypeSymbol)type).TypeArguments[0];
            Line("s.Add(x.HasValue ? 1.0 : 0.0);");
            Line($"if (x.HasValue) {{ {Cs(of)} v = x.GetValueOrDefault(); {Keep(of, "v")} }}");
        }
        else if (type.IsValueType)
            foreach (var part in Places(type, "x")) Line(KeepPart(part, "x"));
        else
        {
            bool array = type is IArrayTypeSymbol;
            Line($"if (!s.Ref(x, {(array ? "x is { Length: 0 }" : "false")})) return;");
            if (Element(type) is ITypeSymbol element)
            {
                Line($"s.Add(x.{(array ? "Length" : "Count")});");
                Line($"for (int i = 0; i < x.{(array ? "Length" : "Count")}; i++) {{ {Cs(element)} e = x[i]; {Keep(element, "e")} }}");
            }
            else if (IsDictionary(type))
            {
                var (key_, value_) = (((INamedTypeSymbol)type).TypeArguments[0], ((INamedTypeSymbol)type).TypeArguments[1]);
                Line("var slots = Kept.Slots(x, out int freed);");
                Line("s.Add(slots.Length);");
                Line("s.Add(freed + 1);");
                Line("foreach (var slot in slots)");
                Line("{");
                Line("    if (slot.Free >= -1) { s.Add(0.0); s.Add(slot.Free + 1); continue; }");
                Line("    s.Add(1.0);");
                Line($"    {{ {Cs(key_)} k = ({Cs(key_)})slot.Key!; {Keep(key_, "k")} }}");
                Line($"    {{ {Cs(value_)} v = ({Cs(value_)})slot.Value!; {Keep(value_, "v")} }}");
                Line("}");
            }
            else if (IsSet(type))
            {
                ITypeSymbol item = ((INamedTypeSymbol)type).TypeArguments[0];
                Line("var slots = Kept.Slots(x, out int freed);");
                Line("s.Add(slots.Length);");
                Line("s.Add(freed + 1);");
                Line("foreach (var slot in slots)");
                Line("{");
                Line("    if (slot.Free >= -1) { s.Add(0.0); s.Add(slot.Free + 1); continue; }");
                Line("    s.Add(1.0);");
                Line($"    {{ {Cs(item)} k = ({Cs(item)})slot.Key!; {Keep(item, "k")} }}");
                Line("}");
            }
            else if (Numbered(type) || IsFace(type))
            {
                Line("System.Type kind = x.GetType();");
                foreach (var (one, id) in Kinds(type))
                {
                    Line($"if (kind == typeof({Cs(one)}))");
                    Line("{");
                    Line($"    s.Add({id.ToString(CultureInfo.InvariantCulture)}.0);");
                    Line($"    {Cs(one)} one = ({Cs(one)})(object)x;");
                    foreach (var part in Places(one, "one")) Line("    " + KeepPart(part, "one"));
                    Line("    return;");
                    Line("}");
                }
                Line("throw new System.InvalidOperationException(\"a static field holds an object of a class Fusion does not compile\");");
            }
            else
                foreach (var part in Places(type, "x")) Line(KeepPart(part, "x"));
        }
        kept.Append($"        static void {name}(Kept.Sink s, {Cs(type)} x)\n        {{\n{body}        }}\n");
        return name;
    }

    string Maker(ITypeSymbol type)
    {
        string key = Cs(type);
        if (makers.TryGetValue(key, out string? name)) return name;
        makers[key] = name = "B" + makers.Count.ToString(CultureInfo.InvariantCulture);
        var body = new StringBuilder();
        void Line(string text) => body.Append("            ").Append(text).Append('\n');
        string made(ITypeSymbol of) => $"({Cs(of)})System.Runtime.CompilerServices.RuntimeHelpers.GetUninitializedObject(typeof({Cs(of)}))";
        if (Nullable(type))
        {
            ITypeSymbol of = ((INamedTypeSymbol)type).TypeArguments[0];
            Line("if (s.Next() == 0.0) return null;");
            Line($"return {Back(of)};");
        }
        else if (type is INamedTypeSymbol { IsTupleType: true } tuple)
        {
            for (int at = 0; at < tuple.TupleElements.Length; at++) Line($"var i{at} = {Back(tuple.TupleElements[at].Type)};");
            Line($"return ({string.Join(", ", tuple.TupleElements.Select((_, at) => "i" + at))});");
        }
        else if (type.IsValueType)
        {
            var parts = Places(type, "x");
            Line($"{Cs(type)} x = default;");
            foreach (var part in parts.Where(part => part.Field == null)) Line(BackPart(part, "x"));
            // A part found by reflection is written into a box of the struct. Every part is
            // read in its own order all the same: those before the first such part above.
            if (parts.Any(part => part.Field != null))
            {
                body.Clear();
                Line($"object box = default({Cs(type)});");
                foreach (var part in parts)
                    Line(part.Field != null ? BackPart(part, "box") : $"{{ {Cs(type)} x = ({Cs(type)})box; {BackPart(part, "x")} box = x; }}");
                Line($"return ({Cs(type)})box;");
            }
            else Line("return x;");
        }
        else
        {
            bool array = type is IArrayTypeSymbol;
            ITypeSymbol? element = Element(type);
            Line("int r = (int)s.Next();");
            Line("if (r == 0) return null!;");
            if (array) Line($"if (r == 1) return System.Array.Empty<{Cs(element!)}>();");
            Line("if (!s.First(r - 1)) return (" + Cs(type) + ")s.Made[r - 1]!;");
            Line($"{Cs(type)}? x = ({Cs(type)}?)s.Made[r - 1];");
            if (array)
            {
                Line("int n = (int)s.Next();");
                Line($"if (x == null || x.Length != n) x = new {ArrayOf(element!, "n")};");
                Line("s.Made[r - 1] = x;");
                Line($"for (int i = 0; i < n; i++) x[i] = {Back(element!)};");
            }
            else if (element != null)
            {
                Line("int n = (int)s.Next();");
                Line($"if (x == null) x = new {Cs(type)}(n); else x.Clear();");
                Line("s.Made[r - 1] = x;");
                Line($"for (int i = 0; i < n; i++) x.Add({Back(element)});");
            }
            else if (IsDictionary(type))
            {
                var (key_, value_) = (((INamedTypeSymbol)type).TypeArguments[0], ((INamedTypeSymbol)type).TypeArguments[1]);
                Line($"if (x == null) x = new {Cs(type)}(); else x.Clear();");
                Line("s.Made[r - 1] = x;");
                Line("int used = (int)s.Next(), freed = (int)s.Next() - 1;");
                Line("var slots = new Kept.Slot[used];");
                Line("for (int i = 0; i < used; i++)");
                Line("{");
                Line("    if (s.Next() == 0.0) { slots[i].Free = (int)s.Next() - 1; continue; }");
                Line("    slots[i].Free = -2;");
                Line($"    slots[i].Key = {Back(key_)};");
                Line($"    slots[i].Value = {Back(value_)};");
                Line("}");
                Line("Kept.Fill(x, slots, freed);");
            }
            else if (IsSet(type))
            {
                ITypeSymbol item = ((INamedTypeSymbol)type).TypeArguments[0];
                Line($"if (x == null) x = new {Cs(type)}(); else x.Clear();");
                Line("s.Made[r - 1] = x;");
                Line("int used = (int)s.Next(), freed = (int)s.Next() - 1;");
                Line("var slots = new Kept.Slot[used];");
                Line("for (int i = 0; i < used; i++)");
                Line("{");
                Line("    if (s.Next() == 0.0) { slots[i].Free = (int)s.Next() - 1; continue; }");
                Line("    slots[i].Free = -2;");
                Line($"    slots[i].Key = {Back(item)};");
                Line("}");
                Line("Kept.Fill(x, slots, freed);");
            }
            else if (Numbered(type) || IsFace(type))
            {
                Line("int kind = (int)s.Next();");
                foreach (var (one, id) in Kinds(type))
                {
                    Line($"if (kind == {id.ToString(CultureInfo.InvariantCulture)})");
                    Line("{");
                    Line($"    {Cs(one)} one = x as {Cs(one)} ?? {made(one)};");
                    Line("    s.Made[r - 1] = one;");
                    foreach (var part in Places(one, "one")) Line("    " + BackPart(part, "one"));
                    Line($"    return ({Cs(type)})(object)one;");
                    Line("}");
                }
                Line("throw new System.InvalidOperationException(\"the world keeps an object of a class this script has not\");");
            }
            else
            {
                Line($"x ??= {made(type)};");
                Line("s.Made[r - 1] = x;");
                foreach (var part in Places(type, "x")) Line(BackPart(part, "x"));
            }
            if (!(Numbered(type) || IsFace(type)) || element != null || IsDictionary(type) || IsSet(type)) Line("return x;");
        }
        kept.Append($"        static {Cs(type)}{(type.IsValueType ? "" : "?")} {name}(Kept.Source s)\n        {{\n{body}        }}\n");
        return name;
    }

    // `new E[n]`, written so that an array of arrays is one: `new int[n][]`.
    static string ArrayOf(ITypeSymbol element, string length)
    {
        string tail = "";
        while (element is IArrayTypeSymbol inner)
        {
            tail += "[]";
            element = inner.ElementType;
        }
        return $"{Cs(element)}[{length}]{tail}";
    }

    // Each array, list or object a value of this type is or has in a struct of its own,
    // as the trees' own roots are found (`fusion/kept.rs`): the statement that notes it
    // going out, and the one that takes its number coming in (`stays`: the field is
    // `readonly`, and what it holds stays the object it is).
    void KeptRoots(ITypeSymbol type, string on, bool stays, StringBuilder notes, StringBuilder rooted)
    {
        if (Number(type) != null || IsText(type) || Nullable(type)) return;
        if (IsTable(type)) on = $"Table.Fused({on})";
        if (!type.IsValueType)
        {
            notes.Append($"            s.Note({on}, {(type is IArrayTypeSymbol ? on + " is { Length: 0 }" : "false")});\n");
            rooted.Append($"            s.Root({(stays ? on : "null")});\n");
            return;
        }
        foreach (var part in Places(type, on))
            if (part.Field == null) KeptRoots(part.Type, part.Place, stays, notes, rooted);
            else
            {
                notes.Append($"            Kept.Dyn.Note(s, {part.Field}.GetValue({on}), {part.Field}.FieldType);\n");
                rooted.Append($"            Kept.Dyn.Root(s, {part.Field}.GetValue({on}), {part.Field}.FieldType, {(stays ? "true" : "false")});\n");
            }
    }

    // Each list, dictionary and set a kept value can hold, named to `Kept.Dyn.Made`: compiled
    // ahead of time, a collection the walk makes anew is made only by a constructor kept so.
    static void Makes(ITypeSymbol type, StringBuilder begun, HashSet<string> made)
    {
        static bool Named(ITypeSymbol t) => t is IArrayTypeSymbol a ? Named(a.ElementType)
            : t is INamedTypeSymbol n && Nameable(n) && n.TypeArguments.All(Named);
        if (type is IArrayTypeSymbol array) { Makes(array.ElementType, begun, made); return; }
        // A read-only list Fusion has as a list (not as an array) is named to `Kept.Dyn.Listed`,
        // and what is behind one is made as itself.
        if (Behind(type) is ITypeSymbol behind)
        {
            if (Collection(behind) == "List" && made.Add("listed " + Cs(type))) begun.Append($"            Kept.Dyn.Listed(typeof({Cs(type)}));\n");
            Makes(behind, begun, made);
            return;
        }
        if (type is not INamedTypeSymbol named || type.SpecialType != SpecialType.None || !made.Add(Cs(type))) return;
        if (named.ConstructedFrom.ToDisplayString() is "System.Collections.Generic.List<T>" or "System.Collections.Generic.Dictionary<TKey, TValue>" && Named(named))
            begun.Append($"            Kept.Dyn.Made<{Cs(named)}>();\n");
        foreach (ITypeSymbol argument in named.TypeArguments) Makes(argument, begun, made);
        if (!Owned.Sourced(named)) return;
        for (INamedTypeSymbol? at = named; at != null && Owned.Sourced(at); at = at.BaseType)
            foreach (IFieldSymbol field in at.GetMembers().OfType<IFieldSymbol>().Where(f => !f.IsStatic && !f.IsConst)) Makes(field.Type, begun, made);
    }

    /// A list a change added, read from a run only when the run has it (its root and its
    /// numbers, written since `rootsAt` and `backAt`), and emptied when it has not.
    static void Lacking(int change, string empty, StringBuilder rooted, int rootsAt, StringBuilder back, int backAt)
    {
        string roots = rooted.ToString(rootsAt, rooted.Length - rootsAt), numbers = back.ToString(backAt, back.Length - backAt);
        rooted.Length = rootsAt;
        back.Length = backAt;
        rooted.Append($"            if (from > {change})\n            {{\n{roots}            }}\n");
        back.Append($"            if (from > {change})\n            {{\n{numbers}            }}\n            else {empty}\n");
    }

    string KeptFile()
    {
        List<IFieldSymbol> fields = KeptFields();
        if (fields.Count == 0) return "";
        uint mark = KeptMark(fields.Select(field => StaticName(field) + " " + Value(field.Type)));
        // The marks of runs kept before a change of `AddedStatics`, newest first, when the
        // script has a field it added: a run of one of them lacks the fields that change and
        // every later one added (`from` is the first change whose fields it lacks).
        var befores = new List<(uint Mark, int From)>();
        int last = fields.Count;
        for (int from = AddedStatics.Length - 1; from >= 0; from--)
        {
            var older = fields.Where(field => Added(field) < from).ToList();
            if (older.Count == last) continue;
            last = older.Count;
            befores.Add((KeptMark(older.Select(field => StaticName(field) + " " + Value(field.Type))), from));
        }
        var (keep, back, roots, rooted) = (new StringBuilder(), new StringBuilder(), new StringBuilder(), new StringBuilder());
        // Each field walked, and, for the check of a step that may not be walked, each field of
        // the script's walked and each list of the library's copied from the last run when it
        // is as it was (`Kept.Sink.Copy`); the library's fields, and its counters among them.
        var quick = new StringBuilder();
        var (library, counters) = (new List<string>(), new List<string>());
        foreach (IFieldSymbol field in fields)
        {
            string at = library.Count.ToString(CultureInfo.InvariantCulture);
            bool libraries = IsCoroutines(field.ContainingType) || IsAwaits(field.ContainingType);
            library.Add(libraries ? "true" : "false");
            if (KeptCounters.Contains(StaticName(field))) counters.Add(at);
            keep.Append($"            s.Part({at}, {library[library.Count - 1]});\n");
            quick.Append($"            s.Part({at}, {library[library.Count - 1]});\n");
            int walked = keep.Length;
            ITypeSymbol type = field.Type;
            string stays = field.IsReadOnly ? "true" : "false";
            // A field added since: read only from a run that has it; else -1, or emptied.
            int change = Added(field);
            string added = change >= 0 ? $"from <= {change} ? -1 : " : "";
            int rootsAt = rooted.Length, backAt = back.Length;
            // A field of a class the file cannot name, or of a type it cannot: by reflection.
            // So is a static field the file cannot name (a private one, a `readonly` one).
            bool named = field.DeclaredAccessibility is Accessibility.Public or Accessibility.Internal or Accessibility.ProtectedOrInternal
                && !field.IsReadOnly && field.CanBeReferencedByName;
            if (Dynamic(type) || !Nameable(field.ContainingType) || !named)
            {
                string found = Rooted(field);
                roots.Append($"            Kept.Dyn.Note(s, {found}.Value, {found}.Type);\n");
                rooted.Append($"            Kept.Dyn.Root(s, {found}.Value, {found}.Type, {stays});\n");
                keep.Append($"            Kept.Dyn.Keep(s, {found}.Value, {found}.Type);\n");
                if (libraries && Number(type) == null)
                {
                    keep.Append($"            s.Versioned({at}, {found}.Value);\n");
                    quick.Append($"            if ((why = s.Copy(last, {at}, {found}.Value)) != 0) return why;\n");
                }
                else quick.Append(keep, walked, keep.Length - walked);
                back.Append(field.IsReadOnly ? $"            Kept.Dyn.Back(s, {found}.Type);\n" : $"            {found}.Value = {added}Kept.Dyn.Back(s, {found}.Type);\n");
                if (change >= 0 && field.IsReadOnly) Lacking(change, $"((System.Collections.IList){found}.Value!).Clear();", rooted, rootsAt, back, backAt);
                continue;
            }
            string place = Place(field, "");
            KeptRoots(type, place, field.IsReadOnly, roots, rooted);
            keep.Append($"            {{ {Cs(type)} v = {place}; {Keep(type, "v")} }}\n");
            quick.Append(keep, walked, keep.Length - walked);
            back.Append(field.IsReadOnly ? $"            _ = {Back(type)};\n" : $"            {place} = {added}{Back(type)};\n");
            if (change >= 0 && field.IsReadOnly) Lacking(change, $"((System.Collections.IList){place}).Clear();", rooted, rootsAt, back, backAt);
        }
        var begun = new StringBuilder();
        foreach (INamedTypeSymbol type in fields.Select(field => field.ContainingType).Distinct<INamedTypeSymbol>(SymbolEqualityComparer.Default))
            begun.Append($"            System.Runtime.CompilerServices.RuntimeHelpers.RunClassConstructor({TypeOf(type)}.TypeHandle);\n");
        var made = new HashSet<string>();
        foreach (IFieldSymbol field in fields) Makes(field.Type, begun, made);
        // Which class an object is, for what is walked as the script runs: every class
        // that keeps its number in the trees, with it.
        foreach (INamedTypeSymbol type in Classes().Where(one => Numbered(one)))
            begun.Append($"            Kept.Dyn.Kind({TypeOf(type)}, {(type.IsAbstract ? "0" : Id(type).ToString(CultureInfo.InvariantCulture))});\n");
        // Each of the script's coroutines and jobs, as .NET's compiler made it (`Fusion.Coroutines.cs`).
        var coroutines = Resumables(model.Compilation);
        for (int i = 0; i < coroutines.Count; i++)
        {
            IMethodSymbol method = coroutines[i];
            var syntax = (MethodDeclarationSyntax)Owned.Declared(method)[0].GetSyntax();
            Resumable plan = Plan(method, syntax, Owned.Model(model.Compilation, syntax.SyntaxTree));
            string Texts(IEnumerable<string> all) => "new string[] { " + string.Join(", ", all.Select(one => "\"" + one + "\"")) + " }";
            var locals = plan.Slots.Where(s => !s.Parameter).ToList();
            string live = "new int[][] { " + string.Join(", ", plan.Live.Select(at => "new int[] { " + string.Join(", ", at.Select((on, slot) => on ? slot.ToString(CultureInfo.InvariantCulture) : null).Where(x => x != null)) + " }")) + " }";
            begun.Append($"            Kept.Dyn.Coroutine({TypeOf(method.ContainingType)}, \"{method.Name}\", {Texts(method.Parameters.Select(p => p.Name))}, {RoutineId(i).ToString(CultureInfo.InvariantCulture)}, {Texts(locals.Select(s => s.Name))}, {Texts(locals.Select(s => s.Owner))}, {live}, {(plan.Job ? 1 : 0)});\n");
        }
        return "#nullable enable\n#pragma warning disable\nnamespace Coldwave\n{\n    /// What the static fields of the script's `[FusionCompile]` classes hold, handed to the\n    /// world and taken back: the engine writes this for each script (`Fusion.Kept.cs`).\n    internal static class KeptStatics\n    {\n"
            + kept
            + "        static bool begun, checking, held, have;\n        static string fresh = \"\";\n"
            + "        /// The run each step is walked into and the last one handed over, kept with their room; the\n"
            + "        /// check of a step that may not be walked; and the reflection walk's, which the checking mode holds the walk to.\n"
            + $"        static Kept.Sink sink = new Kept.Sink({fields.Count}), last = new Kept.Sink({fields.Count});\n"
            + $"        static readonly Kept.Sink quick = new Kept.Sink({fields.Count}), reference = new Kept.Sink({fields.Count});\n"
            + $"        static readonly int[] counters = {{ {string.Join(", ", counters)} }};\n"
            + $"        static readonly bool[] library = {{ {string.Join(", ", library)} }};\n"
            + "        /// Every class begun, in a fixed order, before the first step; and what they then hold.\n"
            + "        static void Begin()\n        {\n            if (begun) return;\n            begun = true;\n" + begun + "            fresh = Text();\n        }\n"
            + "        /// Before a step: the fields put back to what the world keeps, when it keeps others.\n"
            + "        /// The engine says too whether the world keeps the last run handed over, as it was handed\n"
            + "        /// (`held`), and whether to check the walk (`FROST_FUSION_CHECK_KEPT`, every debug build).\n"
            + "        internal static unsafe void Back()\n        {\n            Begin();\n            double* numbers = stackalloc double[Calls.Room];\n            numbers[0] = 0.0;\n            numbers[1] = 0.0;\n"
            + "            string? text = Calls.Ask(Calls.StaticsBack, numbers, 0, true);\n            held = numbers[0] == 1.0;\n            checking = numbers[1] == 1.0;\n"
            + "            if (string.IsNullOrEmpty(text)) return;\n            Load(text == \"fresh\" ? fresh : text);\n            have = false;\n        }\n"
            + "        /// After one: what they hold now, for the world to keep.\n"
            + "        /// A step that changed nothing kept but the library's counters (no frame ran, no list or\n"
            + "        /// number of the library's changed, the script's fields walk as they did) is not walked:\n"
            + "        /// the engine writes the counters into the last run. The checking mode walks it all the same.\n"
            + "        internal static unsafe void Keep()\n        {\n"
            + "            int why = !held || !have ? Kept.First : Resumes.Since ? Kept.Changed : last.Foreign ? Kept.Framed : Quick(quick, last);\n"
            + "            Resumes.Since = false;\n"
            + "            double* numbers = stackalloc double[Calls.Room];\n            numbers[0] = checking ? 1.0 : 0.0;\n            numbers[2] = why;\n"
            + "            if (why == Kept.Quiet)\n            {\n"
            + "                if (checking)\n                {\n                    Check(Sunk(sink));\n                    Kept.Same(last, sink, \"the hand-over without a walk\", \"the walk\");\n                }\n"
            + "                Calls.Hand(Calls.Statics, numbers, quick.Patches());\n                return;\n            }\n"
            + "            Kept.Sink s = Sunk(sink);\n            if (checking) Check(s);\n"
            + "            Calls.Hand(Calls.Statics, numbers, s.Run());\n            (sink, last, have) = (last, s, true);\n        }\n"
            + "        /// The walk held to the reflection walk, in the checking mode.\n"
            + "        static void Check(Kept.Sink s)\n        {\n            Kept.Dyn.Reference = true;\n            try { Sunk(reference); } finally { Kept.Dyn.Reference = false; }\n"
            + "            Kept.Same(s, reference, \"the walk\");\n        }\n"
            + "        static int Quick(Kept.Sink s, Kept.Sink last)\n        {\n            int why;\n            s.Clear();\n            s.Quick = true;\n"
            + $"            s.Add({mark.ToString(CultureInfo.InvariantCulture)}.0);\n            s.Add(0.0);\n" + roots + quick
            + $"            s.Part({fields.Count}, false);\n            return s.Same(last, counters, library);\n        }}\n"
            + $"        static string Text() => Sunk(new Kept.Sink({fields.Count})).Written();\n"
            + "        static Kept.Sink Sunk(Kept.Sink s)\n        {\n            s.Clear();\n"
            + $"            s.Add({mark.ToString(CultureInfo.InvariantCulture)}.0);\n            s.Add(0.0);\n" + roots + keep
            + $"            s.Part({fields.Count}, false);\n            return s;\n        }}\n"
            + "        static void Load(string text)\n        {\n            var s = new Kept.Source(text);\n"
            + (befores.Count > 0
                ? $"            int from = s.Is({mark.ToString(CultureInfo.InvariantCulture)}.0) ? {AddedStatics.Length} : "
                    + string.Concat(befores.Select(was => $"s.Is({was.Mark.ToString(CultureInfo.InvariantCulture)}.0) ? {was.From} : "))
                    + "-1;\n            if (from < 0) return;\n"
                : $"            if (!s.Is({mark.ToString(CultureInfo.InvariantCulture)}.0)) return;\n")
            + rooted + back + "        }\n    }\n"
            + (Mode(model.Compilation, "FROST_USES_UNIT") ? "" : Runtime + Walker) + "}\n";
    }
}
