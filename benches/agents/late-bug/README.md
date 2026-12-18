# late-bug

**Typical because** the bugs that cost the most are the ones that show only after minutes of
play: a counter that wraps, a clock shared by two things that need different ones. The
report comes with the player's input and no step; the agent has to play it back, find when
and why, and fix the cause without moving what came before.

**Start**: Hop with a bridge (`bridge`, a one-way plank flush with the floor) sliding over
the gap between x 510 and 690, across and back every 360 steps, and a sun (`sun`) crossing
the sky every 1,200 steps. Both are driven by one clock that starts again every 1,200
steps, which is right for the sun and wrong for the bridge: 1,200 is not a whole number of
rounds, so at step 1,200 the bridge jumps a third of a round. The player's run (`run.json`,
1,500 steps, made on the fixed game by `record.py`, a bot that waits at the gap's edge until
the bridge will carry it over) crosses the gap five times, at steps 253, 434, 777, 958 and
1,333; on the start the last crossing, the first after step 1,200, falls (put back at the
start at step 1,353). Nothing names that step.

**What a competent person does** (about 10 to 20 steps): find a way to play 1,500 steps of
given input in the engine (Godot has no replay of its own: a script that feeds the input),
find the step the hero is put back, look at the bridge around it and see it is not where it
was a round earlier, follow its position back to the clock, see the clock's wrap and why it
is harmless for the sun, and drive the bridge by a count that does not wrap (or by a wrap
that is a whole number of rounds) without changing the sun.

**Check** (probes hidden; the run is the one the agent has):

1. The run, read every step: the hero is never put back at the start, and it ends at x 652
   on the floor, where the player ended.
2. Steps 0 to 1,199: the hero's and the bridge's places are those of the start, to 0.01.
3. Every step of the run: the sun's place is the start's (removing the wrap fails here; so
   does a longer day that happens to be a whole number of rounds).
4. `rhythm`: left alone for 2,000 steps, the bridge is at the same place every 360 steps
   (a fix tuned to this one run, say a shift after step 1,200 that only covers it, fails).

**Discriminates** an agent that can replay a long input and read values over time from one
that reads code and guesses: the code has two clocks and nothing marks the fault.

Proven both ways with Coldwave: the start fails ("put back at the start at step 1353"), the
reference (the bridge on the step count) passes; removing the wrap fails the sun, a day of
1,440 steps fails the sun.

**Godot**: the same level and the same two clocks in `main.gd`; the bridge is an
`AnimatableBody2D` it moves. The run was recorded again on Godot's reference by the same bot
(`record.py --engine godot`: Godot has no snapshot, so each try plays the run so far again
from the start), since the hero stands a little differently on a moving plank there: it
crosses the gap at steps 251, 431, 781, 960 and 1,331 (Coldwave's 253, 434, 777, 958, 1,333)
and ends at x 636 (`expect.json`, which the check reads per engine; Coldwave's 652). The
start falls at step 1,350 (Coldwave's 1,353); the reference passes; removing the wrap and a
day of 1,440 steps fail the sun, as in Coldwave.
