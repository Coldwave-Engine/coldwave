state = { steps = 0, sum = 0 }

function step(dt)
    local thing = find("thing")
    local kind = math.floor(state.steps / 120)
    state.steps += 1
    local sum = 0
    if kind == 0 then
        for i = 0, 8191 do sum += get(thing, "Transform", "x") end
    elseif kind == 1 then
        for i = 0, 8191 do set(thing, "Transform", "x", i) end
    elseif kind == 2 then
        for i = 0, 8191 do sum += find("thing") end
    elseif kind == 3 then
        for i = 0, 8191 do sum += if has(thing, "Sprite") then 1 else 0 end
    elseif kind == 4 then
        for i = 0, 8191 do sum += math.sin(i * 0.001) end
    elseif kind == 5 then
        -- Luau has no lent columns; report this as a get/set walk, separately.
        for i = 0, 8191 do set(thing, "Transform", "x", get(thing, "Transform", "x") + 1) end
        sum = get(thing, "Transform", "x")
    end
    state.sum = sum
end
