# Passes, constructors handed on, and `lock`

`passes.cs` is a marked C# script with a `break` that leaves a `switch` from inside one
of a section's statements (in an `if`, after a loop of the section's own whose `break`
leaves that loop, in a `foreach`, on a string), a class whose constructors hand on to each
other (`: this(...)`, twice over, with a value left out and one named, down to the one that
calls the class above's), and a cache of objects in a static dictionary filled under
`lock`, left with `return` from inside it, in the shapes a 3D kart racer has them
(docs/fusion-native.md, "A `break` inside a section", "A constructor that hands on to
another", "`lock`"). A field given its value where it is declared counts how many objects
were made, so a constructor that gave the fields their values twice would show.

`frost_remote`'s `session::fusion` holds the machine code `frost export` makes of it to
.NET, every byte of every column and what is kept, after each of 120 steps, and again put
back to steps 40 and 20. It has no recorded run of its own, so it is here and not in
`fixtures/csharp/`.
