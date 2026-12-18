## Example 1

```toml
# game.toml
scene = "scene.toml"
scripts = ["main.luau"]
seed = 1
[input]
actions = ["move"]
[input.keys]
move = { negative = "A", positive = "D" }
```

## Example 2

```toml
# scene.toml
[hero]
Transform = { x = 80, y = 90 }
Rect = { w = 16, h = 16, color = 0xffffff }
```

## Example 3

```lua
-- main.luau
state.distance = state.distance or 0
function step(dt)
    local hero = find("hero")
    if hero then
        local dx = input.get("move") * 100 * dt
        set(hero, "Transform", "x", get(hero, "Transform", "x") + dx)
        state.distance += math.abs(dx)
    end
end
```

