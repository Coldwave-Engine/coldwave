# A list of a dictionary's keys

`keys.cs` is one marked C# script that makes lists of dictionaries' keys and values
(`new List<string>(d.Keys)`, `new List<double>(d.Values)`), in the shape a 3D kart racer
prunes a dictionary as it boots: it goes over a copy of the keys and removes some from the
dictionary meanwhile (docs/fusion-native.md, "A list of a dictionary's keys"). Keys are
added, removed and cleared, so the order of the slots is not the order of adding.

`frost_remote`'s `session::fusion` holds the machine code `frost export` makes of it to
.NET, every byte of every column and what is kept, after each of 120 steps, and again put
back to steps 40 and 20. It has no recorded run of its own, so it is here and not in
`fixtures/csharp/`.
