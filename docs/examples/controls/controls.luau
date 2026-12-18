-- Reads actions, never a device: a key, a stick, a finger and a recording are the same.
local SPEED, JUMP, GRAVITY, FLOOR = 90, 220, 600, 32

state.vy = state.vy or 0

function step(dt)
    local hero = find("hero")
    local x = get(hero, "Transform", "x") + input.get("move_x") * SPEED * dt
    local y = get(hero, "Transform", "y")
    if y <= FLOOR and input.held("jump") then
        state.vy = JUMP
    end
    state.vy -= GRAVITY * dt
    y = math.max(FLOOR, y + state.vy * dt)
    if y == FLOOR then
        state.vy = 0
    end
    set(hero, "Transform", "x", math.clamp(x, 8, 312))
    set(hero, "Transform", "y", y)

    -- The pointer's place in frame units: (value + 1) / 2 times the frame's side.
    local width, height = frame.size()
    local aim = find("aim")
    set(aim, "Transform", "x", (input.get("aim_x") + 1) / 2 * width)
    set(aim, "Transform", "y", (input.get("aim_y") + 1) / 2 * height)

    -- The names of the keys that jump on the device used last: SPACE, or the pad's A.
    local keys = input.keys("jump")
    set(find("hint"), "Text", "text", "JUMP: " .. string.upper(keys[1] or "?"))
end
