-- Walk the hero along the road; the camera follows. A cell's entry and leaving are
-- events like any other, with the cell's "X,Y" as their value.
state.entered = state.entered or 0
state.left = state.left or 0

function step(dt)
    local hero = find("hero")
    local x = get(hero, "Transform", "x") + input.get("move_x") * 120 * dt
    set(hero, "Transform", "x", x)
    set(find("camera"), "Transform", "x", math.max(160, x))

    for _, cell in ipairs(events("cell.enter")) do
        state.entered += 1
        state.last = "LAST IN " .. cell.value
    end
    for _, cell in ipairs(events("cell.leave")) do
        state.left += 1
        state.last = "LAST OUT " .. cell.value
    end
    set(find("cells"), "Text", "text", "IN " .. state.entered .. " OUT " .. state.left .. " " .. (state.last or ""))
end
