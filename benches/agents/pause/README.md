# pause

**Typical because** every game needs a pause, and "nothing moves while paused" is the classic
bug (one thing keeps moving). **Check**: `pause` (right held; press; 60 steps; press; 30
steps): `hero.x`, `lift.x` and `elapsed` hold still from the step after the press for 60
steps, then the hero runs on; the `coins` walk is unchanged. Any pause that stops the game's
own updates passes (a flag, the engine's own pause). Proven both ways with Coldwave.
