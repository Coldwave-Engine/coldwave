# Saves in a step

`saves.cs` is one marked C# script that reads, writes and empties the game's saves in its
step, in the shapes a 3D kart racer keeps its progress in: `Save.Get` of a slot that holds
nothing and of one that holds a table, `Save.Set` of `new Table().Set(...)` chains of
numbers, truths and texts (a text that is none among them), `Remove`, `Save.Delete` and
`Save.Slots` (docs/fusion-native.md, "Saves"). What a step reads back is what an earlier
step kept.

`frost_remote`'s `session::fusion` holds the machine code `frost export` makes of it to
.NET, every byte of every column, after each of 120 steps, and again put back to steps 40
and 20. It has no recorded run of its own, so it is here and not in `fixtures/csharp/`.
