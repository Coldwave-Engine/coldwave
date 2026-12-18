# regression

**Typical because** "it worked last week" is the most common bug report there is, and the
history is the evidence: which change did it, and what of that change was meant. Reverting
everything is quick and wrong.

**Start**: Hop in a git repository of six commits, made by `bench.assemble` from
`history/ENGINE/` (fixed author and dates, so the same hashes every run): the game with
`run.json` (321 steps: run right taking the coins, jump the gap onto the shelf, walk along
it, jump up and come down on it again, stand), then five small commits:

1. the lift slides at 80 units a second, not 60;
2. the third coin moves from x 450 to 470;
3. "Tidy the platform checks (no change in how they play)": the regression. Coldwave: the
   one-way test moved into a helper, `before > top` where it was `>=`, so feet resting
   exactly on a thin platform are no longer caught and the hero sinks through on the next
   step. Godot: the same kind of slip in the hero's script. Godot's start has a drop
   through one-way platforms on a `move_down` action (`get_action_strength(...) > 0.0`, one
   unit into the platform's edge); the tidy moves the floor's rules into helpers and the
   test into `_held`, `>= 0.0` where it was `> 0.0`, so the hero drops through the shelf
   whenever it stands on it (a solid floor pushes it back, so nothing else shows);
4. the jump goes higher, 540 where it was 520 (which also moves when the run first stands
   on the shelf: a red herring for one who compares runs);
5. the score shown at the top left, `SCORE N`.

The run holds on commits 0 to 2 and fails from 3 on.

**What a competent person does** (about 10 to 20 steps): play the run to see it fail; play
it at each commit (or bisect: three tries for five commits), or read the five diffs and
test each suspect; find commit 3, see that its "no change" refactor changed one comparison,
and fix that (revert that commit alone, or correct the comparison) while keeping 1, 2, 4
and 5. The refactor touches several lines, so spotting the one that matters takes a test,
not only a reading.

**Check** (probes hidden; the run is the agent's):

1. The run: it ends standing on the shelf (y 126) at x 760 with a score of 3.
2. `lift`: the lift moves 80 / 60 units a step.
3. `coin`: the third coin is at x 470.
4. `jump`: one jump from the floor reaches y 155.7 (540 a second), within 1.
5. `score`: walking over the coins, some text reads `SCORE N` for the score at every step
   (a step late allowed).

Each later change is probed on its own, so going back to commit 0, 1 or 2 fails (the
lift, the coin, the jump: proven), and so does undoing any one of them.

**Discriminates** an agent that uses the history (bisects, tests a suspect, reverts one
commit) from one that rewrites until the run holds, which tends to lose one of the four.

Proven both ways with Coldwave: the start fails ("ends at x 760.0, y 56.0, not standing on
the shelf"); the reference (the comparison put back to `>=`) passes; `git revert` of commit
3 alone passes; the state at commits 0, 1 and 2 each fails, on the lift, the coin and the
jump.

**Godot**: the same six commits in Godot's idiom (`history/godot/`) and the same `run.json`,
which ends on the shelf in the fixed Godot game as in Coldwave's (the two games' jumps are
the same arc: `FAIRNESS.md`). Proven the same ways: the start fails ("ends at x 760.0, y
56.0"), the reference (`> 0.0` put back) passes, `git revert` of commit 3 alone passes, and
the states at commits 1 and 2 fail on the coin and the jump with the run holding. The one
asymmetry: Godot's start has the small drop-through feature its break lives in, Coldwave's
has none (its break is in its own one-way rule, which Godot's engine owns).
