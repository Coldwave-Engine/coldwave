# Port report: godot-mini to Coldwave

COMPLETE: 11 of 11 rows verified (`port_status.py summary` exits 0). Final pass on frost
0.0.1 r289: `frost check` clean; `frost test` (150 recorded steps, shots start, coins and
jump) passes; `port_expect.py` 6 of 6; a 3,600-step headless run ends cleanly.

## Converted automatically (godot_scene.py)

11 things from main.tscn and the two instances of coin.tscn: 11 transforms (y flipped),
4 sprites (one a region of tiles.png), 1 label, 1 camera, 4 colliders (the player's box
became an upright capsule for its `Mover`; the coins' circles are sensors), the `player`
and `coins` groups as Tags, the `Player` and `Coin` components with the exported values
the scene set (speed 100, value 5), the three input actions with their keys and pad
button, gravity 600, the clear colour and the 320 x 180 frame. One note: coin.tscn's
`body_entered` signal, wired by hand.

## Ported by hand

player.gd and coin.gd as main.luau (40 lines): gravity, walking on the axis, jumping
from the floor on a fresh press, taking coins and updating the label.

## Differences, measured

Coldwave steps physics before scripts, so a walk starts one step after Godot's: after
30 steps of move_left the player is at x 11.67 where Godot's would be at 10
(port-tests.json, IN1, says so).

## Missing

Nothing in this game. Next steps: none.
