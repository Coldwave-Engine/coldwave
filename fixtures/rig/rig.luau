-- Walks each robot's root, bobs and leans its body, and turns the blue robot round
-- halfway. Nothing else is moved: the legs, heads and lamps ride on their parents.
state.n = state.n or 0

function step(dt)
    state.n += 1
    local n = state.n
    for i, name in { "red", "blue" } do
        local root = find(name)
        local facing = if name == "blue" and n > 30 then -1 else 1
        set(root, "Scale", "x", facing)
        set(root, "Transform", "x", get(root, "Transform", "x") + facing * 0.5)
        local body = find(name .. "_body")
        set(body, "Rotation", "angle", 12 * math.sin(n / 6 + i))
        set(body, "Transform", "y", 14 + math.abs(math.sin(n / 4 + i)) * 2)
    end
end
