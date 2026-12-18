# Two scripts' coroutines and jobs, interleaved

`ants.cs` and `bees.cs` each start, wait on and resume coroutines and jobs (`lib/Coroutine.cs`,
`lib/Job.cs`) in the same steps: waits of steps and of seconds, a job that waits for the first
of two and then for both, a coroutine stopped partway, and every job of the bees stopped every
53 steps. Both call `lib/Beat.cs`, a library whose `Begin` starts a coroutine in the script that
calls it. The ants say what they do as events the bees read in the same step; the ants read
where the bees are from the world.

**Each script's coroutines and jobs are its own.** The engine's `Coroutine` and `Awaits` keep
them per script: a script's step resumes only its own, and the library's coroutine runs in the
script that started it. The world keeps each script's where they stopped, so the checksum
covers them, and a snapshot put back, a seek and a rollback bring them back.

`checksums.txt` holds the whole world's checksum at steps 0–120, measured under .NET 11 on
macOS arm64 (`frost run --headless --steps N`) before the engine's library was compiled once
for a game. `frost_remote`'s `session::fusion` holds Fusion's machine code to them every step;
`replay` in `game.toml` is a run of 600 steps, which `frost test` plays and `frost test
--exported` holds in an exported player, and the C# web tests in Chrome. The tests never
rewrite either.
