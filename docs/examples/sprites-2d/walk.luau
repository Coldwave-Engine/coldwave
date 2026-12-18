-- Walks the hero with move_x, flips it to face the way it goes, keeps the camera on it
-- (on whole units, so pixel art stays sharp), turns the windmill and makes the coin pulse.
local SPEED = 60

state.t = state.t or 0

function step(dt)
    state.t += dt
    local hero = find("hero")
    local move = input.get("move_x")
    set(hero, "Transform", "x", get(hero, "Transform", "x") + move * SPEED * dt)
    if move ~= 0 then
        set(hero, "Sprite", "flip_x", move < 0)
    end

    local camera = find("camera")
    set(camera, "Transform", "x", math.max(160, math.floor(get(hero, "Transform", "x") + 0.5)))

    local windmill = find("windmill")
    set(windmill, "Rotation", "angle", (get(windmill, "Rotation", "angle") + 90 * dt) % 360)

    local pulse = 1 + 0.25 * math.sin(state.t * 4)
    local coin = find("coin")
    set(coin, "Scale", "x", pulse)
    set(coin, "Scale", "y", pulse)
end
