## `place`

```lua
place(find("hero"), 0, 1, 0, quat.turn(90, 0, 0))
```

## `quat.turn`

```lua
local x, y, z, w = quat.turn(90, 0, 0)
```

## `quat.look`

```lua
local x, y, z, w = quat.look(1, 0, 0)
```

## `quat.mul`

```lua
local x, y, z, w = quat.mul(0, 0, 0, 1, 0, 0, 0, 1)
```

## `quat.slerp`

```lua
local x, y, z, w = quat.slerp(0, 0, 0, 1, 0, 1, 0, 0, 0.5)
```

## `quat.rotate`

```lua
local x, y, z = quat.rotate(0, 0, 0, 1, 1, 0, 0)
```

## `ground.at`

```lua
local ground = ground.at(0, 0)
```

## `screen.project`

```lua
local x, y, depth = screen.project(find("camera"), 0, 1, 0)
```

## `screen.ray`

```lua
local x, y, z, dx, dy, dz = screen.ray(find("camera"), input.get("aim_x"), -input.get("aim_y"))
```

