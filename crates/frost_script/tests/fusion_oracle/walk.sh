#!/usr/bin/env bash
# Test only: build the repository's generator and walk using the installed SDK, offline.
# walk.sh OUT builds the driver; it downloads nothing and writes only under OUT.
set -eu
out="$1"
engine="$(cd "$(dirname "$0")/../../dotnet" && pwd)"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
sdk="$(dotnet --list-sdks | tail -1)"
version="${sdk%% *}"
base="${sdk#*[}"; base="${base%]}"
root="${base%/sdk}"
compiler="$base/$version/Roslyn/bincore"
framework="$(ls -d "$root"/packs/Microsoft.NETCore.App.Ref/*/ref/net* | sort -V | tail -1)"
printf -- '-r:"%s"\n' "$framework"/*.dll > "$out/references.rsp"
resources=()
for file in "$engine"/lib/*.cs; do resources+=("-resource:$file,Coldwave.Lib.${file##*/}"); done
dotnet "$compiler/csc.dll" -nologo -target:library -langversion:latest -nullable:enable -deterministic+ \
    "@$out/references.rsp" "-r:$compiler/Microsoft.CodeAnalysis.dll" "-r:$compiler/Microsoft.CodeAnalysis.CSharp.dll" \
    "-out:$out/Coldwave.Generator.dll" "${resources[@]}" "$engine/Generator.cs" "$engine/Owned.cs" "$engine/Handles.cs" "$engine/Written.cs" "$engine"/Fusion.*.cs
source="$(cd "$(dirname "$0")" && pwd)"
dotnet "$compiler/csc.dll" -nologo -target:exe -langversion:latest -nullable:enable -deterministic+ \
    "@$out/references.rsp" "-r:$compiler/Microsoft.CodeAnalysis.dll" "-r:$compiler/Microsoft.CodeAnalysis.CSharp.dll" \
    "-r:$out/Coldwave.Generator.dll" "-out:$out/Walk.dll" "$source/Walk.cs"
major="${version%%.*}"
# Invariant globalization, as the engine starts .NET for a game (`src/csharp/sdk.rs`) and as
# every export of one is compiled: what `--run` says is what a game's C# gets on every route.
printf '{"runtimeOptions":{"tfm":"net%s.0","framework":{"name":"Microsoft.NETCore.App","version":"%s.0.0"},"configProperties":{"System.Globalization.Invariant":true,"System.Globalization.PredefinedCulturesOnly":true}}}\n' "$major" "$major" > "$out/Walk.runtimeconfig.json"
printf '%s\n' "$compiler" > "$out/compiler.txt"
# What the SDK itself defines for a script's project built as an export builds it (Release),
# asked of MSBuild and not written here: the walk parses with them, as the engine's does
# (`src/csharp/sdk.rs`'s `defined`). Evaluated only; nothing is restored or fetched.
mkdir -p "$out/defined"
printf '<Project Sdk="Microsoft.NET.Sdk"><PropertyGroup><TargetFramework>net%s.0</TargetFramework></PropertyGroup></Project>\n' "$major" > "$out/defined/defined.csproj"
DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1 dotnet msbuild "$out/defined/defined.csproj" -nologo \
    -nodeReuse:false -t:AddImplicitDefineConstants -getProperty:DefineConstants -p:Configuration=Release \
    > "$out/defined.txt"
