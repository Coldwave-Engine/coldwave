-- Every second the first `tuning.blows` places are struck at once: a flash, a scorch,
-- twenty-four sparks each, and the camera's trauma.
function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    if steps % 60 ~= 1 or tuning.blows < 1 then
        return
    end
    for i = 0, math.floor(tuning.blows) - 1 do
        emit(find("flash_" .. i), 1)
        emit(find("scorch_" .. i), 1)
        emit(find("sparks_" .. i), 24)
    end
    set(find("camera"), "Shake", "trauma", 0.8)
end
