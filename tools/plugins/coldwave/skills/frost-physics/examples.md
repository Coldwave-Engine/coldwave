## Example 1

```luau
function step(dt)
    local hero = find("hero")
    local vy = get(hero, "Mover", "vy")
    if get(hero, "Mover", "grounded") then
        vy = if input.held("jump") then 400 else 0
    else
        vy = math.max(vy - 1200 * dt, -600)
    end
    set(hero, "Mover", "vx", input.get("move") * 110)
    set(hero, "Mover", "vy", vy)
    set(hero, "Mover", "drop", input.held("down"))
end
```

## Example 2

```toml
[hero]
Transform = { x = 40, y = 44 }
Collider = { shape = "capsule", w = 12, h = 24 }
Mover = {}

[level]
Transform = { x = 0, y = 0 }
TileCollider = { solid = "#", one_way = "-" }

[level.Tilemap]
image = "tiles.png"
legend = "#-"
rows = """
........
..---...
########
"""
```

## Example 3

```toml
# Optional: physics. Left out: as written here.
# A game has the physics when it has this table (empty will do) or a scene gives an
# entity one of its components. One whose scripts alone make colliders needs the table.
[physics]
gravity = [0, -980]  # pulls on dynamic bodies, in units a second squared
# How many world units are a metre to the simulation, 1 or more (lower it for a game of
# small pixels).
unit = 32
# How many smaller steps the solver takes in one fixed step, 1 to 16 (more is stiffer and
# slower).
substeps = 4
# A 3D game's only, 0 to 16 (left out: 0): how many worker threads a step's physics runs
# on beside the stepping thread, the same bits on any number. They are the program's one
# pool of workers, shared with everything else that uses threads. A step uses as many of
# them as its work fills (its awake bodies and their contacts), and a small one runs on the
# stepping thread alone, as workers would slow it. A
# machine with fewer cores runs on its cores less one, and `frost check` says so. A web
# export gets a threaded player beside the plain one, which a page its host serves
# cross-origin isolated plays on its threads, any other on one. Measure with the
# `workers` example of frost_physics. `FROST_PHYSICS_WORKERS=N` overrides this
# in the CLI with N total threads, including the stepping thread.
# threads = 0
```

