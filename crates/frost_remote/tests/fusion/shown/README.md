# Read-only lists and dictionaries

`shown.cs` is one marked C# script that keeps its tables as `IReadOnlyList<T>` and
`IReadOnlyDictionary<K, V>`, in the shapes a 3D kart racer keeps them in: names as
`IReadOnlyList<string> Names => labels` of an array, a dictionary of records made with
`new Dictionary<...> { ... }`, one whose values are arrays, a list handed out read-only and
grown behind it, one given both an array made where it is given and a list, and a method
that takes one (docs/fusion-native.md, "Read-only lists and dictionaries"); it pads its
names with `PadLeft` and `PadRight` as a results table does. What is read
through the interface is what was written through the array, the list or the dictionary.

`frost_remote`'s `session::fusion` holds the machine code `frost export` makes of it to
.NET, every byte of every column and what is kept, after each of 120 steps, and again put
back to steps 40 and 20. It has no recorded run of its own, so it is here and not in
`fixtures/csharp/`.
