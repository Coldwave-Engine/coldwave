# Arrays of numbers written in the script

`constants.cs` is one marked C# script whose static fields are large tables of numbers written
in the script, the shape a game keeps its constant data in: whole numbers of 32 and 64 bits,
floats and doubles (a not-a-number, a negative zero, the smallest and the largest among them),
characters, truths and bytes, a table that is partly numbers and partly worked out,
short ones and one made anew in every step (docs/fusion-native.md, "Constant arrays"). Each
step reads them and changes elements of those the world keeps.

`frost_remote`'s `session::fusion` holds the machine code `frost export` makes of it to
.NET, every byte of every column, after each of 120 steps, and again put back to steps 40
and 20. It has no recorded run of its own, so it is here and not in `fixtures/csharp/`.
