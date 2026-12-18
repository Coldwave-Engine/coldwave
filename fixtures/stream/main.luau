state.entered = 0
state.left = 0
state.steps = 0
state.moved = false

function step(dt)
    state.steps += 1
    for _ in events("cell.enter") do state.entered += 1 end
    for _ in events("cell.leave") do state.left += 1 end
    local traveller = find("traveller")
    local x = get(traveller, "Transform", "x") + input.get("move") * 2
    set(traveller, "Transform", "x", x)
    set(find("camera"), "Transform", "x", x)
    -- Change a body's resting place within its original cell, then leave and return.
    if not state.moved and find("body0") then
        set(find("body0"), "Transform", "x", 40)
        state.moved = true
    end
end
