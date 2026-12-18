-- Bumpers: what touches what, and the best catch kept between runs.

local function show()
    set(find("score"), "Text", "text", (state.caught or 0) .. " IN THE CUP  BEST " .. state.best)
end

-- A save is read when the scene starts: the slot's table, or nil the first time.
-- region load
function on_scene(name)
    local best = save.get("best")
    state.best = if best then best.caught else 0
    show()
end
-- endregion

-- Two colliders that begin to touch, one of them a body, are one `contact_enter` event.
-- Either may be the bumper: `entity` is the one with the lower slot.
-- region hits
local function hits()
    for _, e in events("contact_enter") do
        for _, it in { e.entity, e.other } do
            if has(it, "Bumper") then
                set(it, "Bumper", "hits", get(it, "Bumper", "hits") + 1)
                set(it, "Shape", "kind", "disc")
            end
        end
    end
end
-- endregion

-- A sensor's events name the sensor as `entity` and what came in or left as `other`.
-- region catch
local function catch()
    local cup = find("cup")
    for _, e in events("sensor_enter") do
        if e.entity == cup then state.caught = (state.caught or 0) + 1 end
    end
    for _, e in events("sensor_exit") do
        if e.entity == cup then state.caught -= 1 end
    end
end
-- endregion

-- region best
local function keep_best()
    if (state.caught or 0) > state.best then
        state.best = state.caught
        save.set("best", { caught = state.best })
    end
end
-- endregion

-- region step
function step(dt)
    hits()
    catch()
    keep_best()
    show()
end
-- endregion
