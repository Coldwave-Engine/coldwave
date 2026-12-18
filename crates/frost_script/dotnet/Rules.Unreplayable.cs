// The rule that a game reads no clock and no chance of the machine's (CW105). Compiled into
// the generator with every other refusal of a script (`Scripts.Refusals.cs`), and alone into
// `Coldwave.Rules.dll` (`src/csharp/sdk.rs`), which `frost test` gives a game's unit tests
// as an analyzer: a test that reads the clock or draws unseeded numbers is told the same.
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.Diagnostics;
using Microsoft.CodeAnalysis.Operations;
using System.Collections.Immutable;

/// A game is the same on every run because it reads nothing but its inputs: no clock and no
/// chance of the machine's. So what reads the machine's clock or draws an unseeded number is
/// an error on the script's own line (CW105), in a sentence that says what to use instead:
/// `DateTime.Now`, `UtcNow` and `Today` (and `DateTimeOffset`'s), `Environment.TickCount`
/// and `TickCount64`, a `Stopwatch` of any kind, `new Random()` with no seed and
/// `Random.Shared`, and `Guid.NewGuid()`. A replay, a rollback and a networked game played
/// on another machine would each read another number there and go another way. The
/// machine's time zone is the same kind of thing (`TimeZoneInfo.Local`, a zone found by its
/// name, `ToLocalTime`, a `DateTime`'s `ToUniversalTime`), and a game in a browser has none:
/// the runtime linked for a web page is linked without them (`csharp/ahead.rs`).
[DiagnosticAnalyzer(LanguageNames.CSharp)]
public sealed class Unreplayable : DiagnosticAnalyzer
{
    static readonly DiagnosticDescriptor Outside = new DiagnosticDescriptor(
        "CW105", "Time or chance from outside the game", "{0}", "Coldwave", DiagnosticSeverity.Error, isEnabledByDefault: true, customTags: WellKnownDiagnosticTags.NotConfigurable);

    public override ImmutableArray<DiagnosticDescriptor> SupportedDiagnostics => ImmutableArray.Create(Outside);

    const string Clock = "reads the machine's clock, which a replay, a rollback and another player's machine read otherwise, so the game would go another way on each: count the steps, or add up the `dt` each `Step` is given, for time";
    const string Zone = "reads the machine's time zone, which another player's machine has otherwise and a game in a browser has not at all, so the game would go another way on each: keep a time as steps counted or `dt` added up, and a date the game needs as numbers of its own";
    const string Chance = "draws from a source no replay has, so the game would go another way on each run: `World.Random` is the game's own seeded source, the same on every machine";

    static bool In(ISymbol? symbol, string space, string type) =>
        symbol?.ContainingType is { Name: var name, ContainingNamespace: var ns } && name == type && ns?.ToDisplayString() == space;

    static string? Said(ISymbol symbol)
    {
        string name = symbol.Name;
        if ((In(symbol, "System", "DateTime") || In(symbol, "System", "DateTimeOffset")) && (name == "Now" || name == "UtcNow" || name == "Today"))
            return $"`{symbol.ContainingType.Name}.{name}` {Clock}";
        if (In(symbol, "System", "Environment") && (name == "TickCount" || name == "TickCount64"))
            return $"`Environment.{name}` {Clock}";
        if (In(symbol, "System.Diagnostics", "Stopwatch"))
            return $"a `Stopwatch` {Clock}";
        if (In(symbol, "System", "TimeZoneInfo") && name is "Local" or "FindSystemTimeZoneById" or "TryFindSystemTimeZoneById" or "GetSystemTimeZones" or "ConvertTimeBySystemTimeZoneId" or "ClearCachedData")
            return $"`TimeZoneInfo.{name}` {Zone}";
        if (In(symbol, "System", "TimeZone") && name == "CurrentTimeZone")
            return $"`TimeZone.{name}` {Zone}";
        if ((In(symbol, "System", "DateTime") && name is "ToLocalTime" or "ToUniversalTime") || (In(symbol, "System", "DateTimeOffset") && name is "ToLocalTime" or "LocalDateTime"))
            return $"`{symbol.ContainingType.Name}.{name}` {Zone}";
        if (In(symbol, "System", "Random") && name == "Shared")
            return $"`Random.Shared` {Chance}";
        if (In(symbol, "System", "Guid") && name == "NewGuid")
            return $"`Guid.NewGuid()` {Chance}";
        return null;
    }

    public override void Initialize(AnalysisContext context)
    {
        context.EnableConcurrentExecution();
        context.ConfigureGeneratedCodeAnalysis(GeneratedCodeAnalysisFlags.None);
        context.RegisterOperationAction(found =>
        {
            ISymbol? symbol = found.Operation switch
            {
                IPropertyReferenceOperation property => property.Property,
                IInvocationOperation called => called.TargetMethod,
                IMethodReferenceOperation taken => taken.Method,
                _ => null,
            };
            if (symbol != null && Said(symbol) is string said)
                found.ReportDiagnostic(Diagnostic.Create(Outside, found.Operation.Syntax.GetLocation(), said));
        }, OperationKind.PropertyReference, OperationKind.Invocation, OperationKind.MethodReference);
        context.RegisterOperationAction(found =>
        {
            var made = (IObjectCreationOperation)found.Operation;
            INamedTypeSymbol? type = made.Constructor?.ContainingType;
            string? said = type switch
            {
                { Name: "Random", ContainingNamespace: var ns } when ns?.ToDisplayString() == "System" && made.Arguments.Length == 0
                    => $"`new Random()` with no seed {Chance}",
                { Name: "Stopwatch", ContainingNamespace: var ns } when ns?.ToDisplayString() == "System.Diagnostics"
                    => $"a `Stopwatch` {Clock}",
                _ => null,
            };
            if (said != null) found.ReportDiagnostic(Diagnostic.Create(Outside, made.Syntax.GetLocation(), said));
        }, OperationKind.ObjectCreation);
    }
}
