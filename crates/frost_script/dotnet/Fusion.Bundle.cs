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
    const string NotMade = "a bundle that was not made in this method with `new` and braces naming each part it is used for, out of the parts the method was lent (Fusion takes a bundle for the parts it was made of, by name)";
    const string HandedNumber = "writing a number of a bundle the method was handed (a bundle's numbers are handed on as values, so it would write its own copy, where C# writes the caller's)";

    // A `ref struct` of the script's whose every field is a part's columns or a number.
    static bool IsBundle(ITypeSymbol? type) => type is INamedTypeSymbol { TypeKind: TypeKind.Struct, IsRefLikeType: true, IsGenericType: false } named
        && !IsColumns(type) && Owned.Sourced(named)
        && Owned.GamesOrDotnets(named)
        && Fields(type).Any() && Fields(type).All(f => IsColumns(f.Type) || Number(f.Type) != null);

    const string NotAlias = "a local of columns that is not only another name for a part of a bundle the method was handed (one given `f.Part` where it is declared, and then only read through: its columns, its rows, its own methods, or handed on as columns)";

    // The locals that are another name for a part of a bundle the method was handed: the part.
    readonly Dictionary<ILocalSymbol, string> aliases = new Dictionary<ILocalSymbol, string>(SymbolEqualityComparer.Default);

    // `var a = f.Actor;`: whether the local is only another name for that part, and then it
    // is that part wherever it is named. Nothing is written for it.
    bool Alias(ILocalSymbol local, IOperation? start)
    {
        if (start is not IFieldReferenceOperation { Instance: IParameterReferenceOperation } || Part(start) is not string part) return false;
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

    // What a method takes for a bundle called `name`: its parts and its numbers, in the fields' order.
    void Bundled(string name, ITypeSymbol bundle, List<string> parameters, List<string> takes)
    {
        foreach (IFieldSymbol field in Fields(bundle))
        {
            string held = name + "." + field.Name;
            if (!IsColumns(field.Type))
            {
                parameters.Add($"(value {held} {Number(field.Type)})");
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
            IParameterReferenceOperation { Parameter: { RefKind: not RefKind.Out } handed } => standing.TryGetValue(handed, out string? stands) ? stands : handed.Name,
            IInstanceReferenceOperation => "this",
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
        if (op is IParameterReferenceOperation plain) return standing.TryGetValue(plain.Parameter, out string? stands) ? stands : plain.Parameter.Name;
        if (op is ILocalReferenceOperation alias && aliases.TryGetValue(alias.Local, out string? named)) return named;
        if (op is not IFieldReferenceOperation { Instance: IOperation holder, Field: var field } || Bundle(holder) is not string bundle) return null;
        if (holder is not ILocalReferenceOperation local) return bundle + "." + field.Name;
        return made.TryGetValue(local.Local, out var parts) && parts.TryGetValue(field.Name, out string? part) ? part : Refuse(op, NotMade);
    }

    // `var f = new Tick { T = transform, Dt = dt };`: the parts by name, a local for each number.
    void Make(IOperation where, ILocalSymbol local, IOperation? start)
    {
        if (start is not IObjectCreationOperation { Arguments: { Length: 0 } } creation || !(creation.Constructor?.IsImplicitlyDeclared ?? true))
        {
            Refuse(where, NotMade);
            return;
        }
        var parts = new Dictionary<string, string>();
        var numbers = new HashSet<string>();
        foreach (IOperation each in creation.Initializer?.Initializers ?? ImmutableArray<IOperation>.Empty)
        {
            if (each is not ISimpleAssignmentOperation { Target: IFieldReferenceOperation { Instance: IInstanceReferenceOperation, Field: var field } } assignment)
            {
                Refuse(each, NotMade);
                return;
            }
            if (!IsColumns(field.Type))
            {
                Line($"(let {line} {local.Name}.{field.Name} {Number(field.Type)} {Expression(assignment.Value)})");
                numbers.Add(field.Name);
            }
            else if (Part(assignment.Value) is string part) parts[field.Name] = part;
            else
            {
                Refuse(each, NotMade);
                return;
            }
        }
        // A number the braces leave out is zero, as C# leaves it.
        foreach (IFieldSymbol field in Fields(local.Type).Where(f => !IsColumns(f.Type) && !numbers.Contains(f.Name)))
            Line($"(let {line} {local.Name}.{field.Name} {Number(field.Type)} {Zero(field.Type)})");
        made[local] = parts;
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
                given.Append($" (local {name}.{field.Name})");
                continue;
            }
            string part = name + "." + field.Name;
            if (bundle is ILocalReferenceOperation local && !(made.TryGetValue(local.Local, out var parts) && parts.TryGetValue(field.Name, out part!))) part = Refuse(bundle, NotMade);
            given.Append($" (cols {part})");
        }
        return given.ToString();
    }

    // A method that puts a part it was lent into a bundle takes every column of that part:
    // what the bundle is handed to may touch any of them.
    void Bundles(IOperation op, Dictionary<(int Parameter, IFieldSymbol Field), bool> own)
    {
        if (op is not IObjectCreationOperation { Initializer: { } braces } creation || !IsBundle(creation.Type)) return;
        foreach (IOperation each in braces.Initializers)
        {
            if (each is not ISimpleAssignmentOperation { Value: IParameterReferenceOperation lent } || !IsColumns(lent.Type)) continue;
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
