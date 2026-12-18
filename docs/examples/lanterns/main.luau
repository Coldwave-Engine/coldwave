-- Lanterns: run, jump, and light the four lanterns.

-- region move
local RUN = 260      -- units a second
local JUMP = 560     -- units a second, upwards
local GRAVITY = 1400 -- units a second, each second

local function move(hero, dt)
    local vy = get(hero, "Mover", "vy")
    if get(hero, "Mover", "grounded") then
        vy = if input.held("jump") then JUMP else 0
    else
        vy = math.max(vy - GRAVITY * dt, -900)
    end
    set(hero, "Mover", "vx", input.get("move_x") * RUN)
    set(hero, "Mover", "vy", vy)
end
-- endregion

-- region light
local function light()
    for _, e in events("sensor_enter") do
        if has(e.entity, "Lantern") and not get(e.entity, "Lantern", "lit") then
            set(e.entity, "Lantern", "lit", true)
            set(e.entity, "Shape", "kind", "disc")
            state.lit = (state.lit or 0) + 1
            set(find("score"), "Text", "text", state.lit .. " OF 4 LIT")
            sound.play("sounds/point.wav")
        end
    end
end
-- endregion

-- region step
function step(dt)
    move(find("hero"), dt)
    light()
end
-- endregion
