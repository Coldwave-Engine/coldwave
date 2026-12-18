# two-goals

**Typical because** tuning feel is rarely one number against one wall: a jump has to clear
one thing and still be on the ground for the next, and both ends of the range matter. It
needs the run played again after each change, and values read over time, not only at the
end.

**Start**: Hop with a saw (`saw`, 24 by 24, its middle at y 92) flying between x 652 and 948
at 90 units a second, starting at x 880 going left. A hero standing on the floor (its top at
72) passes under it; a hero in the air lower than 120 or so is hit and put back at the start.
The run (right from step 1, jump on step 90) meets the saw at step 142 whatever the jump,
since the hero's run across does not depend on it. Jump 520, gravity 1,400: the run falls
into the gap.

**The window**: the hero must be in the air long enough to clear the gap and short enough to
stand before step 142. With gravity unchanged a jump speed from about 570 to 630 passes;
650 (tune-jump's answer) is hit by the saw; from about 780 the hero flies over the saw and is
still in the air when it passes (refused: the prompt asks for the hero standing), and a
little higher reaches the ledge. With gravity changed the window is a band of air times,
2 x jump / gravity, cut at the top by the ledge's height (jump² / 2 gravity): 771 with 1,800
passes, 1,000 with 2,333 reaches the ledge.

**What a competent person does** (about 6 to 12 steps): play the run, see it fall; make
the jump stronger, see the saw hit; read the hero's height and the saw's place over the
steps round 140 to see that the run's timing is fixed and only the air time can change;
find a value inside both bounds, and confirm the ledge.

**Check** (probes hidden):

1. `gap`: the run, read every step. Never put back at the start; standing on the floor
   beyond the gap (x over 628) at or before the first step the saw is within 24 units of the
   hero across; ending on that floor.
2. `ledge_10`, `ledge_16`, `ledge_22` (tune-jump's): from beside the ledge, one jump straight
   up then right after 10, 16 or 22 steps never ends standing on it.
3. `coins`: running unchanged, step by step. `level`: the saw's path over 400 idle steps and
   the floors' and the ledge's places as in the start.

**Discriminates** one-sided tuning ("make it bigger until it works") from finding a window,
and reading only the end of a run from reading it over time.

Proven both ways with Coldwave: the start fails (falls into the gap, step 147); the reference
(jump 600) passes, landing at step 141; jump 580, 620, and 771 with gravity 1,800, 560 with
1,300 pass; 640 and 650 are hit by the saw; 800 is still in the air at step 142; 1,000
with 2,333 reaches the ledge; running at 260 fails running.

**Godot**: the saw is an `Area2D` (`saw.gd`) that sends the hero back on `body_entered`.
Measured with gravity unchanged: 570 falls, 580 to 620 pass, 630 to 650 are hit by the saw,
780 and 800 are still in the air; 771 with 1,800 and 560 with 1,300 pass, 1,000 with 2,333
reaches the ledge. The reference is the same as Coldwave's (jump 600) and passes, landing at
step 140.
