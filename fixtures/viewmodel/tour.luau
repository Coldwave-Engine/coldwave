-- The tour, by the step: where the eye stands (x, z), how it is turned (yaw left, pitch
-- up, in degrees) and the world's field of view, eased from one stop to the next. The eye
-- stops 0.15 m from a wall, nearer than any mover's capsule lets it come.

local STOPS = {
    { step = 0, x = 0, z = 0.5, yaw = 0, pitch = 0, fov = 80 },
    { step = 60, x = 0, z = 0.5, yaw = 0, pitch = 0, fov = 80 },
    -- Nose first into the north wall.
    { step = 150, x = 0.3, z = -2.85, yaw = 0, pitch = 0, fov = 80 },
    { step = 170, x = 0.3, z = -2.85, yaw = 0, pitch = 0, fov = 80 },
    -- Along it at an angle.
    { step = 215, x = 0.3, z = -2.85, yaw = 35, pitch = 0, fov = 80 },
    { step = 240, x = 0.3, z = -2.85, yaw = 35, pitch = 0, fov = 80 },
    -- Into the north-west corner, facing it, and looking down into it.
    { step = 300, x = -2.85, z = -2.85, yaw = 45, pitch = 0, fov = 80 },
    { step = 335, x = -2.85, z = -2.85, yaw = 45, pitch = 0, fov = 80 },
    { step = 370, x = -2.85, z = -2.85, yaw = 45, pitch = -35, fov = 80 },
    { step = 385, x = -2.85, z = -2.85, yaw = 45, pitch = -35, fov = 80 },
    -- Back to the middle; the world's field of view to 100, then to 60.
    { step = 425, x = 0, z = 1.5, yaw = 0, pitch = 0, fov = 80 },
    { step = 445, x = 0, z = 1.5, yaw = 0, pitch = 0, fov = 100 },
    { step = 470, x = 0, z = 1.5, yaw = 0, pitch = 0, fov = 100 },
    { step = 495, x = 0, z = 1.5, yaw = 0, pitch = 0, fov = 60 },
    { step = 505, x = 0, z = 1.5, yaw = 0, pitch = 0, fov = 60 },
    -- Close to the pane of glass, then away to fire.
    { step = 535, x = -1.2, z = 0.85, yaw = 0, pitch = 0, fov = 80 },
    { step = 545, x = -1.2, z = 0.85, yaw = 0, pitch = 0, fov = 80 },
    { step = 570, x = 0, z = 1.0, yaw = 15, pitch = 5, fov = 80 },
}

-- The step the pistol fires at.
local FIRE = 578

local function ease(t)
    return t * t * (3 - 2 * t)
end

local function at(step)
    local last = STOPS[#STOPS]
    if step >= last.step then
        return last
    end
    for i = 1, #STOPS - 1 do
        local a, b = STOPS[i], STOPS[i + 1]
        if step < b.step then
            local t = ease((step - a.step) / (b.step - a.step))
            local stop = {}
            for _, key in { "x", "z", "yaw", "pitch", "fov" } do
                stop[key] = a[key] + (b[key] - a[key]) * t
            end
            return stop
        end
    end
    return last
end

local function stand(step)
    local stop = at(step)
    local eye = find("eye")
    local qx, qy, qz, qw = quat.turn(stop.yaw, stop.pitch, 0)
    place(eye, stop.x, 1.6, stop.z, qx, qy, qz, qw)
    set(eye, "Camera", "fov", stop.fov)
end

function on_scene(name)
    state.step = 0
    stand(0)
end

function step(dt)
    state.step += 1
    stand(state.step)
    local shot = state.step - FIRE
    if shot == 0 then
        set(find("arms"), "Pose", "clip", "FP_Fire")
        set(find("arms"), "Pose", "time", 0)
        set(find("pistol"), "Pose", "clip", "Fire")
        set(find("pistol"), "Pose", "time", 0)
    end
    set(find("flash"), "Opacity", "alpha", if shot >= 2 and shot < 5 then 1 else 0)
end
