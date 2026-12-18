-- The actions, whatever drives them: keys, a pad, or the touch controls the engine makes
-- from them on a phone. The script never asks which.
local WIDTH = 320
local SPEED, JUMP, GRAVITY, FLOOR = 90, 220, 600, 32

state.vy = state.vy or 0
state.paused = state.paused or false
state.held = state.held or {}

-- Whether a button went down this step.
local function pressed(action)
    local now = input.held(action, 0)
    local was = state.held[action]
    state.held[action] = now
    return now and not was
end

function step(dt)
    local hero = find("hero")
    local x, y = get(hero, "Transform", "x"), get(hero, "Transform", "y")
    if pressed("pause") then
        state.paused = not state.paused
        set(find("lamp"), "Opacity", "alpha", state.paused and 1 or 0.25)
    end
    if state.paused then
        return
    end
    x = math.clamp(x + input.get("move_x", 0) * SPEED * dt, 8, WIDTH - 8)
    local grounded = y <= FLOOR
    local jumped = pressed("jump")
    if grounded and jumped then
        state.vy = JUMP
    end
    state.vy -= GRAVITY * dt
    y = y + state.vy * dt
    if y <= FLOOR then
        y, state.vy = FLOOR, 0
    end
    -- Down on the stick crouches.
    set(hero, "Rect", "h", input.get("move_y", 0) < -0.5 and 10 or 16)
    set(hero, "Transform", "x", x)
    set(hero, "Transform", "y", y)
end
