# Static fields that let go of what they held

`churn.cs` is a marked C# script whose class keeps, in static fields, things it lets go
of again: two strings made anew every step, a list of strings and one of numbers that grow
for 48 steps and are cut back for 16, a dictionary whose keys come and go and are all
taken out every 301 steps, boxes and barrels (two classes below an abstract one, a barrel
holding the crate of the next bay) put into eight bays where others were and into a
dictionary by their tags, a chain of notes cut to twenty every 50 steps, an array made
again in another length every seventh step, an array made anew every step, and a stamp,
an object of no fields, made right before a note. `tide.cs` is a second script of the
same game, and so of the same module under Fusion, with a string and a list of waves of
its own (two classes below an abstract one, numbered as the first script's are). Under .NET what is let go of is the
runtime's to collect. Under Fusion it is in the module's persistent heap, 1 MiB, which
the module collects between steps (docs/fusion-native.md, "The collector"): this game
makes about 1,800 bytes of it a step, so a module with no collector stops at step 583
with the heap full, and one with it collects in steps 293, 579, 876 and so on (once more
than half of the heap is used), each time keeping the 6,000 to 9,000 bytes the static
fields of the two scripts still reach.

`checksums.txt` holds the whole world's checksum at every fiftieth step from 0 to 3,000,
measured under .NET 11 on macOS arm64. `frost_remote`'s `session::fusion` holds Fusion to
them: as the machine code `frost export` makes, every byte of the world equal to .NET's
after each of the 3,000 steps, and again for 330 steps from a snapshot of every 211th step
put back; and through the page's own door in node for 920 steps, put back to steps 100,
300, 310 and 600 (before a collection and after one) and played on for 320, over the next
collection. The same tests pass, with the same checksums, when the module collects before
every step (`FROST_FUSION_COLLECT=every`, a test's switch). `replay` in `game.toml` is a
run of 1,200 steps, which `frost test` plays as every other fixture. The tests never
rewrite either.
