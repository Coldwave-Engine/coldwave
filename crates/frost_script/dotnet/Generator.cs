// What the engine writes into every C# script as it is compiled, so that a script has no
// reflection in it and nothing written twice by hand:
//
// - for each component of the world, a `ref struct` of spans, one for each field that is a
//   number or a truth: `TransformColumns` with `X` and `Y`. The world's schema reaches the
//   compiler as a text file, a component a line: `Transform x:f32 y:f32`. All of them can
//   be written. A name of the project is `snake_case` and its C# name is `PascalCase`
//   (`src_x` is `SrcX`): see `Name`.
// - with each component's columns, the world's own lists of which thing is at which row,
//   to read: `SlotOfRow`, `RowOfSlot`, `UsesOfSlot`. And beside the struct a `[FusionCompile]`
//   class of the questions they answer: `transform.Thing(row)`, `transform.Row(thing)`,
//   `shot.Slot(row)` and `transform.Row(slot)`. This is `get`, `set`, `has` and `each`
//   over two components, as reads of memory the step was lent.
// - `Thing`, one thing of the game as two whole numbers: the world's own handle. A
//   `Thing` that was never set names no thing.
// - `[State]`, which marks the one struct a script keeps between steps. Its fields are
//   public and each a `bool`, an `int`, a `uint`, a `float`, a `double` or a `Thing`, or a
//   `List<>` of one of the first five; the step takes it by `ref`.
// - for the script's `public static void Step(float dt, ...)`, the function the engine
//   calls: it makes each parameter's struct from the columns the engine lends, reads the
//   state struct from the numbers the engine hands it (one for each field, as the world
//   keeps them; a list's number is how long it is, and what it holds is asked for and
//   written apart: `Calls.Bools` and its like, `Writes.Kept`) and writes it back after, and
//   lists the components and the state's fields by name so the engine knows what to lend
//   and what to keep. Only the script's own file has it: a `Step` of a library the game
//   brings (a file `libraries.txt` names, a line each, from its own folder) is a method
//   like any other, and a second in the script's file is an error on its line.
// - `[FusionCompile]` (and its old name `[Fifth]`, obsolete for one release), which marks a static
//   class Fusion compiles, held to the part of C# that runs with no .NET under it:
//   `Fusion.Walk.cs` and its three other files, which are compiled into this same library,
//   refuse what is outside it.
// - The engine's library for C#, `Maths` and `Hash` (`lib/`): `[FusionCompile]` classes like a
//   script's own, so what a script computes with them is the same number everywhere.
// - `[Engine]`, which marks a method of that library the engine itself carries out, and
//   `EngineRoutines`, through which it does: the engine's own routines as it hands them
//   to the script when it loads it (`Host.cs`), in the order `dotnet.rs` lists them.
//
// What it refuses in every script is beside it, in `Scripts.Refusals.cs`.
using System;
using System.Collections.Generic;
using System.Collections.Immutable;
using System.Linq;
using System.Text;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Diagnostics;
using Microsoft.CodeAnalysis.Operations;

[Generator]
public sealed partial class Bindings : IIncrementalGenerator
{
    /// The files of the engine's library, each by the name of the one class it declares:
    /// `Maths` for `lib/Maths.cs`, which declares `Coldwave.Maths`.
    internal static IEnumerable<string> Library() => typeof(Bindings).Assembly.GetManifestResourceNames()
        .Where(name => name.StartsWith(Lib) && name.EndsWith(".cs")).Select(name => name.Substring(Lib.Length, name.Length - Lib.Length - 3))
        .OrderBy(name => name, System.StringComparer.Ordinal);

    /// What each of the library's files is named under in the assembly (`sdk.rs`); measured,
    /// never counted by hand, so a new name for the engine cannot cut the class names short.
    const string Lib = "Coldwave.Lib.";

    /// The engine's marks and its routines' table, written into every script (or the unit),
    /// and read again beside a script compiled against the unit (`Owned.Beside`).
    internal const string Marks = "#if !FROST_USES_UNIT\nnamespace Coldwave\n{\n"
            // Beside a web player (`FROST_WEB`, which `frost export web` defines) the routines are
            // the web host's own C# (`Web.cs`), which asks the page: managed functions.
            + "#if FROST_WEB\n"
            + "    using unsafe One = delegate*<double, double>;\n"
            + "    using unsafe Two = delegate*<double, double, double>;\n"
            + "    using unsafe Asked = delegate*<int, double*, char*, int*, int, char*, int, int, int>;\n"
            + "    using unsafe Reads = delegate*<uint, uint, uint, double*, int>;\n"
            + "    using unsafe Present = delegate*<uint, uint, uint, int>;\n"
            + "    using unsafe Written = delegate*<void*, int, char*, int, int>;\n"
            + "    using unsafe Chunked = delegate*<uint, delegate* unmanaged[Cdecl]<void*, uint, void>, void*, void>;\n"
            + "#else\n"
            + "    using unsafe One = delegate* unmanaged[Cdecl]<double, double>;\n"
            + "    using unsafe Two = delegate* unmanaged[Cdecl]<double, double, double>;\n"
            + "    using unsafe Asked = delegate* unmanaged[Cdecl]<int, double*, char*, int*, int, char*, int, int, int>;\n"
            + "    using unsafe Reads = delegate* unmanaged[Cdecl, SuppressGCTransition]<uint, uint, uint, double*, int>;\n"
            + "    using unsafe Present = delegate* unmanaged[Cdecl, SuppressGCTransition]<uint, uint, uint, int>;\n"
            + "    using unsafe Written = delegate* unmanaged[Cdecl]<void*, int, char*, int, int>;\n"
            + "    using unsafe Chunked = delegate* unmanaged[Cdecl]<uint, delegate* unmanaged[Cdecl]<void*, uint, void>, void*, void>;\n"
            + "#endif\n"
            + "    /// Marks the one struct a script keeps between steps.\n"
            + "    [System.AttributeUsage(System.AttributeTargets.Struct)]\n"
            + "    public sealed class StateAttribute : System.Attribute { }\n"
            + "    /// Marks a static class that Fusion compiles, or a class or a struct whose objects a step makes: it is held to the part of C# that runs with no .NET under it.\n"
            + "    [System.AttributeUsage(System.AttributeTargets.Class | System.AttributeTargets.Struct)]\n"
            + "    public sealed class FusionCompileAttribute : System.Attribute { }\n"
            + "    /// The old name of `[FusionCompile]`, kept for one release.\n"
            + "    [System.Obsolete(\"Use [FusionCompile]: the compiler is now called Fusion.\")]\n"
            + "    [System.AttributeUsage(System.AttributeTargets.Class)]\n"
            + "    public sealed class FifthAttribute : System.Attribute { }\n"
            + "    /// Marks a method of the engine's library that the engine itself carries out. Only the engine's own files carry it.\n"
            + "    [System.AttributeUsage(System.AttributeTargets.Method)]\n"
            + "    public sealed class EngineAttribute : System.Attribute { }\n"
            + "    /// The engine's own routines, handed to a script as it is loaded. `Maths` calls them; a script calls `Maths`.\n"
            + "    public static unsafe class EngineRoutines\n    {\n"
            + "        public static One Sin, Cos, Tan, Asin, Acos, Atan, Sinh, Cosh, Tanh, Exp, Log, Log2, Log10, Cbrt;\n"
            + "        public static Two Atan2, Pow;\n"
            + "        /// The script API's one function: see `Calls`.\n"
            + "        public static Asked Call;\n"
            + "        public static Reads GetNumber, GetBool;\n"
            + "        public static Present Has;\n"
            + "        internal static Written Writes;\n"
            + "        /// Runs a loop's chunks on the engine's threads (`Parallel`); none where there are no threads.\n"
            + "        internal static Chunked Chunks;\n"
            + "        public static void Set(void** table, int count)\n        {\n"
            + "            if (count != 22) throw new System.InvalidOperationException(\"the script was compiled for another engine: \" + count + \" routines, not 22\");\n"
            + "            Writes = (Written)table[20];\n"
            + "            Chunks = (Chunked)table[21];\n"
            + "            GetNumber = (Reads)table[17];\n"
            + "            Has = (Present)table[18];\n"
            + "            GetBool = (Reads)table[19];\n"
            + "            Sin = (One)table[0];\n"
            + "            Cos = (One)table[1];\n"
            + "            Tan = (One)table[2];\n"
            + "            Asin = (One)table[3];\n"
            + "            Acos = (One)table[4];\n"
            + "            Atan = (One)table[5];\n"
            + "            Atan2 = (Two)table[6];\n"
            + "            Sinh = (One)table[7];\n"
            + "            Cosh = (One)table[8];\n"
            + "            Tanh = (One)table[9];\n"
            + "            Exp = (One)table[10];\n"
            + "            Log = (One)table[11];\n"
            + "            Log2 = (One)table[12];\n"
            + "            Log10 = (One)table[13];\n"
            + "            Pow = (Two)table[14];\n"
            + "            Cbrt = (One)table[15];\n"
            + "            Call = (Asked)table[16];\n"
            + "        }\n    }\n"
            + "    /// One thing of the game. A `Thing` that was never set names no thing: `Thing.None`.\n"
            + "    public struct Thing : System.IEquatable<Thing>\n    {\n"
            + "        /// The thing's slot in the world and one more, so that no thing is 0.\n"
            + "        public int Place;\n"
            + "        /// How many times that slot had been used up when the thing was made.\n"
            + "        public int Uses;\n"
            + "        /// No thing: what a `Thing` is before it is set, and what a row that is not there gives.\n"
            + "        public static Thing None => default;\n"
            + "        /// Whether this is no thing (`Thing.None`): never set, or a row that is not there.\n"
            + "        public readonly bool IsNone => Place == 0;\n"
            + "        /// Whether two are the same thing: `game.Hero == World.Find(\"hero\")`.\n"
            + "        public static bool operator ==(Thing a, Thing b) => a.Place == b.Place && a.Uses == b.Uses;\n"
            + "        public static bool operator !=(Thing a, Thing b) => !(a == b);\n"
            + "        public readonly bool Equals(Thing other) => this == other;\n"
            + "        public override readonly bool Equals(object other) => other is Thing thing && this == thing;\n"
            + "        public override readonly int GetHashCode() => Place * 31 + Uses;\n    }\n"
            + "    [FusionCompile]\n    public static class Things\n    {\n"
            + "        /// Whether two are the same thing.\n"
            + "        public static bool Is(this Thing thing, Thing other) => thing.Place == other.Place && thing.Uses == other.Uses;\n"
            + "    }\n}\n#endif\n";

    public void Initialize(IncrementalGeneratorInitializationContext context)
    {
        // An attribute that would silence one of the engine's own errors is itself one
        // (CW107). It is said here and not by an analyzer: such an attribute silences what
        // an analyzer says, whatever it is marked with, and nothing a generator says.
        var silenced = context.SyntaxProvider.CreateSyntaxProvider(
            (node, _) => node is AttributeSyntax && Games(node),
            (found, cancel) =>
            {
                var attribute = (AttributeSyntax)found.Node;
                if (found.SemanticModel.GetSymbolInfo(attribute, cancel).Symbol?.ContainingType?.Name is not ("SuppressMessageAttribute" or "UnconditionalSuppressMessageAttribute")) return null;
                var named = attribute.ArgumentList?.Arguments.Select(argument => found.SemanticModel.GetConstantValue(argument.Expression, cancel).Value as string)
                    .FirstOrDefault(text => text != null && text.Length > 2 && text.StartsWith("CW", StringComparison.Ordinal) && char.IsDigit(text[2]));
                return named == null ? null : new Silenced(attribute.GetLocation(), named);
            }).Where(one => one != null);
        context.RegisterSourceOutput(silenced, (output, one) => output.ReportDiagnostic(Diagnostic.Create(Unsilenced, one!.Where,
            $"this attribute would silence `{one.Named}`, an error of the engine's own, which keeps a game the same on every machine and every run: it is not a script's to silence. Take the attribute away, and write the line it was for as that error says")));
        var sites = context.SyntaxProvider.CreateSyntaxProvider(
            (node, _) => node is InvocationExpressionSyntax && Games(node),
            (found, cancel) => Literal(found, cancel)).Where(site => site != null);
        context.RegisterSourceOutput(sites.Collect(), (output, found) =>
            output.AddSource(Owned.File("Coldwave.Handles"), "#if !FROST_UNIT\n" + Handles(found.Select(site => site!)) + "\n#endif\n"));
        var pointing = context.SyntaxProvider.CreateSyntaxProvider(
            (node, _) => node is InvocationExpressionSyntax && Games(node),
            (found, cancel) => Pointing(found, cancel)).Where(site => site != null);
        context.RegisterSourceOutput(pointing.Collect(), (output, found) =>
            output.AddSource(Owned.File("Coldwave.Pointed"), "#if !FROST_UNIT\n" + Pointed(found.Select(site => site!.Value)) + "\n#endif\n"));
        var schema = context.AdditionalTextsProvider
            .Where(file => file.Path.EndsWith("schema.txt"))
            .Select((file, cancel) => file.GetText(cancel)?.ToString() ?? "");
        context.RegisterSourceOutput(schema, (output, text) =>
        {
            var wrong = new List<string>();
            output.AddSource(Owned.File("Coldwave.Columns"), Columns(text, wrong));
            foreach (string one in wrong) output.ReportDiagnostic(Diagnostic.Create(Named, Location.None, one));
        });

        // The engine's library (`lib/`), kept in this assembly as text: every script gets
        // each file of it as one the engine wrote, `Coldwave.Maths` (`Owned.File`) for `lib/Maths.cs`. It
        // is written with nullable annotations (`string?`), which a generated file has only
        // when it says so, whatever the script's project says.
        context.RegisterPostInitializationOutput(output =>
        {
            foreach (string name in Library())
            {
                using var text = new System.IO.StreamReader(typeof(Bindings).Assembly.GetManifestResourceStream($"{Lib}{name}.cs")!);
                output.AddSource(Owned.File($"Coldwave.{name}"), "#if !FROST_USES_UNIT\n#nullable enable annotations\n#line 2\n" + text.ReadToEnd() + "\n#endif\n");
            }
        });

        // Where `frost` compiles the engine's library once (`FROST_UNIT`, the unit:
        // `csharp/compiled.rs`), each script is compiled against it (`FROST_USES_UNIT`) and is given
        // none of it again: the library and these marks are the unit's alone, and the unit lets
        // the scripts (each assembly `script`) reach what it keeps `internal`. The columns of the
        // game's schema stay each script's: they are written after the generator looks for its
        // call sites (`Handles.cs`), so a call that names them is left as it is written, as it was
        // before the unit. It calls the
        // engine as every script does, with no marshalling (`Handles.cs` says so for a script).
        context.RegisterPostInitializationOutput(output => output.AddSource(Owned.File("Coldwave.Unit"),
            "#if FROST_UNIT\n[assembly: System.Runtime.CompilerServices.InternalsVisibleTo(\"script\")]\n[assembly: System.Runtime.CompilerServices.DisableRuntimeMarshalling]\n#endif\n"));
        // And it says the symbols it was compiled with, which the checks of a script against it
        // bind the library's own text with again (`Owned.Beside`).
        context.RegisterSourceOutput(context.ParseOptionsProvider, (output, options) =>
        {
            if (options.PreprocessorSymbolNames.Contains("FROST_UNIT"))
                output.AddSource(Owned.File("Coldwave.Defines"), $"[assembly: System.Reflection.AssemblyMetadata(\"Coldwave.Defines\", \"{string.Join(";", options.PreprocessorSymbolNames)}\")]\n");
        });
        context.RegisterPostInitializationOutput(output => output.AddSource(Owned.File("Coldwave.Marks"), Marks));

        // The step. The columns its parameters name are written by this same generator, so
        // they have no meaning yet when it looks and are read from the syntax alone; the
        // state struct is the script's own, and its fields are read from its meaning.
        var steps = context.SyntaxProvider.CreateSyntaxProvider(
            (node, _) => node is MethodDeclarationSyntax method
                && method.Identifier.Text == "Step"
                && method.Modifiers.Any(SyntaxKind.StaticKeyword)
                && method.Modifiers.Any(SyntaxKind.PublicKeyword)
                && method.Parent is ClassDeclarationSyntax,
            (found, cancel) => Read((MethodDeclarationSyntax)found.Node, found.SemanticModel, cancel));
        // `OnScene(string scene)` or `OnScene(string scene, ref State state)`: what a script
        // does as a scene starts, Luau's `on_scene`.
        var scenes = context.SyntaxProvider.CreateSyntaxProvider(
            (node, _) => node is MethodDeclarationSyntax method
                && method.Identifier.Text == "OnScene"
                && method.Modifiers.Any(SyntaxKind.StaticKeyword)
                && method.Modifiers.Any(SyntaxKind.PublicKeyword)
                && method.Parent is ClassDeclarationSyntax,
            (found, cancel) => Read((MethodDeclarationSyntax)found.Node, found.SemanticModel, cancel));
        // `OnRestore()`: what a script empties of its own when the game was put back to
        // another moment, Luau's `on_restore`.
        var restores = context.SyntaxProvider.CreateSyntaxProvider(
            (node, _) => node is MethodDeclarationSyntax method
                && method.Identifier.Text == "OnRestore"
                && method.Modifiers.Any(SyntaxKind.StaticKeyword)
                && method.Modifiers.Any(SyntaxKind.PublicKeyword)
                && method.Parent is ClassDeclarationSyntax,
            (found, cancel) => (Owner: found.SemanticModel.GetDeclaredSymbol((MethodDeclarationSyntax)found.Node, cancel)?.ContainingType.ToDisplayString(SymbolDisplayFormat.FullyQualifiedFormat) ?? "",
                Count: ((MethodDeclarationSyntax)found.Node).ParameterList.Parameters.Count,
                Where: ((MethodDeclarationSyntax)found.Node).Identifier.GetLocation()));
        // The game's own libraries, which are compiled with the script and are not it.
        var libraries = context.AdditionalTextsProvider
            .Where(file => System.IO.Path.GetFileName(file.Path) == "libraries.txt")
            .Select((file, cancel) => (file.GetText(cancel)?.ToString() ?? "").Split('\n').Select(line => line.Trim()).Where(line => line != "")
                .Select(line => Whole(System.IO.Path.Combine(System.IO.Path.GetDirectoryName(file.Path) ?? "", line))).ToImmutableArray());
        // Which columns the scripts may write (`Written.cs`).
        var mayWrite = context.CompilationProvider.Select(MayWrite);
        // What hands the static fields of the script's marked classes to the world and
        // takes them back (`Fusion.Kept.cs`): nothing for a script with none.
        var kept = context.CompilationProvider.Select((compilation, _) => Fusion.KeptCode(compilation));
        context.RegisterSourceOutput(kept, (output, code) =>
        {
            if (code != "") output.AddSource(Owned.File("Coldwave.Statics"), code);
        });
        // Whether the script has a coroutine, which `Coroutine.Pass` resumes after each step (`lib/Coroutine.cs`).
        // And whether it has a job, which `Awaits.Pass` resumes after them (`lib/Job.cs`).
        var routines = context.CompilationProvider.Select((compilation, _) => (Fusion.HasCoroutines(compilation), Fusion.HasJobs(compilation), Fusion.HasOwners(compilation)));
        context.RegisterSourceOutput(steps.Collect().Combine(schema.Collect()).Combine(scenes.Collect()).Combine(restores.Collect()).Combine(mayWrite).Combine(kept).Combine(libraries.Collect()).Combine(routines), (output, given) =>
        {
            var (every, resumes) = given;
            var (all, lists) = every;
            var (((((found, schemas), onScene), onRestore), written), keptCode) = all;
            var brought = new HashSet<string>(lists.SelectMany(list => list));
            bool Own(Location? where) => where?.SourceTree == null || !brought.Contains(Whole(where.SourceTree.FilePath));
            (found, onScene, onRestore) = (found.Where(step => Own(step.Where)).ToImmutableArray(), onScene.Where(scene => Own(scene.Where)).ToImmutableArray(), onRestore.Where(restore => Own(restore.Where)).ToImmutableArray());
            if (found.Length == 0) return;
            // One file is one script, and a script has one step: a second in its file is refused where it is.
            if (found.Skip(1).FirstOrDefault(other => other.Where?.SourceTree == found[0].Where?.SourceTree) is Step second)
            {
                output.ReportDiagnostic(Diagnostic.Create(Refused, second.Where, $"a script has one `Step`, which the engine calls each step, and this file has another at line {found[0].Where!.GetLineSpan().StartLinePosition.Line + 1} (`{found[0].Owner.Replace("global::", "")}.Step`): give this one another name, or move it to a library (`libraries` in the project file), where a `Step` is a method like any other"));
                return;
            }
            Step? scene = onScene.FirstOrDefault();
            string wrong = found[0].Wrong != "" ? found[0].Wrong : scene?.Wrong ?? "";
            Location? where = found[0].Wrong != "" ? found[0].Where : scene?.Where;
            if (wrong == "" && scene != null && (scene.Parameters.Any(p => p != "ref") || (scene.Kept != "" && scene.Kept != found[0].Kept)))
                (wrong, where) = ($"`OnScene` takes the scene's name and, by `ref`, the struct `Step` keeps, and nothing else: `public static void OnScene(string scene{(found[0].Kept != "" ? ", ref " + found[0].Kept.Split('.').Last() + " state" : "")})`", scene.Where);
            var restore = onRestore.FirstOrDefault();
            if (wrong == "" && onRestore.Length > 0 && restore.Count != 0)
                (wrong, where) = ("`OnRestore` takes nothing: `public static void OnRestore()`. It empties what the script keeps of its own, in statics; what it keeps of the game is in its [State] struct, which is put back with the game", restore.Where);
            if (wrong != "") output.ReportDiagnostic(Diagnostic.Create(Refused, where, wrong));
            else output.AddSource(Owned.File("Coldwave.Entry"), Entry(found[0], schemas.FirstOrDefault() ?? "", scene, onRestore.Length > 0 ? restore.Owner : null, written, keptCode != "", resumes));
        });
    }

    /// Whether a node is in the game's own C#, not in what the engine writes into a script
    /// (`Owned.Written`, a name no script may have): its library binds no literal site, silences
    /// nothing and calls .NET's maths as it means to. Asked before any meaning is sought,
    /// since binding the library's every call again was most of a compile (measured: 115 of
    /// 170 ms for C# Vigil).
    static bool Games(SyntaxNode node) => !Owned.Written(node.SyntaxTree);

    /// A file's whole path with `/` between its parts, as two names of one file are compared.
    static string Whole(string path)
    {
        try { return System.IO.Path.GetFullPath(path).Replace('\\', '/'); }
        catch (Exception) { return path.Replace('\\', '/'); }
    }

    static readonly DiagnosticDescriptor Refused = new DiagnosticDescriptor(
        "CW001", "What a script keeps", "{0}", "Coldwave", DiagnosticSeverity.Error, isEnabledByDefault: true);
    static readonly DiagnosticDescriptor Named = new DiagnosticDescriptor(
        "CW002", "A name of the project in C#", "{0}", "Coldwave", DiagnosticSeverity.Error, isEnabledByDefault: true);
    static readonly DiagnosticDescriptor Unsilenced = new DiagnosticDescriptor(
        "CW107", "An error of the engine's, silenced", "{0}", "Coldwave", DiagnosticSeverity.Error, isEnabledByDefault: true, customTags: WellKnownDiagnosticTags.NotConfigurable);

    /// An attribute that names an error of the engine's to silence it, and the name.
    sealed class Silenced
    {
        public readonly Location Where;
        public readonly string Named;
        public Silenced(Location where, string named) => (Where, Named) = (where, named);
    }

    /// A step as the generator needs it: the class it is in, its parameters after `dt`
    /// (`ref` for the state struct, a type's name for columns), the state struct's name and
    /// its fields as `Name:kind`, and what is wrong with it, if anything, and where.
    sealed class Step
    {
        public string Owner = "", Kept = "", Wrong = "";
        public List<string> Parameters = new List<string>(), Fields = new List<string>();
        public Location? Where;
    }

    static Step Read(MethodDeclarationSyntax method, SemanticModel model, System.Threading.CancellationToken cancel)
    {
        var step = new Step { Where = method.Identifier.GetLocation() };
        step.Owner = model.GetDeclaredSymbol(method, cancel)?.ContainingType.ToDisplayString(SymbolDisplayFormat.FullyQualifiedFormat) ?? "";
        void Refuse(Location? where, string wrong)
        {
            if (step.Wrong == "") (step.Where, step.Wrong) = (where, wrong);
        }
        foreach (ParameterSyntax parameter in method.ParameterList.Parameters.Skip(1))
        {
            if (!parameter.Modifiers.Any(SyntaxKind.RefKeyword))
            {
                step.Parameters.Add(parameter.Type?.ToString() ?? "");
                continue;
            }
            var type = parameter.Type == null ? null : model.GetTypeInfo(parameter.Type, cancel).Type as INamedTypeSymbol;
            if (step.Kept != "") Refuse(parameter.GetLocation(), "a step takes one struct by `ref`: what the script keeps is one struct");
            else if (type != null && type.TypeKind == TypeKind.Struct && type.GetAttributes().Any(a => a.AttributeClass is { TypeKind: TypeKind.Error, Name: "State" or "StateAttribute" }))
                Refuse(parameter.GetLocation(), $"`{type.Name}` is marked `[State]`, but no `[State]` is in sight there: the engine's is `Coldwave.State` (the namespace was `Ven` until r335), so write `using Coldwave;` at the top of the file that declares `{type.Name}`");
            else if (type == null || type.TypeKind != TypeKind.Struct || !type.GetAttributes().Any(a => a.AttributeClass?.Name == "StateAttribute"))
                Refuse(parameter.GetLocation(), $"`{parameter.Type}` is taken by `ref`, so it is what the script keeps between steps: make it a struct marked `[State]`");
            if (type == null) continue;
            step.Kept = type.ToDisplayString(SymbolDisplayFormat.FullyQualifiedFormat);
            step.Parameters.Add("ref");
            foreach (IFieldSymbol field in type.GetMembers().OfType<IFieldSymbol>().Where(f => !f.IsStatic && !f.IsConst))
            {
                string kind = field.Type.SpecialType switch
                {
                    SpecialType.System_Boolean => "bool",
                    SpecialType.System_Int32 => "i32",
                    SpecialType.System_UInt32 => "u32",
                    SpecialType.System_Single => "f32",
                    SpecialType.System_Double => "f64",
                    _ => field.Type.Name == "SoundLoop" && field.Type.ContainingNamespace?.Name == "Coldwave" ? "f64" : field.Type.Name == "Thing" && field.Type.ContainingNamespace?.Name == "Coldwave" ? "thing" : Listed(field.Type),
                };
                Location? where = field.Locations.FirstOrDefault();
                string name = field.AssociatedSymbol?.Name ?? field.Name;
                if (field.DeclaredAccessibility != Accessibility.Public || field.IsReadOnly)
                    Refuse(where, $"`{name}` of `{type.Name}` is kept with the game, so it must be a public field that can be written: the engine reads and writes it by name");
                // A struct of numbers and truths is kept as its numbers, each crossing as a
                // field named `Place.x`, which the world keeps as a table under `Place`.
                // (A `Thing` of the script's own is told apart from the engine's, below.)
                else if (kind == "" && field.Type.Name != "Thing" && Numbers(field.Type) is { Count: > 0 } inside)
                    step.Fields.AddRange(inside.Select(one => name + "." + one));
                else if (kind == "")
                {
                    // A `Thing` that is not the engine's is the script's own type of that name.
                    string given = field.Type.Name == "Thing" ? $"the script's own `{field.Type.ToDisplayString()}` and not the engine's `Coldwave.Thing`" : $"a `{field.Type.ToDisplayString()}`";
                    Refuse(where, $"`{name}` of `{type.Name}` is {given}, and a script keeps only `bool`, `int`, `uint`, `float`, `double` and `Thing` between steps, a `List<>` of `bool`, `int`, `uint`, `float` or `double`, and a struct whose every field is a public `bool`, `int`, `uint`, `float` or `double`");
                }
                // A list starts empty, as the world keeps none before the first step: what an
                // initialiser put in it would never reach the game.
                else if (kind.StartsWith("list_") && Owned.Declared(field).FirstOrDefault()?.GetSyntax(cancel) is VariableDeclaratorSyntax { Initializer: not null })
                    Refuse(where, $"`{name}` of `{type.Name}` is a list the script keeps, and a kept list starts empty: take the initialiser away and fill it in `OnScene` or in a step");
                else step.Fields.Add(name + ":" + kind);
            }
        }
        return step;
    }

    /// The fields of a struct that is kept as its numbers, each `name:kind`: every field
    /// of it a public one that can be written, a number or a truth. None for any other type.
    static List<string>? Numbers(ITypeSymbol type)
    {
        if (type.TypeKind != TypeKind.Struct || type.SpecialType != SpecialType.None || type is not INamedTypeSymbol { IsGenericType: false, IsRefLikeType: false }) return null;
        var found = new List<string>();
        foreach (IFieldSymbol field in type.GetMembers().OfType<IFieldSymbol>().Where(f => !f.IsStatic && !f.IsConst))
        {
            string kind = field.Type.SpecialType switch
            {
                SpecialType.System_Boolean => "bool",
                SpecialType.System_Int32 => "i32",
                SpecialType.System_UInt32 => "u32",
                SpecialType.System_Single => "f32",
                SpecialType.System_Double => "f64",
                _ => "",
            };
            if (kind == "" || field.DeclaredAccessibility != Accessibility.Public || field.IsReadOnly || field.AssociatedSymbol != null) return null;
            found.Add(field.Name + ":" + kind);
        }
        return found;
    }

    /// The kind of a kept field that is a `System.Collections.Generic.List<>` of numbers or
    /// truths: `list_i32` for a `List<int>`. "" for any other type.
    static string Listed(ITypeSymbol type) => type is INamedTypeSymbol { Name: "List", TypeArguments.Length: 1 } list
        && list.ContainingNamespace?.ToDisplayString() == "System.Collections.Generic"
        ? list.TypeArguments[0].SpecialType switch
        {
            SpecialType.System_Boolean => "list_bool",
            SpecialType.System_Int32 => "list_i32",
            SpecialType.System_UInt32 => "list_u32",
            SpecialType.System_Single => "list_f32",
            SpecialType.System_Double => "list_f64",
            _ => "",
        }
        : "";

    /// A name of the project as C# has it. A project's names are `snake_case` and C#'s
    /// are `PascalCase`: every run of letters and digits starts with a capital and what
    /// is between the runs goes (`src_x` is `SrcX`, `tile_h` is `TileH`, `_seen` is `Seen`,
    /// `layer_2` is `Layer2`). A name that would then start with a digit, or be nothing,
    /// has `_` before it (`2d` is `_2d`).
    public static string Name(string name)
    {
        var made = new StringBuilder();
        bool start = true;
        foreach (char letter in name)
        {
            if (!char.IsLetterOrDigit(letter)) start = true;
            else
            {
                made.Append(start ? char.ToUpperInvariant(letter) : letter);
                start = false;
            }
        }
        if (made.Length == 0 || char.IsDigit(made[0])) made.Insert(0, '_');
        return made.ToString();
    }

    /// The world's schema as text: each component with its fields, as `name:kind`.
    static IEnumerable<(string Component, string[] Fields)> Schema(string schema) => schema.Split('\n')
        .Select(line => line.Trim().Split(' ')).Where(words => words[0].Length > 0)
        .Select(words => (words[0], words.Skip(1).ToArray()));

    static string Columns(string schema, List<string> wrong)
    {
        var code = new StringBuilder("#if !FROST_UNIT\nnamespace Coldwave\n{\n");
        var types = new Dictionary<string, string>();
        foreach (var (component, listed) in Schema(schema))
        {
            string type = Name(component);
            if (types.TryGetValue(type, out string? other))
            {
                wrong.Add($"the components `{other}` and `{component}` would both be `{type}Columns` in C#: rename one of them in the project");
                continue;
            }
            types[type] = component;
            // What every component's columns have, whatever its fields are called.
            var taken = new Dictionary<string, string>
            {
                ["Rows"] = "", [Fusion.SlotOfRow] = "", [Fusion.RowOfSlot] = "", [Fusion.UsesOfSlot] = "",
            };
            var fields = new List<(int At, string Name, string Type)>();
            for (int at = 0; at < listed.Length; at++)
            {
                string[] parts = listed[at].Split(':');
                string? span = parts[1] == "f64" ? "double" : parts[1] == "u32" ? "uint" : parts[1] == "f32" ? "float" : parts[1] == "i32" ? "int" : parts[1] == "bool" ? "bool" : null;
                if (span == null) continue;
                string name = Name(parts[0]);
                if (taken.TryGetValue(name, out string? first))
                {
                    wrong.Add(first == ""
                        ? $"`{parts[0]}` of `{component}` would be `{name}` in C#, which the columns of every component have already: rename the field in the project"
                        : $"`{first}` and `{parts[0]}` of `{component}` would both be `{name}` in C#: rename one of them in the project");
                    continue;
                }
                taken[name] = parts[0];
                fields.Add((at, name, $"System.Span<{span}>"));
            }
            int index = listed.Length;
            const string list = "System.ReadOnlySpan<int>";
            code.Append($"    public unsafe readonly ref struct {type}Columns\n    {{\n");
            code.Append("        /// How many things have this component: how long each of its columns is.\n");
            code.Append("        public readonly int Rows;\n");
            foreach (var field in fields) code.Append($"        public readonly {field.Type} {field.Name};\n");
            code.Append("        /// The world's own lists: the slot of the thing at each row; the row of each slot, or -1;\n");
            code.Append("        /// and how many times each slot has been used up. `Thing`, `Slot` and `Row` read them.\n");
            code.Append($"        public readonly {list} {Fusion.SlotOfRow}, {Fusion.RowOfSlot}, {Fusion.UsesOfSlot};\n");
            code.Append($"        public {type}Columns(void** columns, int* rows, int slots)\n        {{\n            Rows = rows[0];\n");
            foreach (var field in fields) code.Append($"            {field.Name} = new {field.Type}(columns[{field.At}], rows[0]);\n");
            code.Append($"            {Fusion.SlotOfRow} = new {list}(columns[{index}], rows[0]);\n");
            code.Append($"            {Fusion.RowOfSlot} = new {list}(columns[{index + 1}], rows[1]);\n");
            code.Append($"            {Fusion.UsesOfSlot} = new {list}(columns[{index + 2}], slots);\n");
            code.Append("        }\n    }\n");
            // Not `public`, so that none of them is taken for something the engine calls.
            code.Append($"    [FusionCompile]\n    public static class {type}Things\n    {{\n");
            code.Append("        /// The thing at a row.\n");
            code.Append($"        internal static Coldwave.Thing Thing(this {type}Columns part, int row)\n        {{\n"
                + $"            int slot = part.{Fusion.SlotOfRow}[row];\n"
                + $"            return new Coldwave.Thing {{ Place = slot + 1, Uses = part.{Fusion.UsesOfSlot}[slot] }};\n        }}\n");
            code.Append("        /// The row of a thing here, or -1 when it is gone or has not this component.\n");
            code.Append($"        internal static int Row(this {type}Columns part, Coldwave.Thing thing)\n        {{\n"
                + "            int slot = thing.Place - 1;\n"
                + $"            return (uint)slot < (uint)part.{Fusion.RowOfSlot}.Length && part.{Fusion.UsesOfSlot}[slot] == thing.Uses ? part.{Fusion.RowOfSlot}[slot] : -1;\n        }}\n");
            code.Append("        /// The slot of the thing at a row: what another component's `Row` takes, to go from a row\n");
            code.Append("        /// here to the same thing's row there without asking who the thing is.\n");
            code.Append($"        internal static int Slot(this {type}Columns part, int row) => part.{Fusion.SlotOfRow}[row];\n");
            code.Append("        /// The row here of the thing in a slot, or -1 when it has not this component.\n");
            code.Append($"        internal static int Row(this {type}Columns part, int slot) => (uint)slot < (uint)part.{Fusion.RowOfSlot}.Length ? part.{Fusion.RowOfSlot}[slot] : -1;\n");
            code.Append("    }\n");
        }
        return code.Append("}\n#endif\n").ToString();
    }

    static string Called(string? owner, string function) => owner == null ? "" : owner.Replace("global::", "") + "." + function;

    static string Entry(Step step, string schema, Step? scene, string? restore, string mayWrite, bool statics, (bool Coroutines, bool Jobs, bool Owners) resumes)
    {
        // A script with static fields the world keeps: put back before its code runs when
        // the world keeps others, handed out after it (`Fusion.Kept.cs`).
        string back = statics ? "            KeptStatics.Back();\n" : "", keep = statics ? "            KeptStatics.Keep();\n" : "";
        // Each parameter that is not the state struct is a component's columns: `types` is
        // the component as C# names it, `components` as the project does.
        var named = Schema(schema).GroupBy(one => Name(one.Component)).ToDictionary(group => group.Key, group => group.First().Component);
        string[] kinds = step.Parameters.Where(p => p != "ref")
            .Select(type => type.Split('.').Last())
            .Select(type => type.EndsWith("Columns") ? type.Substring(0, type.Length - "Columns".Length) : type)
            .ToArray();
        string[] components = kinds.Select(kind => named.TryGetValue(kind, out string? component) ? component : kind).ToArray();
        // Each with the fields of it the script may write, for the engine (`Written.cs`).
        var fields = Schema(schema).GroupBy(one => one.Component).ToDictionary(group => group.Key, group => group.First().Fields);
        string[] wanted = components.Select(component => Wanted(component, fields.TryGetValue(component, out string[]? own) ? own : new string[0], mayWrite)).ToArray();
        var types = new List<string> { "float" };
        var given = new List<string> { "dt" };
        int at = 0;
        foreach (string parameter in step.Parameters)
        {
            if (parameter == "ref")
            {
                types.Add("ref " + step.Kept);
                given.Add("ref kept");
                continue;
            }
            types.Add(kinds[at] + "Columns");
            given.Add($"new {kinds[at]}Columns(columns[{at}], rows + {2 * at}, slots)");
            at++;
        }
        types.Add("void");
        // A field crosses as a 64-bit float, which holds every `int` and `float` exactly. A
        // `Thing` crosses as the one number a Luau script has for it: how many times its
        // slot was used, times 2 to the 32, and the slot; no thing is -1.
        // A list crosses as how long it is: what it holds is asked of the engine before the
        // step (never null in a step: none kept is an empty list) and queued as one write after it.
        var reads = new StringBuilder();
        var writes = new StringBuilder();
        var fresh = new StringBuilder();
        for (int i = 0; i < step.Fields.Count; i++)
        {
            string name = step.Fields[i].Split(':')[0];
            string kind = step.Fields[i].Split(':')[1];
            string read = kind == "bool" ? $"state[{i}] != 0.0" : kind == "i32" ? $"(int)state[{i}]" : kind == "u32" ? $"(uint)state[{i}]" : kind == "f32" ? $"(float)state[{i}]"
                : kind == "thing" ? $"Kept(state[{i}])"
                : kind == "list_bool" ? $"Calls.Bools({i}, state[{i}])" : kind == "list_i32" ? $"Calls.Ints({i}, state[{i}])" : kind == "list_u32" ? $"Calls.Uints({i}, state[{i}])"
                : kind == "list_f32" ? $"Calls.Floats({i}, state[{i}])" : kind == "list_f64" ? $"Calls.Doubles({i}, state[{i}])" : $"state[{i}]";
            reads.Append($"            kept.{name} = {read};\n");
            string write = kind == "thing" ? $"            state[{i}] = Number(kept.{name});\n"
                : kind.StartsWith("list_") ? $"            state[{i}] = Writes.Kept({i}, kept.{name});\n"
                : $"            state[{i}] = kept.{name}{(kind == "bool" ? " ? 1.0 : 0.0" : "")};\n";
            writes.Append(write);
            fresh.Append(kind.StartsWith("list_") ? $"            state[{i}] = 0.0;\n" : write);
        }
        bool keeps = step.Kept != "";
        // Called through a pointer, so that the script's step is never folded into this
        // function: an error in it then still has its own line.
        string onScene = scene == null ? ""
            : $"            {scene.Owner}.OnScene(new string(name, 0, length){(scene.Kept != "" ? ", ref kept" : "")});\n";
        // Each entry first makes the engine's library's own of each script this one's: its
        // coroutines and jobs (`lib/ScriptOwn.cs`), under .NET in this process alone.
        const string enter = "#if FROST_JIT\n            ScriptOwn.Enter(own);\n#endif\n";
        return "namespace Coldwave\n{\n    public static unsafe class Entry\n    {\n"
            + "#if FROST_JIT\n        /// What the engine's library keeps for this script alone (`lib/ScriptOwn.cs`).\n        internal static readonly ScriptOwn own = new ScriptOwn();\n#endif\n"
            + "        public const bool Scenes = true;\n"
            + $"        public const bool Restores = {(restore != null ? "true" : "false")};\n"
            + "        public static void Drain() => Writes.End();\n"
            + "        public static void Restore()\n        {\n"
            + enter
            + (restore != null ? $"            {restore}.OnRestore();\n" : "")
            + "        }\n"
            + "        public static void Scene(double* state, char* name, int length)\n        {\n" + enter + "            Writes.Begin();\n            Calls.Anew();\n            Generated.Handles.Resolve();\n"
            + back
            + (scene != null && keeps ? $"            {step.Kept} kept = default;\n" + reads : "")
            + onScene
            + (scene != null && keeps ? writes.ToString() : "")
            + keep
            + "        }\n"
            + $"        public const string Wants = \"{string.Join("\\n", wanted)}\";\n"
            + $"        public const string Keeps = \"{string.Join("\\n", step.Fields)}\";\n"
            // The script's own functions these entries call, for an error whose stack names none.
            + $"        public const string In = \"{Called(step.Owner, "Step")}\\n{Called(scene?.Owner, "OnScene")}\\n{Called(restore, "OnRestore")}\";\n"
            + $"        static readonly delegate*<{string.Join(", ", types)}> step = &{step.Owner}.Step;\n"
            + "        public static void Fresh(double* state)\n        {\n"
            + enter
            + (keeps ? $"            var kept = new {step.Kept}();\n" + fresh : "")
            + "        }\n"
            + "        static Thing Kept(double number) => number <= -2.0 ? new Thing { Place = (int)number + 1 } : number < 0.0 ? default\n"
            + "            : new Thing { Place = (int)((ulong)number & 0xFFFFFFFF) + 1, Uses = (int)((ulong)number >> 32) };\n"
            + "        // A thing a step made crosses as -2 for the first, -3 for the next: the engine keeps\n"
            + "        // the thing it became once the step has returned.\n"
            + "        static double Number(Thing thing) => thing.Place == 0 ? -1.0 : thing.Place < 0 ? thing.Place - 1.0 : (uint)thing.Uses * 4294967296.0 + (uint)(thing.Place - 1);\n"
            + "        public static void Step(void*** columns, int* rows, int slots, double* state, float dt)\n        {\n" + enter + "            Writes.Begin();\n            Generated.Handles.Ready();\n"
            + back
            + (keeps ? $"            {step.Kept} kept = default;\n" + reads : "")
            + $"            step({string.Join(", ", given)});\n"
            // The script's coroutines go on after its step, in the same call (`lib/Coroutine.cs`).
            + (resumes.Coroutines ? "            Coroutine.Pass(dt);\n" : "")
            + (resumes.Owners ? "            Awaits.Owners();\n" : "")
            + (resumes.Jobs ? "            Awaits.Pass(dt);\n" : "")
            + (keeps ? writes.ToString() : "")
            + keep
            + "        }\n    }\n}\n";
    }
}
