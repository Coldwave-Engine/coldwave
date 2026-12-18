# Texts a step makes, handed to the engine

`texts.cs` is one marked C# script whose step hands the engine texts it makes while it
runs: a text field written with a line of numbers, things found by names it joins, a thing
made under such a name and found by it steps later, an event, a tween's fields and a
printed line. Under Fusion each is a string of the step's arena, copied into the call's
buffer (docs/fusion-native.md, "Calls into the engine"); under .NET a `string`. The two
must leave the same world after every step.

`frost_remote`'s `session::fusion` holds the machine code `frost export` makes of it to
.NET, every byte of every column and what is kept, after each of 120 steps. It has no
recorded run of its own, so it is here and not in `fixtures/csharp/`.
