-- The runner runs right, jumps onto the ledge and lands twice; each landing shakes the
-- camera by setting its trauma. All of it from the step count: the same run every time.
local function landed(trauma)
    set(find("camera"), "Shake", "trauma", trauma)
end

function step(dt)
    local n = (state.n or 0) + 1
    state.n = n
    local runner = find("runner")
    local x = get(runner, "Transform", "x")
    local y = get(runner, "Transform", "y")
    if n < 200 then x = x + 3 end
    -- A jump from step 100 to 120, a hop up to the ledge from 160 to 180.
    if n >= 100 and n < 120 then y = 24 + (n - 100) * (120 - n) * 0.6 end
    if n == 120 then y = 24; landed(0.8) end
    if n >= 160 and n < 180 then y = 24 + (n - 160) * 5 end
    if n == 180 then y = 131; landed(0.5) end
    set(runner, "Transform", "x", x)
    set(runner, "Transform", "y", y)
end
