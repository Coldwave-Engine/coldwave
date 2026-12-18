-- The beast walks a circle and bobs; nothing here moves the rider but its own walk to
-- the beast's head from step 180 to 240 and its fall: the engine carries it.
local RADIUS, RATE = 5, 0.24

function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    local beast, rider = find("beast"), find("rider")
    local t = steps * dt
    local a = t * RATE
    local yaw = math.deg(a) + 180
    local qx, qy, qz, qw = quat.turn(yaw, 0, 0)
    place(beast, RADIUS * math.cos(a), 0.15 * math.sin(t * 3), -RADIUS * math.sin(a), qx, qy, qz, qw)
    -- Its own walk, along the beast towards its head, then standing.
    local speed = if steps > 180 and steps <= 240 then 1 else 0
    local heading = math.rad(yaw)
    set(rider, "Mover", "vx", speed * math.sin(heading))
    set(rider, "Mover", "vz", speed * math.cos(heading))
    local vy = get(rider, "Mover", "vy")
    set(rider, "Mover", "vy", if get(rider, "Mover", "grounded") then -0.5 else vy - 9.8 * dt)
    state.ground = physics.ground(rider) == find("back")
    state.playing = get(find("rider_look"), "Pose", "clip")
end
