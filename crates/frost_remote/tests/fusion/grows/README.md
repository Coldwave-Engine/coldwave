# Grows

Static lists that grow by about 100 KiB a step for 120 steps, to about 12.7 MiB held, then
keep still. Fusion's persistent heap begins at 4 MiB: the player makes it larger between
steps once a collection leaves more than half of it in use, and a step that fills it runs
again from its start once it is large enough (`frost_script`'s `fusion_again.rs`).
`frost_remote`'s `session/fusion/grows.rs` holds the module to .NET at every step, with a
heap that begins at 64 KiB and at 64 MiB, across a seek back over the growth and a
snapshot put back.
