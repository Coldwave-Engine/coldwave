# A number's bits

`nans.cs` is one marked C# script that makes not-a-numbers every step, several ways: zero
over zero, the infinities taken from each other and times zero, the root of a number below
zero, read from bits with a payload and with the sign set, a double narrowed to a float,
each negated. A processor gives some of them a sign or a
payload of its own. Their bits, read every way `BitConverter` reads them, are folded into
what the script keeps with those of numbers that are no not-a-number, so the world's
checksum after every step holds them all (docs/fusion-native.md, "Reading the bits").

`replay` in `game.toml` is the run under `frost run`. The tests hold every other route to
it, the world after each of its 60 steps: compiled ahead of time for a desktop, Fusion's
machine code on this processor and replayed as x86-64 (and every byte of every column,
beside .NET, in `frost_remote`'s `session::fusion`), and in a browser as .NET and as
Fusion's module. The step asks the engine nothing, so the x86-64 replay holds it.
