# What a script does as a scene starts

`scenes.cs` is one marked C# script with an `OnScene`. As each scene starts it counts the
scenes in what the script keeps, makes a thing under a name of the scene's and keeps it,
moves the scene's own post, and writes the scene's name into a static field; its step finds
that thing by the name, writes on the post, and every 17 steps loads the other scene
(`first.toml`, `second.toml`), so `OnScene` runs eight times in the 120 steps. Under Fusion
`OnScene` is a way into the module of the step's shape, and asks the engine for the scene's
name as it begins (docs/fusion-native.md, "As a scene starts"); under .NET it is handed it.

`replay` in `game.toml` is the run under `frost run`. The tests hold every other route to
it, the world after each of its 120 steps: compiled ahead of time for a desktop, Fusion's
machine code (and every byte of every column, beside .NET, in `frost_remote`'s
`session::fusion`), and in a browser as .NET and as Fusion's module.
