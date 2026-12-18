# tune-jump

**Typical because** tuning a jump to a level is most of what a platformer's feel is, and it
needs the run to be played again after each change: the loop an engine either makes cheap
or does not.

**Start**: Hop as it is. Jump speed 520, gravity 1400: a jump is 92 units high and carries
the running hero about 178 units, so a jump at step 90 (x 440) lands in the gap (572 to 628).

**Check**:

1. `gap`: right from step 1, jump on step 90, right for 110 more. The hero must never be
   put back at the start (x falling back) and must end standing on the floor right of the
   gap.
2. `ledge_10`, `ledge_16`, `ledge_22`: from x 836, beside the ledge, one jump straight up,
   then right after 10, 16 or 22 steps. None may end standing on the ledge (its top 220).
3. The shared `coins` walk gives the same x, step by step, as the start: running is
   unchanged.

A jump speed from about 620 to about 700 with gravity unchanged passes, and so do other
pairs of jump speed and gravity: the window is wide enough for any sensible tuning and
narrow enough that "make it huge" fails the ledge.

Proven both ways with Coldwave: the start fails ("the run fell into the gap"); the reference
(jump 650) passes ("lands at x 656.0"); jump 800 fails the ledge; running at 300 fails
"running changed".
