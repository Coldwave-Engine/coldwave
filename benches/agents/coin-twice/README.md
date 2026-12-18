# coin-twice

**Typical because** fixing a bug from a player's report, with only its symptom, is daily
work; this one is a common shape: a pickup counted in two places.

**Start**: Hop with a second script for the coins that tells the game when the hero comes
within reach of a coin, and the game counts both that report and its own pickup: each coin
adds 2. In Godot the same shape: the level counts each coin's `body_entered`, and an `Area2D` on
the hero (`pickup`) counts the coin it touches too. Proven both ways on both engines.

**Check**:

1. `coins` (walk right over the three) and `coins_left` (from x 520, walk left over them):
   no coin left, and the score is exactly 3 at the end, after standing still 60 steps.
2. The shared `jump` probe gives the same trace as the start: nothing else changed.

**Fair because** any fix that counts a coin once passes (drop the report, drop the count,
count only one of them); the check reads only the score and whether the coins are there.

Proven both ways with Coldwave: the start fails ("ends with a score of 6"); the reference
(the game stops counting the report) passes.
