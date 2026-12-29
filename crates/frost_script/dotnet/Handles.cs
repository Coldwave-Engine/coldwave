// Literal call sites become compile-time interceptors. The original source and its
// sequence points stay intact; computed names still call World directly. And .NET's methods
// the engine has its own of are pointed at its own (`Redirects`), on every route.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.CodeAnalysis.CSharp.Syntax;
using Microsoft.CodeAnalysis.Operations;

public sealed partial class Bindings
{
    sealed class Site
    {
        public string Method = "", Component = "", Field = "", Versioned = "", ValueType = "";
        public int Line, Column;
    }

    static Site? Literal(GeneratorSyntaxContext found, System.Threading.CancellationToken cancel)
    {
        var syntax = (InvocationExpressionSyntax)found.Node;
        if (found.SemanticModel.GetOperation(syntax, cancel) is not IInvocationOperation op) return null;
        var method = op.TargetMethod;
        if (method.ContainingType.ToDisplayString() != "Coldwave.World"
            || !(method.Name == "Get" || method.Name == "GetBool" || method.Name == "Has" || method.Name == "Set")) return null;
        string? Text(string name)
        {
            var value = op.Arguments.FirstOrDefault(a => a.Parameter?.Name == name)?.Value;
            return value?.Syntax is LiteralExpressionSyntax literal && literal.IsKind(SyntaxKind.StringLiteralExpression)
                ? literal.Token.ValueText : null;
        }
        string? component = Text("component");
        string? field = method.Name == "Has" ? "" : Text("field");
        if (component == null || field == null) return null;
#pragma warning disable RSEXPERIMENTAL002
        var location = found.SemanticModel.GetInterceptableLocation(syntax, cancel);
#pragma warning restore RSEXPERIMENTAL002
        if (location == null) return null;
        var place = syntax.GetLocation().GetLineSpan().StartLinePosition;
        return new Site { Method = method.Name, Component = component, Field = field,
            Versioned = location.Version + ", " + SymbolDisplay.FormatLiteral(location.Data, true),
            Line = place.Line + 1, Column = place.Character + 1,
            ValueType = method.Name == "Set" ? method.Parameters[3].Type.ToDisplayString() : "" };
    }

    static string Handles(IEnumerable<Site> sites)
    {
        var code = new StringBuilder("[assembly: System.Runtime.CompilerServices.DisableRuntimeMarshalling]\nnamespace System.Runtime.CompilerServices {\n"
            + "[System.AttributeUsage(System.AttributeTargets.Method, AllowMultiple = true)]\n"
            + "internal sealed class InterceptsLocationAttribute : System.Attribute {\n"
            + "public InterceptsLocationAttribute(int version, string data) { } } }\n"
            + "namespace Coldwave.Generated { internal static class Handles {\n");
        var resolve = new StringBuilder();
        int index = 0;
        foreach (var site in sites)
        {
            string name = "h" + index++;
            string component = SymbolDisplay.FormatLiteral(site.Component, true);
            string field = SymbolDisplay.FormatLiteral(site.Field, true);
            code.Append($"static readonly Coldwave.FieldSite {name} = new({component}, {field}, {(site.Method == "Has" ? "true" : "false")}, {site.Line}, {site.Column});\n");
            resolve.Append($"{name}.Resolve();\n");
            string result = site.Method == "Has" || site.Method == "GetBool" ? "bool" : site.Method == "Set" ? "void" : "double";
            string parameters = "Coldwave.Thing thing, string component" + (site.Method == "Has" ? "" : ", string field");
            string args = "thing";
            if (site.Method == "Set")
            {
                parameters += $", {site.ValueType} value, int line";
                args += ", value, line";
            }
            code.Append($"[System.Runtime.CompilerServices.InterceptsLocation({site.Versioned})]\n"
                + $"internal static {result} Call{index}({parameters}) => {name}.{site.Method}({args});\n");
        }
        code.Append("static bool ready;\ninternal static void Ready() { if (!ready) Resolve(); }\ninternal static void Resolve() {\n" + resolve + "ready = true;\n}\n} }\n");
        return code.ToString();
    }

    /// .NET's methods the engine points at its own, by .NET's method and the engine's type,
    /// whose method has the same name and takes the same. On .NET's routes the generator
    /// writes an interceptor at every call of the game's (`Pointed`); Fusion compiles the
    /// engine's method in its place (`Fusion.Walk.cs`). So the game's source is untouched and
    /// every route runs the one method. A number's bits first (docs/csharp.md, "A number's
    /// bits"), then the system's maths that no two systems compute alike: musl's, in C#
    /// (`lib/Musl.cs`), in place of `Math`'s and `MathF`'s.
    internal static readonly Dictionary<string, string> Redirects = new Dictionary<string, string>
    {
        ["System.BitConverter.SingleToInt32Bits(float)"] = "Coldwave.NumberBits",
        ["System.BitConverter.SingleToUInt32Bits(float)"] = "Coldwave.NumberBits",
        ["System.BitConverter.DoubleToInt64Bits(double)"] = "Coldwave.NumberBits",
        ["System.BitConverter.DoubleToUInt64Bits(double)"] = "Coldwave.NumberBits",
        ["System.BitConverter.Int32BitsToSingle(int)"] = "Coldwave.NumberBits",
        ["System.BitConverter.UInt32BitsToSingle(uint)"] = "Coldwave.NumberBits",
        ["System.BitConverter.Int64BitsToDouble(long)"] = "Coldwave.NumberBits",
        ["System.BitConverter.UInt64BitsToDouble(ulong)"] = "Coldwave.NumberBits",
        ["System.BitConverter.HalfToInt16Bits(System.Half)"] = "Coldwave.NumberBytes",
        ["System.BitConverter.HalfToUInt16Bits(System.Half)"] = "Coldwave.NumberBytes",
        ["System.BitConverter.GetBytes(float)"] = "Coldwave.NumberBytes",
        ["System.BitConverter.GetBytes(double)"] = "Coldwave.NumberBytes",
        ["System.BitConverter.GetBytes(System.Half)"] = "Coldwave.NumberBytes",
        ["System.BitConverter.TryWriteBytes(System.Span<byte>, float)"] = "Coldwave.NumberBytes",
        ["System.BitConverter.TryWriteBytes(System.Span<byte>, double)"] = "Coldwave.NumberBytes",
        ["System.BitConverter.TryWriteBytes(System.Span<byte>, System.Half)"] = "Coldwave.NumberBytes",
        ["System.Math.CopySign(double, double)"] = "Coldwave.Exact", ["double.CopySign(double, double)"] = "Coldwave.Exact",
        ["System.MathF.CopySign(float, float)"] = "Coldwave.Exact", ["float.CopySign(float, float)"] = "Coldwave.Exact",
        ["System.Math.Sin(double)"] = "Coldwave.Musl", ["double.Sin(double)"] = "Coldwave.Musl",
        ["System.MathF.Sin(float)"] = "Coldwave.Musl", ["float.Sin(float)"] = "Coldwave.Musl",
        ["System.Math.Cos(double)"] = "Coldwave.Musl", ["double.Cos(double)"] = "Coldwave.Musl",
        ["System.MathF.Cos(float)"] = "Coldwave.Musl", ["float.Cos(float)"] = "Coldwave.Musl",
        ["System.Math.SinCos(double)"] = "Coldwave.Exact", ["double.SinCos(double)"] = "Coldwave.Exact",
        ["System.MathF.SinCos(float)"] = "Coldwave.Exact", ["float.SinCos(float)"] = "Coldwave.Exact",
        ["System.Math.Tan(double)"] = "Coldwave.Musl", ["double.Tan(double)"] = "Coldwave.Musl",
        ["System.MathF.Tan(float)"] = "Coldwave.Musl", ["float.Tan(float)"] = "Coldwave.Musl",
        ["System.Math.Atan(double)"] = "Coldwave.Musl", ["double.Atan(double)"] = "Coldwave.Musl",
        ["System.MathF.Atan(float)"] = "Coldwave.Musl", ["float.Atan(float)"] = "Coldwave.Musl",
        ["System.Math.Atan2(double, double)"] = "Coldwave.Musl", ["double.Atan2(double, double)"] = "Coldwave.Musl",
        ["System.MathF.Atan2(float, float)"] = "Coldwave.Musl", ["float.Atan2(float, float)"] = "Coldwave.Musl",
        ["System.Math.Exp(double)"] = "Coldwave.Musl", ["double.Exp(double)"] = "Coldwave.Musl",
        ["System.MathF.Exp(float)"] = "Coldwave.Musl", ["float.Exp(float)"] = "Coldwave.Musl",
        ["System.Math.Log(double)"] = "Coldwave.Musl", ["double.Log(double)"] = "Coldwave.Musl",
        ["System.MathF.Log(float)"] = "Coldwave.Musl", ["float.Log(float)"] = "Coldwave.Musl",
        ["System.Math.Pow(double, double)"] = "Coldwave.Musl", ["double.Pow(double, double)"] = "Coldwave.Musl",
        ["System.MathF.Pow(float, float)"] = "Coldwave.Musl", ["float.Pow(float, float)"] = "Coldwave.Musl",
    };

    /// The engine's type a method of .NET's is pointed at, or none.
    internal static string? Redirected(IMethodSymbol method) => method.IsStatic
        && Redirects.TryGetValue($"{method.ContainingType.ToDisplayString()}.{method.Name}({string.Join(", ", method.Parameters.Select(p => p.Type.ToDisplayString()))})", out string? to) ? to : null;

    /// A call of the game's of one of those: the engine's method's interceptor, less its
    /// name, and where the call is.
    static (string Method, string Versioned)? Pointing(GeneratorSyntaxContext found, System.Threading.CancellationToken cancel)
    {
        var syntax = (InvocationExpressionSyntax)found.Node;
        if (found.SemanticModel.GetOperation(syntax, cancel) is not IInvocationOperation op || Redirected(op.TargetMethod) is not string to) return null;
#pragma warning disable RSEXPERIMENTAL002
        var location = found.SemanticModel.GetInterceptableLocation(syntax, cancel);
#pragma warning restore RSEXPERIMENTAL002
        if (location == null) return null;
        IMethodSymbol method = op.TargetMethod;
        string Type(ITypeSymbol type) => type.ToDisplayString(SymbolDisplayFormat.FullyQualifiedFormat);
        string How(IParameterSymbol p) => p.RefKind switch { RefKind.Ref => "ref ", RefKind.Out => "out ", RefKind.In => "in ", _ => "" };
        string declared = $"{Type(method.ReturnType)} {{0}}({string.Join(", ", method.Parameters.Select(p => $"{How(p)}{Type(p.Type)} @{p.Name}"))})"
            + $" => global::{to}.{method.Name}({string.Join(", ", method.Parameters.Select(p => $"{How(p)}@{p.Name}"))});";
        return (declared, location.Version + ", " + SymbolDisplay.FormatLiteral(location.Data, true));
    }

    /// One interceptor for each of .NET's methods the game calls that the engine has its own
    /// of, at every place it calls it.
    static string Pointed(IEnumerable<(string Method, string Versioned)> sites)
    {
        var code = new StringBuilder("namespace Coldwave.Generated { internal static class Pointed {\n");
        int index = 0;
        foreach (var calls in sites.GroupBy(site => site.Method).OrderBy(calls => calls.Key, StringComparer.Ordinal))
        {
            foreach (var site in calls) code.Append($"[System.Runtime.CompilerServices.InterceptsLocation({site.Versioned})]\n");
            code.Append("internal static ").Append(string.Format(calls.Key, "To" + index++)).Append('\n');
        }
        return code.Append("} }\n").ToString();
    }
}
