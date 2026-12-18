-- Writes the pillars (a brick tile every third tile each way over 64 by 64 tiles) and
-- has the first `Stress.shadowed` lamps cast shadows.

function on_scene()
    local stress = find("stress")
    local rows = {}
    for row = 1, 64 do
        rows[row] = if row % 3 == 0 then string.rep("..b", 22) else string.rep(".", 66)
    end
    set(find("walls"), "Tilemap", "rows", table.concat(rows, "\n"))
    local left = get(stress, "Stress", "shadowed")
    for _, lamp in each("Light") do
        if left > 0 and get(lamp, "Light", "kind") == "point" then
            set(lamp, "Light", "shadows", true)
            left -= 1
        end
    end
end

-- Nothing a step: the lamps move by lights2d.luau.
function step(dt) end
