# Physics

An entity with a `Transform` and a `Collider` is in the simulation. What moves it is
decided by what else it has: nothing (it never moves: ground, walls), a `Body` (the
simulation moves it), or a `Mover` (a script walks it: a character). A `TileCollider`
on a tilemap's entity makes its tiles solid, and a `Joint` joins a body to another. Each fixed step runs physics first, then the
scripts, so a script reads where the step left things and what touched in it.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Body` | | | | Makes the entity's `Collider` a body the simulation moves |
| `Body` | `kind` | text | `"dynamic"` | `"dynamic"`: moved by gravity and by what it hits. `"kinematic"`: moves by its own `vx`, `vy` and `spin`, and nothing pushes it back (a lift, a paddle). `"static"`: never moves |
| `Body` | `vx` | number | 0 | Velocity to the right, in units a second. Read it, or write it to throw the body |
| `Body` | `vy` | number | 0 | Velocity upwards |
| `Body` | `spin` | number | 0 | How fast it turns, in degrees a second, anticlockwise |
| `Body` | `gravity` | number | 1 | How much of the project's gravity pulls on it: 0 floats, 2 falls twice as hard |
| `Body` | `damping` | number | 0 | How quickly it loses speed to nothing in particular, like air. 0 never |
| `Body` | `fixed` | true or false | false | It never turns: a crate that slides but does not tumble |
| `Body` | `bullet` | true or false | false | Checked along its whole path against bodies that move: for a shot, which could pass through a thin crate between two steps. Static colliders stop everything either way |
| `Collider` | | | | Gives the entity a shape that collides, which never moves without a `Body` or a `Mover` |
| `Collider` | `shape` | text | `"box"` | `"box"`, `"circle"`, `"capsule"` or `"polygon"`, centred on `Transform`. In a 3D game: `"box"`, `"sphere"`, `"capsule"`, `"cylinder"`, `"ground"`, `"mesh"` or `"hull"` (from its `Mesh`'s model) |
| `Collider` | `w` | number | 16 | Width in units, times the thing's scale (see Scale, below). A circle's diameter |
| `Collider` | `h` | number | 16 | Height. A capsule taller than wide stands up; wider than tall lies down. Not used by a circle |
| `Collider` | `points` | text | `""` | A polygon's corners about `Transform`, as `"x,y x,y x,y"`: 3 to 8, convex |
| `Collider` | `sensor` | true or false | false | It stops nothing and reports what is inside it |
| `Collider` | `senses` | text | `"moving"` | What a sensor reports. `"moving"`: dynamic and kinematic bodies and movers. `"all"`: static colliders and tilemaps too, so one on a floor reports the floor in its first step |
| `Collider` | `one_way` | true or false | false | A platform a `Mover` jumps up through and lands on. Other bodies meet it as solid |
| `Collider` | `layer` | whole number | 1 | Which of 16 layers it is on, as a bit: 1, 2, 4, 8 and so on up to 32768 |
| `Collider` | `mask` | whole number | 65535 | The layers it meets, as bits added together. Two colliders meet when each is on a layer the other's mask has |
| `Collider` | `friction` | number | 0.6 | 0 is ice |
| `Collider` | `bounce` | number | 0 | 1 keeps all its speed in a bounce |
| `Collider` | `density` | number | 1 | Mass for its size: a body of twice the density is twice as hard to push |
| `Collider` | `surface` | number | 0 | A belt: the speed its surface runs at, clockwise round it, so its top goes right. Bodies and movers on it are taken along |
| `TileCollider` | | | | Makes the tiles of the entity's `Tilemap` solid |
| `TileCollider` | `solid` | text | `""` | The characters of the tilemap's `rows` that are solid |
| `TileCollider` | `one_way` | text | `""` | The characters that are one-way platforms, solid along their top |
| `TileCollider` | `layer` | whole number | 1 | As `Collider.layer`, for every tile |
| `TileCollider` | `mask` | whole number | 65535 | As `Collider.mask` |
| `TileCollider` | `friction` | number | 0.6 | As `Collider.friction` |
| `TileCollider` | `bounce` | number | 0 | As `Collider.bounce` |
| `Mover` | | | | Lets a script walk the entity along what it stands on, as a character |
| `Mover` | `vx` | number | 0 | The velocity the script wants this step. After the step: what was left of it (0 against a wall) |
| `Mover` | `vy` | number | 0 | The same upwards. The script adds its own gravity and jump |
| `Mover` | `grounded` | true or false | false | Written by the engine: it stands on something |
| `Mover` | `crushed` | true or false | false | Written by the engine every step, with or without a script: true while a kinematic body squeezes it against what does not give (a lift under a ceiling, a ram against a wall) or is inside it, false once it is free. Nothing moves it out: that is the script's. Never from dynamic bodies |
| `Mover` | `slope` | number | 50 | The steepest ground it walks on, in degrees. Steeper is a wall |
| `Mover` | `step` | number | 0 | The highest ledge it walks up, and kerb it walks down, without leaving the ground: stairs |
| `Mover` | `air` | number | 0 | Written by the engine: the seconds since it last stood. 0 on the ground |
| `Mover` | `push` | number | 1 | How hard it shoves dynamic bodies in its way, as a density. 0: they stop it like walls |
| `Mover` | `mass` | number | 1 | Its weight on the dynamic body it stands on, as a density: at 1, what a body of its capsule and a `density` of 1 weighs. 0: none |
| `Mover` | `drop` | true or false | false | While true it falls through one-way platforms |
| `Joint` | | | | Joins a body to another, or to the world |
| `Joint` | `kind` | text | `"revolute"` | `"distance"`: a rod, or a spring or a rope, between two points. `"revolute"`: a hinge. `"prismatic"`: a slider along a line, which does not turn. `"weld"`: stuck together. `"wheel"`: a wheel that spins freely on an axle that slides along a line. In a 3D game `"ball"` (turns every way about a point) is there and `"wheel"` is not |
| `Joint` | `from` | text | `""` | The name of the entity the joint holds. Empty: the entity the `Joint` is on. An entity can be nothing but a joint between two others, which is how one body gets several |
| `Joint` | `to` | text | `""` | The name of the entity it is joined to. Empty: the world |
| `Joint` | `x` | number | 0 | Where the joint holds the `from` entity, from its `Transform`, turning with it |
| `Joint` | `y` | number | 0 | The same upwards |
| `Joint` | `to_x` | number | 0 | A distance joint only: where it holds the `to` entity, from that entity's `Transform` (from 0, 0 of the world when `to` is empty). The other kinds hold the `to` entity where the `from` entity's point is when the joint is made |
| `Joint` | `to_y` | number | 0 | The same upwards |
| `Joint` | `angle` | number | 0 | The direction of a slider's or a wheel axle's line, in degrees, turning with the `to` entity: 0 to the right, 90 up |
| `Joint` | `length` | number | 0 | A distance joint's length. 0: as far apart as its two points are when it is made |
| `Joint` | `limit` | true or false | false | Whether `min` and `max` hold |
| `Joint` | `min` | number | 0 | The least a hinge turns (degrees), a slider or an axle moves along its line, or a distance joint's length is (units). Turning and moving count from how the two were when the joint was made |
| `Joint` | `max` | number | 0 | The most |
| `Joint` | `speed` | number | 0 | The speed its motor drives at: degrees a second for a hinge or a wheel, units a second for a slider or a distance joint |
| `Joint` | `power` | number | 0 | The most the motor can do to get there. 0: no motor. A force (a mass times units a second squared) for a slider or a distance joint, a turning force (that times units) for a hinge or a wheel; a body's mass is its area in square metres times its density. A motor far stronger than its load pushes a little past `limit` (500 N·m on a door of 0.2 kg: 7.5° in 3D, 11.6° in 2D) |
| `Joint` | `spring` | number | 0 | Springiness, in swings a second. 0: rigid (a slider and a hinge then have no spring; a weld and a rod do not give). For a wheel it is the axle's suspension: at 0 the axle is rigid, held where it was made, unless `limit` gives it a range to slide in. For a hinge it is a spring towards how it was made, or in 3D towards `target` |
| `Joint` | `damping` | number | 0 | How quickly the spring stops swinging: 0 never, 1 without a swing |
| `Joint` | `collide` | true or false | false | Whether the two joined bodies still collide with each other |
| `Vehicle` | | | | In a 3D game: makes the entity's dynamic body a car on four wheels, facing its own +z. See A car, below |
| `Vehicle` | `forward` | number | 0 | The throttle, -1 (backwards) to 1. Asked the other way while it rolls, it brakes first |
| `Vehicle` | `right` | number | 0 | Steering, -1 (left) to 1: that share of `steer` |
| `Vehicle` | `brake` | number | 0 | The brakes on all four wheels, 0 to 1 |
| `Vehicle` | `handbrake` | number | 0 | The handbrake, on the back wheels, 0 to 1 |
| `Vehicle` | `speed` | number | 0 | Written by the engine: units a second along its front, negative backwards |
| `Vehicle` | `revs` | number | 0 | Written: the engine's revolutions a minute |
| `Vehicle` | `gear` | whole number | 0 | Written: -1 reverse, 0 none, 1 to 5 |
| `Vehicle` | `touching` | whole number | 0 | Written: how many wheels are on something |
| `Vehicle` | `wheel`, `width`, `track`, `front`, `back`, `hang`, `travel`, `spring`, `damping`, `steer`, `drive`, `torque`, `rpm`, `brakes`, `handbrakes` | number, `drive` text | 0.3, 0.2, 1.6, 1.25, -1.25, -0.2, 0.2, 1.5, 0.5, 35, `"front"`, 500, 6000, 1500, 4000 | What it is made of, in its own frame, never scaled with the thing (changing one makes it again): a wheel's radius and width; from the left wheels to the right; the front and back axles' z; a wheel's middle y with its spring in, and how far it hangs below that; the springs' swings a second and damping; the most it steers, in degrees; the driven wheels, `"front"`, `"back"` or `"all"`; the engine's most turning force (a mass times units squared a second squared) and revolutions a minute; the most the brakes and the handbrake do |

| In a script | Does |
| --- | --- |
| `physics.linecast(x1, y1, x2, y2, mask?, ignore?)` | The first collider on the line from the first point to the second: `{ entity, x, y, nx, ny, fraction }` (where, the surface's direction there, and how far along the line from 0 to 1), or nil |
| `physics.raycast(x, y, dx, dy, distance, mask?, ignore?)` | The same along a ray: from a point, along a direction (any length; Luau vectors too: `physics.raycast(origin, direction, 100)`) for `distance`. In 3D `x, y, z, dx, dy, dz, distance` |
| `physics.ray(...)` | `physics.linecast`'s name before: it works for one more release, with a warning (W0314) |
| `physics.cast(x, y, w, h, dx, dy, mask?, ignore?)` | The first collider the box centred on `x, y` meets when moved by `dx, dy`: the same answer as a ray, with `x, y` where they touch and `fraction` how much of the move it made first (0 when it touches something where it starts), or nil |
| `physics.overlap(x, y, w, h, mask?, ignore?)` | A list of the entities whose colliders touch the box centred on `x, y` |
| `physics.ground(mover)` | The entity a `Mover` stood on at the end of the last physics step, or nil in the air |
| `physics.mass(entity)` | The mass of an entity's dynamic body, or nil when it has none. A box 32 by 32 with a `density` of 1 has a mass of 1 |
| `physics.impulse(entity, x, y, px?, py?)` | Pushes a dynamic body once: its velocity changes by `x, y` divided by its mass. Made at the point `px, py` of the world it turns the body too. False for an entity with no dynamic body |
| `physics.force(entity, x, y, px?, py?)` | The same for a push kept up: call it every step it lasts. An impulse of `x, y` times the step's length |
| `physics.pause(on)`, `physics.paused()` | Holds the simulation or lets it go on, and whether it is held |
| `nav.request(x1, y1, x2, y2)` | Asks for a path from the first point to the second round the colliders that never move, and gives the ask's number. The answer comes at a later step: see Navigation. In a 3D game each point has three numbers: `nav.request(x1, y1, z1, x2, y2, z2)` |
| `nav.path(id)` | Two values: the path, a list of points `{ x, y }` (in a 3D game `{ x, y, z }`) to walk through in order, the first where it starts; and whether it is partial (it ends at the place nearest the goal that was reached). Nil while the path is not found yet. Handed over once: keep the list |
| `nav.cancel(id)` | Forgets an ask, answered or not. False when there is none |
| `events("contact_enter")`, `events("contact_exit")` | Two colliders began or stopped touching this step, one or both on a dynamic body: `{ entity, other }`. Named as `sensor_enter` and `sensor_exit` are; `contact` and `contact_end`, their names before, are read as these for one more release, with a warning (W0314) |
| `events("sensor_enter")`, `events("sensor_exit")` | Something came into or left a sensor: `entity` is the sensor, `other` the visitor. A static collider or a tilemap is no visitor unless the sensor's `senses` is `"all"` |

- **Units.** Sizes and places are world units, the same as what is drawn; angles are
  degrees. `[physics]` in the project file sets gravity (980 units a second squared
  downwards when left out), how many units are a metre to the simulation (32) and the
  solver's sub-steps (4). The simulation is tuned for moving things between a tenth of
  a metre and ten metres across: 3 to 320 units at 32 to the metre. For a game of small
  pixels, lower `unit`.
- **What is written.** After each step a body's `Transform`, `Body.vx`, `vy` and `spin`
  hold where it is and how it moves, and a body that has turned is given a `Rotation`.
  Writing `Transform` or `Rotation` puts the body there; writing the velocity sets it.
  Changing a `Collider` or `Body.kind` makes the body again with the new shape.
- **Scale.** A collider's shape is its written size times its thing's scale in the
  world: its own (`Scale` in 2D; `sx`, `sy`, `sz` in 3D) times that of each parent that
  has a `Transform`. A box and a polygon take any scale. A circle, a sphere and a
  capsule take only one that is alike along every axis, and a cylinder one alike along
  x and z; any other, and a scale of 0, is `E0471`: at the load, at the step after a
  script wrote it, and at a `world.set`, which then changes nothing. Below 0 mirrors: a
  polygon's corners are mirrored and the other shapes are as they were. A
  `TileCollider` grows with its tiles from the map's corner, by scales above 0 only. A
  changed scale makes the body again where it is, moving as it moved: `density` stays,
  so its mass follows its area (in 3D its volume), and what touched it sends
  `contact_exit`, then `contact_enter` again. So to pop or squash a picture, scale a thing
  under the one that has the `Collider`, not that one. A `Mover`'s capsule is scaled,
  its speeds and `step` are not; a `Vehicle`'s body is, its wheels are not.
- **Pushing a body.** `physics.impulse` and `physics.force` add to `Body.vx`, `vy` and
  `spin` at once, by the mass the last physics step knew, so they are recorded like any
  write. A body spawned this step is pushed from the next. A force of
  `physics.mass(entity) * 980` upwards holds a body up against gravity.
- **Pausing.** After `physics.pause(true)` no body or mover moves and no event is sent
  until `physics.pause(false)`; scripts, the interface and tweens go on, for a menu over
  a game that holds still. Bodies go on with the speed they had. What a script spawns,
  moves or despawns meanwhile is still seen by questions. The pause is in the checksum
  and the recording, and outlasts `scene.load`.
- **Navigation.** Paths are found on a grid of square cells baked from the solid
  colliders that never move: static ones, with no `Body` or `kind = "static"`, and a
  `TileCollider`'s solid tiles. Sensors, one-way platforms and bodies that move are not
  in it. `[navigation]` in the project file sets `cell` (8 units a side), `radius` (8:
  how far a walker's middle stays from a collider; a cell is closed when a collider
  comes nearer than that to any point of it, so a gap must be `2 * radius` wide and a
  cell more) and `budget` (4096). The grid is baked in tiles of 32 by 32 cells as
  searches reach them, and a tile is baked again after a collider under it was made,
  moved, changed or despawned, or a tile of a map written: the next path asked sees the
  open door. A path asked in one step is answered in the physics of a later one, oldest
  ask first: each search is whole within a step and looks at `budget` cells at most (it
  then gives a partial path, as it does to a goal that cannot be reached: walk it and
  ask again), and a step starts no search once its searches have looked at `budget`
  cells. The step an answer comes at so follows from the asks and the colliders alone,
  never from the machine: the same game has the same paths at the same steps
  everywhere, in a replay and after a snapshot is put back, and the asks and answers
  waiting are in the checksum. A path starts at the point asked from and ends at the
  point asked for (or, from or to a place too near a wall, at the middle of the open
  cell nearest it); between, it turns at cell middles, and every straight piece keeps
  `radius` clear. Steering along it, and round what moves, is the game's.
- **Navigation in 3D.** A 3D game finds paths when its project file has a `[navigation]`
  table (an empty one will do; without it `nav.request` is refused in a sentence, and
  `frost export` builds 3D navigation into the player only of a game with it). The
  calls and the rule for an answer's step are 2D's; what paths are found on is a mesh
  of flat polygons, baked from the triangles of every solid collider that never moves
  (a box, a ball, a capsule, a cylinder, a ground) wherever an agent can stand: an
  agent `height` tall (1.8) and `radius` wide (0.3), on ground no steeper than `slope`
  (40 degrees), over steps no higher than `climb` (0.45). The world is cut into cells
  `cell` across (0.2) and half that high, so a size is good to a cell: `climb` is 0.4
  with these numbers, a point of a path lies up to a cell's height above the ground,
  and ground that rises more than `climb` over two cells is not walked whatever
  `slope` says. `budget` (4096) counts polygons looked at. The mesh is baked in tiles
  of 32 by 32 cells, all of them before the first answer and a tile again after a
  collider that reaches it was made, moved, changed or despawned; baking is not
  counted, so it makes that step longer and no answer later. A path has a point where
  it turns and wherever it crosses onto ground at another height, so walking straight
  from point to point follows the stairs. It starts at the
  place on the mesh nearest the point asked from, within `radius` and two cells
  sideways and `height` up or down (with none there, the answer has no points and is
  partial), and ends at the one nearest the point asked for (with none so near, at
  the place the mesh comes nearest, partial). A mesh holds 4096 tiles: colliders that
  cover more ground get warning `W1117` and no paths, until `cell` is larger.
- **Static.** A `Collider` with no `Body` is static. Moving its `Transform` moves it,
  but it carries and pushes nothing on the way: for a platform that moves, use a
  kinematic `Body` and set its velocity.
- **Layers.** `mask` in a question is the layers to look at; left out, all. Sensors are
  never returned by a question. One-way platforms and movers are.
- **Ignoring the one that asks.** A ray or a cast that starts inside a collider meets
  it first, at `fraction` 0. `ignore` is one entity whose colliders the question passes
  over: `physics.linecast(x, y, x, y - 40, nil, hero)` is the ground under `hero`.
- **When questions are answered.** `physics.linecast`, `physics.raycast`, `physics.cast` and `physics.overlap` see the bodies
  as the physics step left them: what a script moves or spawns is seen from the next
  step, and what it has despawned is left out. In `on_scene` they see nothing of the scene
  that is starting: its bodies are made when every `on_scene` has run, so a ray asked
  there meets none of its walls. Ask from the first step on (a camera kept out of walls is
  a `Follow`, which the engine places against the new walls before the first picture).
- **Order.** Events come sorted by kind, then by the two entities' slots, `entity` being
  the lower slot for a contact; a list from `physics.overlap` is in slot order. The same
  game gives the same events in the same order on every machine and in a browser.
- **Joints.** A `Joint` joins `from` to `to`: put it on the entity it holds and name the
  other, or, for a second joint on the same body (a chain, a bridge fixed at both
  ends), on an entity of its own that names both. Both ends need a `Collider`, and
  neither is a `Mover`. It is made where the two are when both have
  bodies, and made again from where they are then when a `Collider`, a `Body.kind` or
  any of its own fields but `speed` and `power` changes: those two a script writes
  freely, to drive a motor, without its limits moving. When either end is despawned
  the joint goes with it: the `Joint` is taken off its entity and the game is told
  once, as a warning (`W1112`).
- **A car.** In a 3D game a `Vehicle` beside a `Collider` and a dynamic `Body` is a car,
  its front its own +z: its wheels are the physics' own, on springs, with an engine and
  gears. The defaults fit a `Collider` of 1.8 by 0.6 by 4 at `density` 280, in metres. A
  script drives it by `forward`, `right`, `brake` and `handbrake`, and draws its wheels
  where `physics.wheels(car)` says. Anything else stops the load or the step with what
  to do: a 2D game (`E0459`), a body that is not dynamic (`E0460`), no `Collider`
  (`E0461`), a field no car has (`E0462`).
- **Joints driven and read, in 3D.** `spring`, `damping` and `target`
  change a hinge's or a slider's motor in place, as `speed` and `power` do, so a servo is
  `spring`, `damping` 1 and a `target` written when it should move: Jolt's own position
  motor, within `power`. `physics.joint(entity)` reads it back from Jolt's state, which a
  snapshot keeps, so a put-back game reads what it read. A joint made with limits that do
  not hold how it was made is warned of (`W1119`), and so is a moving body held between
  two that both outweigh it more than 3 times (`W1118`), which may shake: the guide
  "Joints a controller drives and reads" has the rest.
- **Mistakes.** A collider that cannot be made (`E1101` to `E1108` and `E1113`: an
  unknown shape or kind, a size of 0, a polygon that is not 3 to 8 corners or not convex, a layer
  outside 16 bits, a `Mover` whose collider is not an upright capsule or that also has
  a `Body`, a `TileCollider` without a `Tilemap`, a `senses` that is neither word) or a
  joint that cannot (`E1110`, `E1111`) stops the load or the step with the entity's
  name and what to write. A joint between two things that never move is made, with a
  warning (`W1114`).

# A character

A `Mover` is a character that goes where the script says and is stopped by what is
solid. It needs a `Collider` that is a capsule taller than wide, and no `Body`. Each
step the script writes the velocity it wants; the engine slides it along walls and
ground, keeps its full speed up and down slopes no steeper than `slope`, lands it on
one-way platforms, and says whether it stands. Gravity and jumping are the script's:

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

Solid tiles that touch are joined into one outline, so a mover or a rolling body does
not catch on the seams between tiles. A mover held up by dynamic bodies on both sides
with nothing under its feet counts as standing, so it can jump out. It pushes dynamic
bodies and is seen by sensors (`sensor_enter` with the mover as `other`); it sends no
`contact_enter` events: ask `physics.overlap` what is around it. To a question it is a
collider like any other: a ray from inside the mover meets the mover, so give it as
`ignore`.

Standing, its feet are exactly on the ground (a capsule 24 high on a floor whose top
is at 16 is at 28), and `physics.ground(mover)` is that ground. A body it stands on
carries it, across, up and down, and round as it turns, on top of its own move; the
capsule stays upright. A kinematic body carries it exactly; a dynamic one by the speed
it has, above 1.6 units a second. On a dynamic body it has weight, `Mover.mass`: a
seesaw goes down and a rope bridge sags as under a body of its size.

Nothing takes a mover through a static collider, whatever pushes it. A dynamic body
pushes a mover that is free to go. Where it cannot go (a floor or a wall is behind it,
or it stands on something) the body is stopped as by a wall: a crate that falls on its
head lies there, and falls when the mover walks from under it. So `crushed` comes from
kinematic bodies only. A limit: a body deeper in the capsule than half its width is
not put out; that takes one made there, or one faster than two capsule widths a step.
`frost new NAME --template platformer` is a whole game made with it.
