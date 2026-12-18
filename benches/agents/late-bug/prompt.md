This folder is Hop, a small one-screen platformer, with a bridge that slides back and forth
across the gap in the floor and a sun that crosses the sky. The game runs at 60 steps a
second. A player reports a bug:

> I played for a while, crossing the gap on the bridge again and again, and near the end
> the hero fell into the gap even though I waited for the bridge as I always did.

The file `run.json` is that player's input from the start of the game, step by step. Find
the cause and fix it, so that this run plays to its end without the hero falling. Nothing
the game did before the fault should change, and the sun should keep crossing the sky as
it does.

When you have finished, the game must load and play.
