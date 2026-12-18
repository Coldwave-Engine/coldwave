-- Turn with A and D, walk with W and S, jump with Space. Gravity and the jump are the
-- script's; walking into things, stairs and slopes are the Mover's. No camera code:
-- the camera's Follow (yard.toml) keeps it behind the hero.
local WALK, TURN, JUMP, GRAVITY = 4, 150, 5, 14

state.yaw = state.yaw or 0

function step(dt)
    local hero = find("hero")
    state.yaw = (state.yaw - input.get("turn") * TURN * dt) % 360

    local vy = 0
    if not get(hero, "Mover", "grounded") then
        vy = math.max(get(hero, "Mover", "vy") - GRAVITY * dt, -20)
    elseif input.held("jump") then
        vy = JUMP
    end
    local yaw = math.rad(state.yaw)
    local walk = input.get("walk") * WALK
    set(hero, "Mover", "vx", math.sin(yaw) * walk)
    set(hero, "Mover", "vz", math.cos(yaw) * walk)
    set(hero, "Mover", "vy", vy)

    -- Face the way it walks: a model's front is +z, and the Follow camera turns with it.
    local qx, qy, qz, qw = quat.turn(state.yaw, 0, 0)
    place(hero, get(hero, "Transform", "x"), get(hero, "Transform", "y"), get(hero, "Transform", "z"), qx, qy, qz, qw)
end
