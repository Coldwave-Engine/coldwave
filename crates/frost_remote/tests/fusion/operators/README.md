# Operators a script writes

`operators.cs` is a marked C# script with two structs of its own and their operators, in
the shapes a 3D kart racer's vectors and rotations use them (docs/fusion-native.md,
"Operators a script writes"): `a - b`, `v * f`, `f * v`, `-v`, `/`, a rotation times a
vector and times a rotation, `==` and `!=`, and `v += w` on a static field; chained, inside
calls, and with a side whose working out changes what the other reads.

`frost_remote`'s `session::fusion` holds the machine code `frost export` makes of it to
.NET, every byte of every column and what is kept, after each of 120 steps, and again put
back to steps 40 and 20. It has no recorded run of its own, so it is here and not in
`fixtures/csharp/`.
