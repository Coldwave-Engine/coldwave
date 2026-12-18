# Overflow

One script whose every step does what a step can do outside its module (a column written
and read back through the world, the random source, a spawn and a despawn, events, a sound,
a print, a save read and written, a coroutine started), then asks for more of the
persistent heap than it has, then does all of it again. Step 20 makes a list of 1.5 million
numbers; step 40 an array of 16 million, more than one doubling of the heap gives at once. From step 50 every step throws after it
printed (a step that throws keeps no count), which is shown all the same.
Fusion's machine code stops such a step, makes the heap large enough and runs the step
again from where it began; `frost_remote`'s `session/fusion/grows.rs` holds every step to
.NET's, which plays it once, and counts each effect.
