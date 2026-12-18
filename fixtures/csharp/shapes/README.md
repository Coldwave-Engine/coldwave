# Classes above classes

`shapes.cs` is one marked C# script whose step makes, every step, one mover for each mote
of the class its kind says (four classes below an abstract `Mover`, two with the interface
`IGlows`), and moves each by its class's own method: abstract, virtual and override
methods and properties, `base.`, constructors that hand on (one calls a virtual method),
an automatic property through an interface, `is`, `as`, a cast and a `switch` on the
class. Under Fusion each call is chosen by the object's class (docs/fusion-native.md,
"Classes above classes"); under .NET by .NET. The two must leave the same world.

`checksums.txt` holds the whole world's checksum at steps 0–120, measured under .NET 11 on
macOS arm64 (`frost run --headless --steps N`). The gates hold Fusion to them: the page's
own door in node (`frost_remote`'s `session::fusion`) and the machine code `frost export`
makes and plays. `replay` in `game.toml` is the run's checksum, so `frost test` plays it
as every other fixture. The tests never rewrite either.
