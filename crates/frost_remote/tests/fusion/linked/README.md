# Linked

Objects that hold one another thousands deep in static fields: a list of 5,000 nodes that goes
on growing, two fields that hold nodes in its middle, a ring, a tree both deep and wide, and
chains through a class above, a struct, a nullable struct, an array, a list and a dictionary.
What writes them down for the world, puts them back and collects them never calls itself
(`frost_script`'s `fusion/kept/deep.rs` and `fusion/collect/deep.rs`), so nothing is too deep.
`frost_remote`'s `session/fusion/linked.rs` holds the machine code to .NET at every step, every
byte, and again after each snapshot put back.
