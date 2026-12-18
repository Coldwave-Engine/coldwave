-- Writes a tilemap `Stress.side` tiles each way, from a few rows repeated, and sends
-- the camera across it and back for as long as the game runs.

function on_scene()
    local side = get(find("stress"), "Stress", "side")
    local kinds = { "#=^~", "==##", "~.#.", "#..=" }
    local rows = {}
    for row = 1, side do
        local kind = kinds[row % #kinds + 1]
        rows[row] = string.sub(string.rep(kind, side // #kind + 1), 1 + row % 3, side + row % 3)
    end
    set(find("ground"), "Tilemap", "rows", table.concat(rows, "\n"))
    local eye, far = find("eye"), side * 16 - 480
    tween(eye, "Transform", "x", far, 4, { loop = "pingpong" })
    tween(eye, "Transform", "y", side * 16 - 270, 5, { loop = "pingpong" })
end

function step(dt) end
