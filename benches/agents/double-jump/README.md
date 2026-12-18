# double-jump

**Typical because** a double jump is the first mechanic most platformer tutorials add after
running and jumping. It needs a counter that resets on landing: a few lines in any engine.

**Start**: Hop as it is (`BASE` = `hop`).

**Check** (`check`, probes in `probes/` and `../probes/`, never shown to the agent):

1. The shared `jump` probe (one press from the floor) gives the same trace, within 1 unit, as
   the start: the single jump is unchanged.
2. `double`: a press, 21 steps, a second press (near the top of the first), land, and the same
   again. Both double jumps reach at least 1.5 times the single jump's height.
3. `triple`: three presses in the air go no higher than two (within 1 unit).

**Fair because** it reads only the hero's height on recorded input; any implementation
(a counter, a flag, a state machine) passes. The press timing (step 21 after the first) is
before the top of a single jump in every engine's start, whose numbers are the same.

Proven both ways with Coldwave: the start fails ("a second press in the air reached 92.3, a
single jump 92.3"); the reference solution passes ("single 92.3, double 184.6 and 184.6
after landing, triple 184.6").
