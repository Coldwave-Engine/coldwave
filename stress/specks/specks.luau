-- Sets each emitter's `rate` so that `tuning.specks` are alive at once once the first
-- lives are over: smoke four tenths of them, dust three and sparks three, each share split
-- evenly among its emitters and held for its `life`. Each step the camera circles the yard.
local SHARES = { smoke = { 0.4, 3 }, dust = { 0.3, 2 }, sparks = { 0.3, 3 } }

function on_scene()
    for kind, share in SHARES do
        for i = 0, share[2] - 1 do
            local emitter = find(kind .. "_" .. i)
            local life = get(emitter, "Emitter", "life")
            set(emitter, "Emitter", "rate", tuning.specks * share[1] / share[2] / life)
        end
    end
end

function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    local around = steps * 0.006
    local qx, qy, qz, qw = quat.turn(math.deg(around), -14, 0)
    place(find("camera"), math.sin(around) * 16, 5, math.cos(around) * 16, qx, qy, qz, qw)
end
