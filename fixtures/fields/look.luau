-- Writes what ground.at says of the layers under three places, as hundredths.
local function said(x, z)
    local under = ground.at(x, z)
    local out = {}
    for _, weight in under.layers do
        table.insert(out, tostring(math.floor(weight * 100 + 0.5)))
    end
    return table.concat(out, " ")
end

function step(dt)
    local read = find("read")
    set(read, "Weights", "valley", said(-40, 30))
    set(read, "Weights", "side", said(15, -30))
    set(read, "Weights", "top", said(28, -30))
end
