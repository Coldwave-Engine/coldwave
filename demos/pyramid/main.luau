local colors = { 0xe9a85e, 0xd7854e, 0x8ec8bb, 0x77a9b8 }

function on_scene()
    local n = math.floor(tuning.layers)
    state.boxes, state.shots, state.t, state.down, state.held = 0, 0, 0, 0, false
    for layer = 0, n - 1 do
        local side = n - layer
        for z = 0, side - 1 do
            for x = 0, side - 1 do
                local y = 0.5 + layer * 1.001
                spawn({
                    Transform = { x = (x - (side - 1) / 2) * 1.02, y = y, z = (z - (side - 1) / 2) * 1.02 },
                    Mesh = { file = "box", tint = colors[layer % #colors + 1] },
                    Body = { damping = 0.15 },
                    Collider = { w = 1, h = 1, d = 1, friction = 0.7 },
                    Crate = { start_y = y },
                })
                state.boxes += 1
            end
        end
    end
    -- Keep the full stack framed as its layer count changes.
    local camera = find("camera")
    set(camera, "Transform", "x", n * 1.5 + 9)
    set(camera, "Transform", "y", n * 1.1 + 8.6)
    set(camera, "Transform", "z", n * 2 + 15)
    set(find("count"), "Text", "text", tostring(state.boxes) .. " BOXES / LET SETTLE, THEN LAUNCH")
end

function step(dt)
    if input.held("reset") then scene.load("scene.toml") return end
    state.t += 1
    local held = input.held("fire")
    if held and not state.held then
        -- Only one projectile lives at once; repeated fire is a fresh attempt.
        for _, e in each("Ball") do despawn(e) end
        spawn({
            Transform = { x = 0.13, y = 1.0, z = math.floor(tuning.layers) / 2 + 5, sx = 1.8, sy = 1.8, sz = 1.8 },
            Mesh = { file = "sphere", tint = 0xf1f0df },
            Collider = { shape = "sphere", w = 1, density = 12, friction = 0.8, bounce = 0.05 },
            Body = { vz = -tuning.speed, bullet = true, damping = 1.5 }, Ball = {},
        })
        state.shots += 1
    end
    state.held = held
    -- Read only: never write resting bodies, which would wake them. 'Fallen' means
    -- an upper-layer box has lost at least half a metre of its original height.
    if state.t % 30 == 0 then
        state.down = 0
        for _, e in each("Crate", "Transform") do
            if get(e, "Transform", "y") < get(e, "Crate", "start_y") - 0.5 then state.down += 1 end
        end
        set(find("count"), "Text", "text", tostring(state.boxes) .. " BOXES / " .. tostring(state.down) .. " FALLEN / " .. tostring(state.shots) .. " SHOTS")
    end
end
