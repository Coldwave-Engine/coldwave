# Generics and dictionaries

`generics.cs` is one marked C# script whose step uses, every step, generics of its own and
dictionaries: a generic struct whose method changes it (`Extreme<float>`, with .NET's generic
maths), a generic class whose objects the step makes (`Ring<int>`), generic methods through a
constraint (`Larger<int>`) and over a list (`Total<float>`), and three dictionaries, of `int`
and of `string` keys, filled, gone over in order, emptied of a key and given a new one in the
slot it left. Under Fusion each generic is written once for each type it is used with and
every dictionary comes from the step's arena (docs/fusion-native.md, "The step's
arena", Generics and Dictionaries); under .NET they are .NET's own. The two must leave the same world.

`checksums.txt` holds the whole world's checksum at steps 0–120, measured under .NET 11 on
macOS arm64. The gates hold Fusion to them: the page's own door in node (`frost_remote`'s
`session::fusion`), the machine code `frost export` makes and plays, and the web player.
`replay` in `game.toml` is the run's checksum, so `frost test` plays it as every other
fixture. The tests never rewrite either.
