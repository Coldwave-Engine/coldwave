-- Stills the fires past `tuning.fires`, and drifts the camera along the hall.
function on_scene()
    for i = math.floor(tuning.fires), 99 do
        for _, kind in { "fire_", "embers_", "sparks_" } do
            set(find(kind .. i), "Emitter", "rate", 0)
        end
    end
end

function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    local qx, qy, qz, qw = quat.turn(math.sin(steps * 0.004) * 6, -24, 0)
    place(find("camera"), math.sin(steps * 0.004) * 3, 6.5, 14, qx, qy, qz, qw)
end
