# A `ref` given back into an object's memory

`given.cs` is one marked C# script whose `Log.Emit` counts, writes and gives back by `ref`
the element it wrote, or a static field once the array is full: the shape a 3D kart racer
writes its events in (docs/fusion-native.md, "A `ref` given back into an object's
memory"). It is used on an object a static field holds, which the world keeps, and on one
made in the step; through a `ref` local and as a chain (`Emit(...).Text = ...`) that writes
a text made in the step; with two `ref`s to one element; with the array replaced while a
`ref` into the old one is held; and through `Again`, which gives what `Emit` gives.

`frost_remote`'s `session::fusion` holds the machine code `frost export` makes of it to
.NET, every byte of every column and what is kept, after each of 120 steps, and again put
back to steps 40 and 20. It has no recorded run of its own, so it is here and not in
`fixtures/csharp/`.
