# Joints a controller drives and reads

This page drives a 3D hinge or slider to a place and reads where it is, what it moves at
and what its motor gives: what a robot's controller needs. Every field
is in the [joints reference](../../reference/joints.md).

::: assumes
A 3D game with a `[physics]` table and a `Joint` between two bodies
([Physics](physics-start.md)).
:::

The code is the engine's own `fixtures/servo`: a two-link arm driven through four poses
and a slider through two places, which its tests play to the end, put back from a
snapshot and play again in both browsers each time the engine changes.

## Drive a joint to a place

A hinge's or a slider's `spring` pulls it towards `target`, in the units of its `min` and
`max` (degrees for a hinge, world units for a slider), counted from how it was made. It is
Jolt's own position motor: `spring` is how many times a second it would swing, `damping`
1 brings it there without a swing, and `power` is still the most it can give. Write
`target` when the joint should move; the engine does the rest, inside the solver, with
nothing a step late:

```toml
[upper]
Joint = { to = "post", x = -0.5, axis_z = 1, limit = true, min = -120, max = 120, spring = 4, damping = 1, power = 200 }
```

```lua
set(find("upper"), "Joint", "target", 60)
```

- A target outside the limits is held at the nearer one.
- With `speed` too, its damping wants that speed rather than none (force = stiffness
  times the distance to go, plus damping times the speed still to gain): give it the
  speed a moving target goes at, so a joint that follows a path is not held back. Held
  still with a speed, it rests past its target, the way the speed goes, by the speed times
  (2 `damping` / (2 pi `spring`) + the step's length).
- `speed` with no `spring` is the speed drive it always was.
- `spring`, `damping` and `target` change the motor where it is, as `speed` and `power`
  do: the joint is not made again, so its 0 stays where it was made.
- A frequency is not a stiffness: Jolt works out the stiffness from the inertia of the two
  bodies at the joint about their own middles, not from what they carry. A rod of 1 kg
  and 1 m on a spring of 6 has (2 pi 6)^2 / 12 = 119.6 N m a radian. Under a load (an arm held out against
  gravity) a spring settles short of its target by the load over that stiffness. Raise
  `spring`, or carry the load another way. `fixtures/servo` turns its arm in the plane
  gravity pulls across, so its hinges hold its weight and its motors only turn it.

## Read a joint

`physics.joint(entity)` answers the `Joint` on that entity as the last step left it, or
nil when it has none made:

```lua
local elbow = physics.joint(find("fore"))
print(elbow.at, elbow.rate, elbow.effort, elbow.limit)
```

| Key | Hinge | Slider | Ball, weld | Distance |
| --- | --- | --- | --- | --- |
| `at` | degrees from how it was made, about its axis | how far it slid along its line | 0 | 0 |
| `rate` | degrees a second | units a second | 0 | 0 |
| `effort` | its motor's turning force | its motor's force | 0 | 0 |
| `limit` | -1 held at `min`, 1 at `max`, 0 between | the same | 0 | 0 |
| `fx`, `fy`, `fz` | the force holding the body at the pin | 0 | the force holding it | 0 |

- Each is read from Jolt's own state: the angle is Jolt's (`HingeConstraint::GetCurrentAngle`,
  from the turn the joint was made at), the travel Jolt's, and `effort`, `limit` and the
  force are the impulses Jolt's solver gave in the step's last substep, over that
  substep's time. So the same game reads the same bits on every machine, on any number
  of threads, in a browser and after a snapshot is put back.
- A hinge with limits reads -180 to 180. One that turns all the way round (no limits, a
  wheel) counts its whole turns after every step, whether read or not, from 0 when it was
  made: three turns forward is 1080. A joint made again counts from 0 again.
- Reading changes nothing: a game that reads every joint every step has the checksums of
  one that never does.
- `effort` and the force are in the units of `power`: with a unit of a metre, newton
  metres and newtons.
- Not read yet: a slider's sideways force and any joint's turning reaction (Jolt keeps
  those along axes of its own), a distance joint's pull, and the force at a contact.

## What the engine warns of

- **W1119**: a hinge or a slider made with limits that do not hold how it was made.
  Jolt counts a joint from how it was made and holds its limits on either side of
  that, so `min = 10, max = 50` is held as 0 to 50, as it always was; the warning says so,
  with the numbers. Make the joint turned inside its range.
- **W1118**: a moving body held between two others that both outweigh it more than 3
  times (what does not move, and the world, count as endlessly heavy). Jolt's solver
  works joint by joint, and a light body between heavy ones does not pass on the force:
  it may shake, at any number of substeps. The warning names the three bodies, their
  masses and both ratios. The 3 is a proposal from one robot's parts: a 0.03 kg knuckle
  between links of 0.31 and 0.54 kg (10.3 times) swung 30 degrees about its target, and a
  0.05 kg neck between a 0.2 kg mast and a 1.31 kg head (4 times) spun at 690 degrees a
  second, while its parts at 1.1 to 1.75 times hold still. A light part at the end of a
  chain, or on a heavy base, is not warned of. Make the light part denser.

## Not built yet

- A hinge or slider made outside its limits refused at load (`E1111`) in place of
  W1119, once games have had a release to move.
- A `rest` angle: where a hinge counts from, so a scene can build an arm straight and
  still say where its 0 is. Jolt takes it as the turn between the joint's two normals.
- A stiffness and damping in newton metres a radian, beside `spring` (Jolt's other
  spring mode), for a servo whose gains come from a datasheet.
- Contact sensing: `physics.contacts(entity)`, each body touching and the impulse along
  the normal in the last step. Jolt hands each contact's impulse to its listener, in
  the order of the contact cache, which the engine sorts as it sorts events.
- Actuator models as data (a gear, reflected inertia, a torque-speed curve, a delay),
  worked out before the solver.

What Jolt cannot do: it solves joints one by one in maximal coordinates (no reduced
coordinates, as an articulated-body solver has), and its contacts are rigid with no
soft compliance.
