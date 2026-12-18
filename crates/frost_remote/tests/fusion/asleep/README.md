# Asleep

Coroutines and jobs asleep for good, so that most steps change nothing the world keeps of
the script's static fields but `Coroutine`'s and `Awaits`' counters of passes: Fusion's
machine code hands those steps over without walking the fields (`fusion_host.rs`,
`hand_over`). A static field changes every seventh step, a list is made anew every
thirtieth (garbage the collector takes), and every forty-third step throws after writing
one. `frost_remote`'s `session/fusion/quiet.rs` holds the module to .NET at every step,
put back by a snapshot and by a seek.
