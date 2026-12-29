# Queries in a whole game

`queries.cs` is one marked C# script whose every step asks its foes, a list of objects in a
static field, with queries (`System.Linq`; docs/guide/guides/fusion.md, "Queries"): how many are
down, the nearest, the mean of those left, the names of the ones that shoot, a `foreach` over a
`Where` that hurts them, and a list and an array made of the answers and kept. Foes are
taken out and come in as it goes, so a list is asked after it changed, and once it is empty.

`frost_remote`'s `session::fusion` holds the machine code `frost export` makes of it to
.NET, every byte of every column and what is kept, after each of 120 steps, and again put
back to steps 40 and 20. It has no recorded run of its own, so it is here and not in
`fixtures/csharp/`.
