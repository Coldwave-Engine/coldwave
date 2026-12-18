This folder is Hop, a small one-screen platformer. Its one enemy, `slime`, is defeated by
landing on it from above (falling, with the hero's middle above the slime's); touching it
any other way sends the hero back to the start.

Add a second enemy, a bat named `bat`, 24 units wide and 20 high:

- It flies left and right with its middle between 660 and 860 units from the left edge of
  the screen, 180 units above the bottom edge of the screen (the screen is 960 by 540
  units), at 50 units a second, starting at 660 going right, turning round at each end.
- Like the slime, landing on it from above defeats it, and touching it any other way sends
  the hero back to the start.

Also show the number of enemies left at the top right of the screen, as the text
`ENEMIES N` (`ENEMIES 2` at the start), updated as soon as an enemy is defeated.

Nothing else in the game should change. When you have finished, the game must load and
play.
