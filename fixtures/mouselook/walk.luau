local SPEED, DEGREES, GRAVITY = 4, 0.15, 9.81
-- The eye from the point 0.7 above the walker's middle: over the right shoulder, behind.
local RIGHT, BEHIND = 0.7, 3.2

function step(dt)
    for _, one in each("Walker") do
        local player = get(one, "Walker", "player")
        local back = input.held("back", player)
        local yaw, pitch = get(one, "Walker", "yaw"), get(one, "Walker", "pitch")
        if not back then
            -- As the camera's `MouseLook` says it: a mouse to the right turns right.
            yaw -= input.get("look_x", player) * DEGREES
            pitch = math.clamp(pitch + input.get("look_y", player) * DEGREES, -60, 40)
        end
        set(one, "Walker", "yaw", yaw)
        set(one, "Walker", "pitch", pitch)

        local turn = math.rad(yaw)
        local x, z = input.get("move_x", player) * SPEED, input.get("move_z", player) * SPEED
        set(one, "Mover", "vx", x * math.cos(turn) + z * math.sin(turn))
        set(one, "Mover", "vz", z * math.cos(turn) - x * math.sin(turn))
        set(one, "Mover", "vy", if get(one, "Mover", "grounded") then 0 else get(one, "Mover", "vy") - GRAVITY * dt)

        local eye = find("eye_" .. player)
        set(eye, "MouseLook", "on", not back)
        local qx, qy, qz, qw = quat.turn(if back then yaw + 180 else yaw, pitch, 0)
        local x_off, y_off, z_off = quat.rotate(qx, qy, qz, qw, RIGHT, 0, BEHIND)
        local at_x, at_y, at_z = get(one, "Transform", "x"), get(one, "Transform", "y") + 0.7, get(one, "Transform", "z")
        -- In front of a wall, as the picture that is turned further keeps it.
        local long = math.sqrt(x_off ^ 2 + y_off ^ 2 + z_off ^ 2)
        local wall = physics.raycast(at_x, at_y, at_z, x_off / long, y_off / long, z_off / long, long, nil, one)
        local share = if wall then math.max(0, wall.fraction - 0.2 / long) else 1
        set(eye, "Transform", "x", at_x + x_off * share)
        set(eye, "Transform", "y", at_y + y_off * share)
        set(eye, "Transform", "z", at_z + z_off * share)
        set(eye, "Transform", "qx", qx)
        set(eye, "Transform", "qy", qy)
        set(eye, "Transform", "qz", qz)
        set(eye, "Transform", "qw", qw)
    end
end
