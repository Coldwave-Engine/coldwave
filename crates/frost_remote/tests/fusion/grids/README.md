# Arrays of two ranks

`grids.cs` is one marked C# script with arrays of two ranks (`T[,]`) in the shapes a 3D
kart racer writes them (docs/fusion-native.md, "Arrays of two ranks"): a static table of
rows of values read by a row the step works out, and an object's `int[races, karts]` made
in its constructor, filled in loops, written and compared; with a compound write whose
index is worked out by a call that changes what is read next, a `ref` to an element, one
handed by `in`, the sizes read back (`Length`, `GetLength`) and the array in a static field
replaced by one of another shape.

`frost_remote`'s `session::fusion` holds the machine code `frost export` makes of it to
.NET, every byte of every column and what is kept, after each of 120 steps, and again put
back to steps 40 and 20. It has no recorded run of its own, so it is here and not in
`fixtures/csharp/`.
