# Coroutines kept in the world

`routines.cs` is one marked C# script whose shoal of five fish each swim on a coroutine,
led by one more that starts and stops a third kind as it goes: they wait for the next step,
for steps and for seconds, keep numbers, a struct and a thing across their waits, and are
all stopped every 97 steps and started again. Under .NET each is the compiler's own
iterator; under Fusion it is a state machine whose locals are fields of an object in the
module's persistent heap (`fusion/resume.rs`). The two must leave the same world after
every step.

**Where each coroutine stopped is in the world.** The engine's `Coroutine` keeps them in
static fields, which each route hands to the world after every step (`static fields`, one
text under the script's state): each coroutine as its class, where it stopped and what it
will read again, the rest zero (`Fusion.Coroutines.cs`). So the checksum covers them, and a
snapshot put back, a seek and a rollback bring them back with everything else.

`checksums.txt` holds the whole world's checksum at steps 0–120, measured under .NET 11 on
macOS arm64 (`frost run --headless --steps N`). `frost_remote`'s `session::fusion` holds
Fusion to them through the page's own door in node, with the world put back twice, and as
the machine code `frost export` makes, every byte at every step. `replay` in `game.toml` is a
run of 600 steps, which `frost test` plays, putting the game back in the middle and playing
on. The tests never rewrite either.
