# Jobs kept in the world

`jobs.cs` is one marked C# script whose shoal of five fish each swim on a job (an `async Job`
method, `lib/Job.cs`), led by one more that waits for the first of two to end
(`Job.Any`), then for both (`Job.All`), polls a third gate every three steps and waits for a
straggler it started: they wait for steps, for seconds and for each other, keep numbers, a
struct and a thing across their waits, and are all stopped every 97 steps and started
again. Under .NET each is the compiler's own async state machine, built by `JobBuilder`;
under Fusion it is the same state machine as a coroutine's (`fusion/resume.rs`). The two must
leave the same world after every step.

**Where each job waits is in the world.** The engine's `Awaits` keeps the jobs in static
fields, which each route hands to the world after every step: each job's frame as its
class, where it waits and what it will read again, its wait in a heap by the pass it is due,
and who waits for whom. So the checksum covers them, and a snapshot put back, a seek and a
rollback bring them back with everything else.

`checksums.txt` holds the whole world's checksum at steps 0–120, measured under .NET 11 on
macOS arm64 (`frost run --headless --steps N`). `frost_remote`'s `session::fusion` holds
Fusion to them through the page's own door in node, with the world put back twice, and as
the machine code `frost export` makes, every byte at every step. `replay` in `game.toml` is a
run of 600 steps, which `frost test` plays, putting the game back in the middle and playing
on. The tests never rewrite either.
