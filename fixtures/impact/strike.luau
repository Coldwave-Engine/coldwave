-- Every second and a half a strike lands: one flash, one scorch, twenty-four sparks,
-- and the camera's trauma. The emitters say how each looks; this says when.
local EVERY = 90

function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    if steps % EVERY ~= 10 then
        return
    end
    emit(find("flash"), 1)
    emit(find("scorch"), 1)
    emit(find("sparks"), 24)
    set(find("camera"), "Shake", "trauma", 0.8)
end
