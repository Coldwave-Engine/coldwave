# What a class keeps in static fields

`statics.cs` is one marked C# script whose class keeps, in static fields, numbers, a
truth, a `long`, a `char`, an `enum`, a struct, a nullable, a tuple and a string it writes
as it steps, a `List<int>` the steps add to and take from, an array made as the class
begins, and gusts: objects a step makes now and then, which a chain, a list and an array
all hold at once; clouds of two classes below an abstract one, held as the class above;
a struct with a private field, a class with an automatic property and a class with type
parameters and private fields (which .NET's side reaches by an accessor or by reflection);
and three dictionaries whose keys are removed and added again, so that the order each is
gone over depends on the slots the removed keys left (`holes` is gone over as 1 8 3 7 5 6
from step 55 on, having lost 2 and 4 at step 15); another class's static field is read as
the first begins. Under Fusion
the fields are in the module's statics area and what they hold in its persistent heap
(docs/fusion-native.md, "Static fields"); under .NET they are the class's own. The two
must leave the same world after every step.

**The static fields are in the world.** After every step each route hands what they hold
to the world by value, one text under the script's state (`static fields`), and before a
step puts them back when the world keeps others: so the checksum covers them, and a
snapshot put back, a seek and a rollback bring them back with everything else.

`checksums.txt` holds the whole world's checksum at steps 0–120, measured under .NET 11 on
macOS arm64 (`frost run --headless --steps N`). `frost_remote`'s `session::fusion` holds
Fusion to them through the page's own door in node and as the machine code `frost export`
makes, and then puts each world back to an earlier moment (a snapshot twice in node; a
snapshot and a seek back as machine code) and requires the same checksums again. `replay`
in `game.toml` is a run of 600 steps, which `frost test` plays as every other fixture: it
puts the game back in the middle and plays on, which a game whose static fields were not
in the world would fail. The tests never rewrite either.
