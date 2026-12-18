-- A tween carries the hero across and back for ever; its clip walks by itself. Each
-- footstep the clip sends (read a step later: animation runs after the scripts) puffs
-- dust under the hero and is counted. Halfway there, the banner fades in.
state.steps = state.steps or 0

function on_scene(name)
    tween(find("hero"), "Transform", "x", 280, 2.5, { ease = "in_out_quad", loop = "pingpong" })
end

function step(dt)
    local hero = find("hero")
    for _, footstep in ipairs(events("footstep")) do
        state.steps += 1
        local dust = find("dust")
        set(dust, "Transform", "x", get(hero, "Transform", "x"))
        emit(dust, 4)
    end
    local banner = find("banner")
    if get(hero, "Transform", "x") > 160 and get(banner, "Opacity", "alpha") == 0 then
        tween(banner, "Opacity", "alpha", 1, 0.5, { ease = "out_cubic" })
    end
end
