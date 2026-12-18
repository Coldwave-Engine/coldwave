-- The animation does the moving; this script starts it and counts what it hears.
-- Events the animation sends in one step are read here in the next.

function on_scene(name)
    state.t = 0
    -- Across the floor and back, for ever; easing in and out at each end.
    tween(find("walker"), "Transform", "x", 104, 2, { ease = "in_out_quad", loop = "pingpong" })
end

function step(dt)
    state.t += 1
    local heard = find("heard")
    for _ in events("footstep") do
        set(heard, "Heard", "steps", get(heard, "Heard", "steps") + 1)
    end
    if state.t == 30 then
        -- The gate drops open and bounces; the banner fades in when it has.
        tween(find("gate"), "Transform", "y", -10, 1, { ease = "out_bounce", done = "opened" })
    end
    for _, event in events("opened") do
        set(heard, "Heard", "opened", state.t)
        set(find("banner"), "Text", "text", "OPEN")
        tween(find("banner"), "Opacity", "alpha", 1, 0.5, { ease = "out_cubic" })
        -- The walker stops to bow: another clip, from its start.
        local walker = find("walker")
        set(walker, "Clip", "name", "bow")
        set(walker, "Clip", "time", 0)
    end
    for _ in events("bowed") do
        set(heard, "Heard", "bowed", true)
        local walker = find("walker")
        set(walker, "Clip", "name", "walk")
        set(walker, "Clip", "time", 0)
    end
end
