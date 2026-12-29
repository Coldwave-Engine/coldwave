# A step's parts made into one thing, and loops of sound

`bundled.cs` is one marked C# script in the shapes a 3D action game has its effects and its
sounds in: a `readonly ref struct` of the parts a step is lent, beside them a struct of the
script's, a `Thing` and a text, made with a constructor of its own and handed on by `in`
(docs/fusion-native.md, "Bundles"), and `Sound.Loop` in every form, its number kept in a
column, in the kept struct and through `.Id`, set and stopped later.

`frost_remote`'s `session::fusion` holds the machine code `frost export` makes of it to
.NET, every byte of every column and every sound asked for, after each of 120 steps. It has
no recorded run of its own, so it is here and not in `fixtures/csharp/`.
