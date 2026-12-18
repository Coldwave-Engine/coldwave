# An element handed by `in`

`looked.cs` is one marked C# script that hands elements of an object's array by `in`, in
the shape a 3D kart racer reads its step's events (docs/fusion-native.md, "An element
handed by `in`"): a loop over the array, each element read by a method that hands it on by
`in`, writes another array and makes text; the place found in its turn after a call that
changes the count its index is worked out from; a struct inside an element; an element of
an array made in the step; and what the script keeps (`[State]`) handed by `in`, with a `ref` local bound to a
struct in it handed on by `ref` and by `in`.

`frost_remote`'s `session::fusion` holds the machine code `frost export` makes of it to
.NET, every byte of every column and what is kept, after each of 120 steps, and again put
back to steps 40 and 20. It has no recorded run of its own, so it is here and not in
`fixtures/csharp/`.
