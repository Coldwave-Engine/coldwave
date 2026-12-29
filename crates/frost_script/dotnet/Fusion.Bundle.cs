// Fusion, bundles: a `ref struct` of the script's that holds parts' columns and a few
// numbers, which a game makes once in its step and hands to its systems by `ref`. The
// trees have no such thing; the walk flattens it:
//
// - a bundle a method is handed (`ref Tick f`, or the bundle its own method is called on)
//   is one columns parameter for each part it holds, `f.T`, with every column of the part,
//   and one value for each number, `f.Dt`. A column is said to be written when the script
//   writes a field of that name anywhere (`Written.cs`, which errs towards writing);
// - a bundle made with `new Tick { T = transform, Dt = dt }` is the parts it was made of,
//   by name, and a local for each number. A method that puts a part into a bundle takes
//   every column of that part;
// - one made with a constructor of its own, `new Tick(transform, dt)`, is the same: the
//   constructor is written out where it is called, what it is given worked out first and
//   kept, `this` being the local; each part it gives a field is that field's by name;
// - what else a bundle holds (a struct of the script's, a `Thing`, a text, an array) goes
//   on as a value, as a number does;
// - handing a bundle on hands on the parts it holds and the numbers' values;
// - a local given a part of a bundle the method was handed (`var a = f.Actor;`) is another
//   name for that part, when it is only read through: its columns, its rows, its own
//   methods, handed on as columns. Any other local of columns is refused.
//
// A number goes on as a value, so a method that writes one of a bundle it was handed
// would write its own copy where C# writes the caller's: refused. So is a bundle that is
// not made with `new` and braces in the method that uses it, since only there does the
// walk know which parts it is. See `Fusion.Walk.cs`.
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Linq;
using System.Text;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Fusion
{
    const string NotMade = "a bundle that was not made in this method with `new`, by braces or a constructor that name each part it is used for, out of the parts the method was lent (Fusion takes a bundle for the parts it was made of, by name)";
    const string HandedNumber = "writing a number of a bundle the method was handed (a bundle's numbers are handed on as values, so it would write its own copy, where C# writes the caller's)";
    const string Constructs = "this in a bundle's constructor (it gives each part it is given a field of its own, by name and always, works out the values, and declares nothing of its own)";

    // A `ref struct` of the script's whose every field is a part's columns or a plain value.
    static bool IsBundle(ITypeSymbol? type) => type is INamedTypeSymbol { TypeKind: TypeKind.Struct, IsRefLikeType: true, IsGenericType: false } named
        && !IsColumns(type) && Owned.Sourced(named)
        && Owned.GamesOrDotnets(named)
        && Fields(type).Any() && Fields(type).All(f => IsColumns(f.Type) || f.RefKind == RefKind.None && f.Type is { IsRefLikeType: false, TypeKind: not TypeKind.Pointer });

    // A field of a bundle, or a property with one of its own: of which bundle, and the field's name.
    static bool BundleField(IOperation? op, out IOperation holder, out string name)
    {
        (holder, name) = op switch
        {
            IFieldReferenceOperation { Instance: IOperation on, Field: { IsStatic: false } field } => (on, field.Name),
            IPropertyReferenceOperation { Instance: IOperation on, Property: { IsIndexer: false } property } when IsBundle(on.Type) && Automatic(property) => (on, property.Name),
            _ => (op!, ""),
        };
        return name != "" && IsBundle(holder.Type);
    }

    // The bundle being made by a constructor written out where it is called (`Constructed`).
    ILocalSymbol? making;
    // The local a bundle is made in, when it is one of this method's.
    ILocalSymbol? Making(IOperation? bundle) => bundle is ILocalReferenceOperation local ? local.Local : bundle is IInstanceReferenceOperation ? making : null;

    const string NotAlias = "a local of columns that is not only another name for a part of a bundle the method was handed (one given `f.Part` where it is declared, and then only read through: its columns, its rows, its own methods, or handed on as columns)";

    // The locals that are another name for a part of a bundle the method was handed: the part.
    readonly Dictionary<ILocalSymbol, string> aliases = new Dictionary<ILocalSymbol, string>(SymbolEqualityComparer.Default);

    // `var a = f.Actor;`: whether the local is only another name for that part, and then it
    // is that part wherever it is named. Nothing is written for it.
    bool Alias(ILocalSymbol local, IOperation? start)
    {
        if (!BundleField(start, out IOperation of, out _) || of is not (IParameterReferenceOperation or IInstanceReferenceOperation or ILocalReferenceOperation) || Part(start) is not string part) return false;
        if (writing == null || BodyOf(writing) is not IOperation body) return false;
        foreach (ILocalReferenceOperation named in body.Descendants().OfType<ILocalReferenceOperation>().Where(named => SymbolEqualityComparer.Default.Equals(named.Local, local)))
        {
            bool read = named.Parent switch
            {
                IFieldReferenceOperation field => field.Instance == named,
                IInvocationOperation call => call.Instance == named,
                IArgumentOperation { Parameter: { RefKind: RefKind.None } to } => IsColumns(to.Type),
                _ => false,
            };
            if (!read) return false;
        }
        aliases[local] = part;
        return true;
    }

    // The bundles made in the methods walked: the part each columns field was given, by name.
    readonly Dictionary<ILocalSymbol, Dictionary<string, string>> made = new Dictionary<ILocalSymbol, Dictionary<string, string>>(SymbolEqualityComparer.Default);

    // The names of the fields the script may write, as `Written.cs` finds them. Found once.
    HashSet<string>? mayWrite;
    bool MayWrite(IFieldSymbol column)
    {
        mayWrite ??= new HashSet<string>(Bindings.MayWrite(model.Compilation, default).Split('\n'));
        // The world's three lists are read only, whatever the script names.
        return column.Type.Name == "Span" && (mayWrite.Contains(Bindings.Everything) || mayWrite.Contains(column.Name));
    }

    // Every column of a part, in the struct's order.
    static IEnumerable<IFieldSymbol> ColumnsOf(ITypeSymbol part) => part.GetMembers().OfType<IFieldSymbol>().Where(f => f.Name != "Rows");

    // The type of a value a bundle holds, as the trees name it.
    string Held(IFieldSymbol field)
    {
        if (Value(field.Type) is string kind) return kind;
        Refuse(field.Locations.FirstOrDefault() ?? Location.None, $"`{FieldName(field)}` of the bundle `{field.ContainingType.Name}`, a {Spoken(field.Type)}, is not in Fusion, the part of C# that runs with no .NET under it");
        return "()";
    }

    // What a method takes for a bundle called `name`: its parts and its numbers, in the fields' order.
    void Bundled(string name, ITypeSymbol bundle, List<string> parameters, List<string> takes)
    {
        foreach (IFieldSymbol field in Fields(bundle))
        {
            string held = name + "." + FieldName(field);
            if (!IsColumns(field.Type))
            {
                parameters.Add($"(value {held} {Held(field)})");
                takes.Add("value");
                continue;
            }
            var fields = new StringBuilder();
            foreach (IFieldSymbol column in ColumnsOf(field.Type))
            {
                string element = Number(((INamedTypeSymbol)column.Type).TypeArguments[0]) ?? "()";
                string how = MayWrite(column) ? " mut" : Own(column) ? " own" : "";
                fields.Append($" ({column.Name} {element}{how})");
                takes.Add($"column {held} {column.Name} {element}{how}");
            }
            parameters.Add($"(columns {held}{fields})");
            takes.Add("rows " + held);
        }
    }

    // The name a bundle goes by in the trees: a parameter's or a local's own, `this` in a
    // bundle's own method; none for anything else that is one (what a method gives back, say).
    string? Bundle(IOperation? op)
    {
        if (op == null || !IsBundle(op.Type)) return null;
        return op switch
        {
            IParameterReferenceOperation { Parameter: { RefKind: not RefKind.Out } handed } => Stands(handed),
            IInstanceReferenceOperation => making?.Name ?? "this",
            ILocalReferenceOperation local => made.ContainsKey(local.Local) ? local.Local.Name : Refuse(op, NotMade),
            _ => null,
        };
    }

    // The name, in the trees, of the part a columns expression stands for: the method's own
    // parameter, a field of a bundle it was handed, or what a bundle made here was given
    // for that field. None for anything else.
    string? Part(IOperation? op)
    {
        if (op == null || !IsColumns(op.Type)) return null;
        if (op is IParameterReferenceOperation plain) return Stands(plain.Parameter);
        if (op is ILocalReferenceOperation alias && aliases.TryGetValue(alias.Local, out string? named)) return named;
        if (!BundleField(op, out IOperation holder, out string field) || Bundle(holder) is not string bundle) return null;
        if (Making(holder) is not ILocalSymbol local) return bundle + "." + field;
        return made.TryGetValue(local, out var parts) && parts.TryGetValue(field, out string? part) ? part : Refuse(op, NotMade);
    }

    // `var f = new Tick { T = transform, Dt = dt };`: the parts by name, a local for each value.
    void Make(IOperation where, ILocalSymbol local, IOperation? start)
    {
        if (start is not IObjectCreationOperation { Constructor: { } constructor } creation || !constructor.IsImplicitlyDeclared && creation.Initializer != null)
        {
            Refuse(where, NotMade);
            return;
        }
        if (!constructor.IsImplicitlyDeclared)
        {
            Constructed(local, creation, constructor);
            return;
        }
        var parts = new Dictionary<string, string>();
        var given = new HashSet<string>();
        foreach (IOperation each in creation.Initializer?.Initializers ?? ImmutableArray<IOperation>.Empty)
        {
            if (each is not ISimpleAssignmentOperation assignment || !BundleField(assignment.Target, out IOperation on, out string field) || on is not IInstanceReferenceOperation)
            {
                Refuse(each, NotMade);
                return;
            }
            if (!IsColumns(assignment.Target.Type))
            {
                Line($"(let {line} {local.Name}.{field} {Value(assignment.Target.Type) ?? Refuse(each, $"a {Spoken(assignment.Target.Type)} in a bundle")} {Expression(assignment.Value)})");
                given.Add(field);
            }
            else if (Part(assignment.Value) is string part) parts[field] = part;
            else
            {
                Refuse(each, NotMade);
                return;
            }
        }
        // A value the braces leave out is zero, as C# leaves it.
        Zeros(local, given);
        made[local] = parts;
    }

    void Zeros(ILocalSymbol local, HashSet<string> given)
    {
        foreach (IFieldSymbol field in Fields(local.Type).Where(f => !IsColumns(f.Type) && !given.Contains(FieldName(f))))
            Line($"(let {line} {local.Name}.{FieldName(field)} {Held(field)} {Zero(field.Type)})");
    }

    // `var f = new Tick(transform, dt);`: what the constructor is given is worked out first and
    // kept, a part by its name; its fields begin as zeros, and then its statements are written
    // here, `this` being the local. A field of columns is given a part once and always (not
    // under an `if`), so which part it is is known.
    void Constructed(ILocalSymbol local, IObjectCreationOperation creation, IMethodSymbol constructor)
    {
        if (BodyOf(constructor) is not IConstructorBodyOperation { Initializer: null, Locals.Length: 0 } body
            || Fields(local.Type).Any(f => Owned.Declared(f.AssociatedSymbol ?? f).Any(at => at.GetSyntax() is VariableDeclaratorSyntax { Initializer: not null } or PropertyDeclarationSyntax { Initializer: not null })))
        {
            Refuse(creation, Constructs);
            return;
        }
        var parts = new Dictionary<string, string>();
        foreach (IArgumentOperation argument in creation.Arguments)
        {
            IParameterSymbol to = argument.Parameter!;
            if (IsColumns(to.Type) && to.RefKind is RefKind.None or RefKind.In && Part(argument.Value) is string part) standing[to] = part;
            else if (!to.IsParams && to.RefKind is RefKind.None or RefKind.In && Value(to.Type) is string kind)
            {
                string kept = Temp("given");
                Line($"(let {line} {kept} {kind} {Expression(argument.Value)})");
                standing[to] = kept;
            }
            else
            {
                Refuse(argument, NotMade);
                return;
            }
        }
        Zeros(local, new HashSet<string>());
        made[local] = parts;
        (var outer, making) = ((making, model, written, line), local);
        // The constructor's own lines where the call's file is the constructor's; the call's elsewhere.
        SyntaxTree file = Owned.Declared(constructor)[0].SyntaxTree;
        bool elsewhere = file != model.SyntaxTree;
        if (elsewhere) At(file);
        written |= elsewhere;
        foreach (IOperation statement in (body.BlockBody ?? body.ExpressionBody)!.Operations) Filled(statement, parts);
        (making, model, written, line) = outer;
        foreach (IArgumentOperation argument in creation.Arguments) standing.Remove(argument.Parameter!);
    }

    // One statement of such a constructor.
    void Filled(IOperation statement, Dictionary<string, string> parts)
    {
        if (statement is IExpressionStatementOperation { Operation: ISimpleAssignmentOperation { IsRef: false } set } && IsColumns(set.Target.Type))
        {
            if (!BundleField(set.Target, out IOperation on, out string field) || on is not IInstanceReferenceOperation || parts.ContainsKey(field)) Refuse(statement, Constructs);
            else parts[field] = Part(set.Value) ?? Refuse(set.Value, NotMade);
            return;
        }
        if (statement.DescendantsAndSelf().Any(op => op is IVariableDeclaratorOperation or IDeclarationExpressionOperation or IDeclarationPatternOperation or IReturnOperation
            || op is IAssignmentOperation { Target: var target } && IsColumns(target.Type)))
        {
            Refuse(statement, Constructs);
            return;
        }
        if (written) Write(statement);
        else Statement(statement);
    }

    // What a bundle hands on: each part it holds and each number's value, in the fields' order.
    string? Hands(IOperation? bundle)
    {
        if (Bundle(bundle) is not string name) return null;
        var given = new StringBuilder();
        foreach (IFieldSymbol field in Fields(bundle!.Type!))
        {
            if (!IsColumns(field.Type))
            {
                given.Append($" (local {name}.{FieldName(field)})");
                continue;
            }
            string part = name + "." + FieldName(field);
            if (Making(bundle) is ILocalSymbol local && !(made.TryGetValue(local, out var parts) && parts.TryGetValue(FieldName(field), out part!))) part = Refuse(bundle!, NotMade);
            given.Append($" (cols {part})");
        }
        return given.ToString();
    }

    // A method that puts a part it was lent into a bundle takes every column of that part:
    // what the bundle is handed to may touch any of them.
    void Bundles(IOperation op, Dictionary<(int Parameter, IFieldSymbol Field), bool> own)
    {
        if (op is not IObjectCreationOperation creation || !IsBundle(creation.Type)) return;
        var values = (creation.Initializer?.Initializers ?? ImmutableArray<IOperation>.Empty).OfType<ISimpleAssignmentOperation>().Select(set => set.Value).Concat(creation.Arguments.Select(a => a.Value));
        foreach (IOperation each in values)
        {
            if (each is not IParameterReferenceOperation lent || !IsColumns(lent.Type)) continue;
            foreach (IFieldSymbol column in ColumnsOf(lent.Type!))
            {
                var key = (lent.Parameter.Ordinal, column);
                own[key] = (own.TryGetValue(key, out bool wrote) && wrote) || MayWrite(column);
            }
        }
    }

    // A `static readonly` number given a constant where it is declared is that constant:
    // nothing can give it another value but a static constructor, and in a class with one
    // it is a static field like any other (`Fusion.Statics.cs`).
    string? Fixed(IFieldSymbol field)
    {
        if (!field.IsStatic || !field.IsReadOnly || Number(field.Type) is not string kind) return null;
        if (field.ContainingType.StaticConstructors.Any(own => !own.IsImplicitlyDeclared)) return null;
        if (Owned.Declared(field).FirstOrDefault()?.GetSyntax() is not VariableDeclaratorSyntax { Initializer: EqualsValueClauseSyntax given } declared) return null;
        SemanticModel at = declared.SyntaxTree == model.SyntaxTree ? model : Owned.Model(model.Compilation, declared.SyntaxTree);
        if (at.GetOperation(given) is not ISymbolInitializerOperation { Value: IOperation value } || !value.ConstantValue.HasValue || Number(value.Type) != kind) return null;
        return Literal(value.ConstantValue.Value!, kind);
    }
}
