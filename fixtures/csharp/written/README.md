# What a step writes down

`written.cs` asks the engine for changes .NET's library writes down and hands over later
(docs/fusion-native.md, "The write buffer"): every third step one is refused when
`World.Placed` hands it over, inside a `try` that catches `EngineError`, and what was asked
after it (a write, a thing made, a thing let go, an event) is dropped while the step goes
on; every step five are refused at once, as .NET's library asks them at once (names made as
the step runs, a value the field does not take, a part the game has not, a timer of no
time, a place in a game in 2D); timers make things to come; and a row of a column is
handed by `ref` to a method that finds a thing through a dictionary and the engine.

`replay` in `game.toml` is the run under `frost run`. The tests hold every other route to
it, the world after each of its 120 steps: compiled ahead of time for a desktop, Fusion's
machine code (and every byte of every column, beside .NET, in `frost_remote`'s
`session::fusion`), and in a browser as .NET and as Fusion's module. The tuning `fail`
makes a refusal nothing catches at step 10: 1 at a read, 2 when the step ends; that is held
to .NET's step, line and sentence.
