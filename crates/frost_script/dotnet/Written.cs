// Which columns a script may write.
//
// A step is lent every column of each component it takes, as a `Span` it can write. After
// the step the engine makes every not-a-number one value in the columns the script may
// have written (`lent.rs`), and must leave the columns it only read as they were. So the
// engine has to know which those are, of any C# and not only of what Fusion compiles.
//
// The columns' structs are written by this generator, so when it looks a script's
// `part.Field` has no meaning yet: this goes by the syntax alone, and by names. A field
// is **only read** when every place a script or its libraries name it is one of
//
//     part.Field[i]          as a value: not assigned, not `++`, not `ref`, `out` or `in`,
//                            not `&`, and nothing called on it
//     part.Field.Length
//     Vector128.Create(part.Field.Slice(i))    four rows read: the one use of a second span
//                            of the rows that cannot write them. `Vector128` is looked up,
//                            since a script may have a class of that name; .NET's own
//                            (`System.Runtime.Intrinsics`) has no `Create` that writes
//                            what it is handed.
//
// Anything else that names it (`var xs = part.Field`, `Fill(part.Field)`, `part.Field[i]
// = x`, a pattern, `nameof`) makes every field of that name, of every component, one the
// script may write. That errs one way only: a field said to be only read is only read,
// because a span is reached through its field's name and no other way. A range would
// make a second span of the same rows (`part.Field[a..b]`), which the syntax cannot tell
// from one row by a variable; so a script with a range anywhere, or the word `Range`, may
// write everything.
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;

public sealed partial class Bindings
{
    /// What stands for "every field" in [`MayWrite`]'s answer.
    internal const string Everything = "*";

    /// The names of the fields the compilation's scripts may write, one a line, or
    /// `Everything`.
    internal static string MayWrite(Compilation compilation, CancellationToken cancel)
    {
        var names = new SortedSet<string>(System.StringComparer.Ordinal);
        // What the engine writes into a script (a file named as the engine's, `Owned.Written`, which no script may be) takes no
        // column but through the script's own code.
        foreach (SyntaxTree tree in compilation.SyntaxTrees.Where(tree => !tree.FilePath.EndsWith(Owned.File(""), System.StringComparison.OrdinalIgnoreCase)))
            foreach (SyntaxNode node in tree.GetRoot(cancel).DescendantNodes())
            {
                if (node is RangeExpressionSyntax) return Everything;
                if (!(node is IdentifierNameSyntax name)) continue;
                if (name.Identifier.ValueText == "Range") return Everything;
                if (!OnlyRead(name, compilation)) names.Add(name.Identifier.ValueText);
            }
        return string.Join("\n", names);
    }

    static bool OnlyRead(IdentifierNameSyntax name, Compilation compilation)
    {
        if (!(name.Parent is MemberAccessExpressionSyntax member) || member.Name != name
            || !member.IsKind(SyntaxKind.SimpleMemberAccessExpression)) return false;
        if (member.Parent is MemberAccessExpressionSyntax length && length.Expression == member
            && length.IsKind(SyntaxKind.SimpleMemberAccessExpression) && length.Name.Identifier.ValueText == "Length")
            return true;
        if (member.Parent is MemberAccessExpressionSyntax slice && slice.Expression == member
            && slice.IsKind(SyntaxKind.SimpleMemberAccessExpression) && slice.Name.Identifier.ValueText == "Slice"
            && slice.Parent is InvocationExpressionSyntax cut && cut.Expression == slice
            && cut.Parent is ArgumentSyntax given && given.RefKindKeyword.IsKind(SyntaxKind.None)
            && given.Parent?.Parent is InvocationExpressionSyntax create && create.Expression is MemberAccessExpressionSyntax made
            && made.IsKind(SyntaxKind.SimpleMemberAccessExpression) && made.Name.Identifier.ValueText == "Create")
            return compilation.GetSemanticModel(name.SyntaxTree).GetSymbolInfo(made.Expression).Symbol
                is INamedTypeSymbol { Name: "Vector128", Arity: 0, ContainingNamespace: { Name: "Intrinsics", ContainingNamespace: { Name: "Runtime", ContainingNamespace: { Name: "System", ContainingNamespace.IsGlobalNamespace: true } } } };
        if (!(member.Parent is ElementAccessExpressionSyntax element) || element.Expression != member) return false;
        return !Taken(element);
    }

    /// Whether an expression is somewhere it could be written through, or handed on.
    static bool Taken(ExpressionSyntax value)
    {
        SyntaxNode at = value;
        while (at.Parent is ParenthesizedExpressionSyntax) at = at.Parent;
        switch (at.Parent)
        {
            case AssignmentExpressionSyntax assigned when assigned.Left == at: return true;
            case PrefixUnaryExpressionSyntax before when before.IsKind(SyntaxKind.PreIncrementExpression)
                || before.IsKind(SyntaxKind.PreDecrementExpression) || before.IsKind(SyntaxKind.AddressOfExpression): return true;
            case PostfixUnaryExpressionSyntax after when after.IsKind(SyntaxKind.PostIncrementExpression)
                || after.IsKind(SyntaxKind.PostDecrementExpression): return true;
            case RefExpressionSyntax _: return true;
            case ArgumentSyntax argument when !argument.RefKindKeyword.IsKind(SyntaxKind.None): return true;
            // Something called on the row itself: a method that takes it by `ref this`.
            case MemberAccessExpressionSyntax _: return true;
        }
        // One of several being assigned at once: `(part.Field[i], other) = pair`.
        for (SyntaxNode? up = at.Parent; up is ArgumentSyntax || up is TupleExpressionSyntax || up is ParenthesizedExpressionSyntax; up = up.Parent)
            if (up.Parent is AssignmentExpressionSyntax both && both.Left == up) return true;
        return false;
    }

    /// A component's line of `Entry.Wants`: its name, and after a tab the fields of it the
    /// script may write, as the project names them.
    static string Wanted(string component, string[] fields, string mayWrite)
    {
        var names = new HashSet<string>(mayWrite.Split('\n'));
        var written = fields.Select(field => field.Split(':')[0]).Where(field => mayWrite == Everything || names.Contains(Name(field)));
        return component + "\\twrites" + string.Concat(written.Select(field => " " + field));
    }
}
