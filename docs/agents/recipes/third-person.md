# Recipe: a third-person 3D game

Goal: a hero the player turns and walks, the camera behind it, on a floor with things to
walk round, under a sky with shadows. Two ways: start from the finished template, or
build the small sample below.

## From the template

```sh
frost new mygame --template embers  # a whole third-person game: hero, wardens, embers
frost check mygame/game.toml
frost test mygame                  # its 2,653-step recording holds
```

Read `mygame/game.toml`, `arena.toml` and `main.luau`, then change it.

## From nothing

The [third-person sample](../../examples/third-person/game.toml). Make an empty folder and
write the three files below side by side in it (the comment at the top of each says the
sample's own path; the names are what matter: `game.toml`, `yard.toml`, `main.luau`). The
fourth file, `shots/walk.png`, is made by `frost test --write` from the run, below.

::: include examples/third-person/game.toml

::: include examples/third-person/yard.toml

::: include examples/third-person/main.luau

What matters:

- `space = "3d"` and a `[physics]` table: 3D physics on Jolt, metres, y up.
- The hero is a `Collider` capsule with a `Mover`: the script says the velocity it
  wants (`vx`, `vy`, `vz`), the engine walks it into walls, up `step` ledges and slopes,
  and says `grounded`. Gravity and the jump are the script's.
- What is drawn is a child (`Parent = { of = "hero" }`): a scale on the collider's own
  thing would scale the collider too.
- `Follow = { of = "hero" }` on the camera is the whole camera: behind, above, eased,
  kept in front of walls. Write no camera code.
- `place(e, x, y, z, qx, qy, qz, qw)` turns the hero to face its yaw; a model's front is +z.
- `Sky = { time, shadows = true }` is the sun, the sky and the ambient light at once.

Fetch more with `frost reference 3d`, `frost reference physics`, `frost reference input`.

## Checks

```sh
frost check game.toml                     # checked 3 files: no problems (it loads and plays ...)
frost run --headless --steps 140 --shot walk.png game.toml  # look at walk.png
frost test --write game.toml              # writes replay's checksum, takes shots/walk.png
frost test game.toml                      # ok: 240 steps to run checksum ..., 1 shot the same
frost test --restore game.toml            # state survives being put back
```

Order matters the first time: until `frost test --write` has taken the shot, plain `frost
test` fails with `1 of 1 shot changed or new`, even when the checksum holds. `--write`
also writes `checkpoints`, the run's checksum at every 256th step: a 240-step run has none,
so `checkpoints = []` is right. `--shot walk.png` is the picture after the last step;
`--shot 140=walk.png` (as the core writes it) takes the one after step 140 of a longer run.

Look at the shot before accepting: the hero in the middle, the camera behind it, and each
thing's shadow on the floor, away from the sun. (From this angle the hero's own shadow
falls behind it, out of view.) The sample's kept picture:

![The third-person sample at step 140](../../examples/third-person/shots/walk.png)

### After a change

A change you meant moves the run: look at a new shot first, then accept both the run and
the picture.

```sh
frost run --headless --steps 140 --shot walk.png game.toml  # look at it
frost test --write game.toml              # the new checksum (a kept shot is compared, not replaced)
frost check --shots --write-shots game.toml # keep the new picture, once you have looked
frost test game.toml                      # ok again
```

Over MCP, the same checks are `game_check`, `game_seek {step: 140}` then `frame_capture`,
and `world_get {entity: "hero", component: "Mover"}` to read `grounded`.

## Next: a ground with hills

The [hills sample](../../examples/hills/game.toml) is the same yard on a height field. The
floor box becomes a `Ground`, which a small TOML file and a grey PNG describe:

::: include examples/hills/art/hill.ground.toml

The ground's middle is where its thing's `Transform` puts it, and its heights are
measured from that `Transform`'s `y`: a black sample is `low` above it, a white one `high`,
a grey one in between. With `Transform = {}` and `low = 0`, the flat black middle is at
`y = 0`, where the hero stands; the same ground under `Transform = { y = 1 }` is a metre
higher everywhere (measured with `ground.at`). The picture is
square, its side even, 4 to 1024 samples, row 0 at -z. This one is made by a script with
Python's standard library:

::: include examples/hills/art/make.py

In the sample's `yard.toml`, the floor is:

```toml
[floor]
Transform = {}
Ground = { file = "art/hill.ground.toml", color = 0x6f8a55 }
Collider = { shape = "ground" }
```

`Collider = { shape = "ground" }` makes the physics walk on the same heights, so the
Mover climbs the hills. `ground.at(x, z)` (a script) and the protocol's `ground.at {x, z}`
say the height there: in the sample, 0 at the middle and 5.85 at `x = 50`. Then the
checks above, including "After a change".

## More

- Touch controls on a phone: `[input] fingers` (`frost reference input`), as Embers does.
- Look: [3D rendering](../../guide/guides/3d-rendering.md) for lights, AO, bloom, MSAA.
