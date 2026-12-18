# A step that stops, and a static field the world does not keep

A test's game, not a fixture with a recording: `session::fusion`'s
`a_stopped_step_leaves_an_unmarked_static_field_as_under_dotnet` plays it under .NET and
as the machine code an export makes and holds the two worlds equal after every step.
`Main` is not marked `[FusionCompile]`, so the world keeps its `count` on neither route.
Every fifth step throws after `count` went up.

Measured on 15 Dec 2026: both routes go on from what the stopped step wrote (`Mote.seen`
is 6 at step 6 under .NET and under the machine code). Under .NET that is the host's rule:
only the static fields of marked classes are put back after a stop, from what the world
keeps (`csharp/statics.rs`). Fusion's player copies the statics area back after a stop
(`fusion_room.rs`), which `frost_script`'s `fusion_native` tests hold for a module's own
fields after a division by zero and a full heap, yet here the field is as the throw left
it: which path a game's thrown step takes past that copy is open (the handoff of the
`fusionfast` branch, 15 Dec 2026). This test holds the two routes to one world whichever
way that is settled.
