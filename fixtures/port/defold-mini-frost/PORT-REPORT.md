# Port report: defold-mini to Coldwave

COMPLETE: 11 rows, 9 verified and 2 skipped (`port_status.py summary` exits 0). Final pass
on frost 0.0.1 r289: `frost check` clean; `frost test` (120 recorded steps, shots start and
coin) passes; `port_expect.py` 4 of 4; a 3,600-step headless run ends cleanly.

## Converted automatically (defold_scene.py)

6 things from main.collection, hero.go and the coins.collection instance: transforms,
3 sprites (from main.atlas), the ground tilemap as a Coldwave Tilemap of 20 x 3 cells with
a TileCollider (the collision object named the tilemap), the score label, the hero's
kinematic body and box, coin1's trigger as a sensor, collision groups coin, ground and
hero as layer bits 1, 2 and 4 with their masks, the `Hero` component (speed 100 from the
collection's override), four input actions, gravity and the frame.

## Ported by hand

hero.script as main.luau (35 lines): left and right (right wins when both are held, as
the script's order makes it), the kinematic body's velocity, the trigger that takes a
coin and updates the label.

## Skipped

IN1 jump and IN4 touch: bound in game.input_binding, read by no script of the original.

## Differences, measured

A walk starts one step later than Defold's (physics before scripts): x 11.67 after 30
steps of left where Defold's would be at 10. coin2 has no collision object in the
original, so it is never taken there either: one coin, not two.

## Missing

Nothing in this game. Next steps: none.
