# The packages a game in C# on a phone reads

What `frost export ios` and `frost export android` of a game in C# read beyond the .NET SDK,
fetched once from nuget.org (`https://api.nuget.org/v3/index.json`, and no other source)
with `--fetch` into frost's cache, and read from there by every later export with nothing
fetched. No .NET workload is installed. Their version is `phone::NATIVE_AOT`
(`crates/frost_script/src/csharp/phone.rs`); an SDK of another is refused.

| Package | Version | `.nupkg` bytes | For |
| --- | --- | --- | --- |
| Microsoft.NETCore.App.Runtime.NativeAOT.iossimulator-arm64 | 11.0.0 | 28,062,238 | `frost export ios` (the simulator) |
| Microsoft.NETCore.App.Runtime.NativeAOT.ios-arm64 | 11.0.0 | 28,040,896 | `frost export ios --device` |
| Microsoft.NETCore.App.Runtime.NativeAOT.linux-bionic-arm64 | 11.0.0 | 28,388,642 | `frost export android` |

Each is about 100 MB unpacked. The compiler is the machine's own: the .NET SDK 11.0.1xx has
`runtime.osx-arm64.Microsoft.DotNet.ILCompiler` and `Microsoft.DotNet.ILCompiler` 11.0.0
beside it (Homebrew's does, in `libexec/packs` and `libexec/library-packs`), and it compiles
for every phone above. The ids are what a publish of the scripts' project names as missing
when its only source is the SDK's own folder (`PublishAot` and `PublishAotUsingRuntimePack`,
as Microsoft's guide to Native AOT on iOS-like platforms has it).
