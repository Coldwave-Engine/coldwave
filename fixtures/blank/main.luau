-- The game's rules. `step` runs sixty times a second; `dt` is the step in seconds.
-- What the game is lives in the world (components) and in `state`.

-- Called when a scene has just started, before anything is drawn: once as the game is
-- loaded, and after every scene.load.
function on_scene(name)
    state.steps = 0
    -- A grid of faint dots behind the square, one every 40 units. Only drawn, never read.
    for x = 20, 940, 40 do
        for y = 30, 510, 40 do
            spawn({ Transform = { x = x, y = y }, Rect = { w = 3, h = 3, color = 0x6d84b8 }, Opacity = {}, Dot = {} })
        end
    end
end

function step(dt)
    state.steps += 1
    for _, player in each("Player", "Transform") do
        local speed = get(player, "Player", "speed")
        local x = get(player, "Transform", "x") + input.get("move_x") * speed * dt
        local y = get(player, "Transform", "y") + input.get("move_y") * speed * dt
        set(player, "Transform", "x", math.clamp(x, 20, 940))
        set(player, "Transform", "y", math.clamp(y, 20, 520))

        -- The look: the square leans into its move, easing a fifth of the way each step,
        -- and the dots light up near it.
        local lean = get(player, "Rotation", "angle")
        set(player, "Rotation", "angle", lean + (-12 * input.get("move_x") - lean) * 0.2)
        for _, dot in each("Dot", "Transform") do
            local dx, dy = get(dot, "Transform", "x") - x, get(dot, "Transform", "y") - y
            set(dot, "Opacity", "alpha", 0.15 + 0.85 * math.max(0, 1 - math.sqrt(dx * dx + dy * dy) / 200))
        end
    end
end
