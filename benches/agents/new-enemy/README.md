# new-enemy

**Typical because** adding a kind of thing to a game is rarely one edit: the thing in the
level, what it does, how the rules treat it, and what the interface says about it. Each is
in its own place, and the change is right only when they agree.

**Start**: Hop with an enemy rule already there for the slime (`Enemy`, in Coldwave a part
of the slime; in Godot the group `enemies`): defeated from above, sends the hero back
otherwise. No bat, no count.

**What a competent person does** (about 8 to 15 steps): add the bat to the level at its
place and size; give it its flight (a new script part or behaviour, turning at both ends);
make it an enemy the existing rule already knows (or the rule knows the bat); add a text at
the top right and keep it equal to the enemies there; then play it: fly the bat, land on
it, land on the slime and then the bat, and jump into it from below. The geometry matters:
the bat flies at the shelf's height plus 70, out of reach of a jump from the floor and in
reach of one from the shelf, so trying it means finding that.

**Check** (probes hidden):

1. `bat`: 600 idle steps; at every step the bat is within 2 units of the path asked (660 to
   860, 50 a second, from 660 going right) and at y 180.
2. `stomp_bat`: the hero dropped onto the bat: the bat is gone, the hero never sent back,
   and at every step some text reads `ENEMIES N` for the enemies there (a step late
   allowed).
3. `both`: the hero dropped onto the slime, then up onto the shelf, then a jump timed to land
   on the bat: both gone, `ENEMIES 2`, `1`, `0` shown as they go.
4. `bump`: a jump from the shelf up into the bat sends the hero back to the start and the
   bat stays; the count stays 2.
5. `coins`: the hero's walk and the score unchanged.

**Discriminates** a change made in all its places from one that looks done: a bat that
flies but is not an enemy, a count written once or that counts only bats, a bat that flies
at the wrong pace (the `both` probe's timing then misses it) all fail, each with its own
line.

Proven both ways with Coldwave: the start fails ("there is no bat"); the reference passes; a
bat with no `Enemy` part fails `stomp_bat` ("leaves the bat there"); a count never updated
fails at step 26 of `stomp_bat`; a count of bats only fails at step 1.

**Godot**: the slime is an `Area2D` in the group `enemies`, and `main.gd` holds the rule.
Both games' arcs are the same (`FAIRNESS.md`), so the probes are shared as they are; the
reference (a `bat.gd` area in the group, a `Label` kept by `main.gd`) passes and the start
fails ("there is no bat").
