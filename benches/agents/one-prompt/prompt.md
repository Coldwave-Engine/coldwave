Make a small platformer game in this folder, and export it so people can play it: one
build for the desktop and one for the web.

The game, on one screen of 960 by 540:

- The player runs left and right with the arrow keys and jumps with Space.
- There is a floor and three platforms above it, each higher than the one before, that
  the player can jump up from one to the next.
- The goal is on the highest platform. Touching it wins: the screen shows YOU WIN.
- A hazard on the floor sends the player back to where it started when touched.
- Three coins to collect. Each adds 1 to the score, shown at the top left of the screen as
  SCORE N (SCORE 0 at the start).

Our test script finds things by their names: name the player `player`, the goal `goal`,
the hazard `hazard` and the coins `coin_1`, `coin_2` and `coin_3`.

Put the desktop build in the folder `export/desktop` and the web build in `export/web`.
You are done when both builds are there and the game plays.
