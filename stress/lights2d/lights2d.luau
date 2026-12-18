-- Writes a tilemap `Stress.side` tiles each way, and `Stress.lights` lamps round the
-- middle of it, which go round as the camera drifts over them.

function on_scene()
    local stress = find("stress")
    local side = get(stress, "Stress", "side")
    local kinds = { "ffcfffbf", "fcffcfff", "ffffbbff" }
    local rows = {}
    for row = 1, side do
        local kind = kinds[row % #kinds + 1]
        rows[row] = string.sub(string.rep(kind, side // #kind + 1), 1 + row % 5, side + row % 5)
    end
    set(find("ground"), "Tilemap", "rows", table.concat(rows, "\n"))
    state.lamps = {}
    local count = get(stress, "Stress", "lights")
    for at = 1, count do
        local colour = ({ 0xffc070, 0x90b0ff, 0xff8060, 0xa0ffa0 })[at % 4 + 1]
        local lamp = spawn({
            Transform = { x = 0, y = 0 },
            Light = { color = colour, energy = 1.2, range = 120 },
        })
        state.lamps[at] = lamp
    end
    local eye = find("eye")
    tween(eye, "Transform", "x", 2048 + 160, 3, { loop = "pingpong" })
    tween(eye, "Transform", "y", 2048 + 90, 4, { loop = "pingpong" })
end

function step(dt)
    local t = (state.t or 0) + 1
    state.t = t
    for at, lamp in state.lamps do
        local turn = t / 90 + at * 0.7
        local x = 2048 + ((at - 1) % 8 - 3.5) * 120 + 30 * math.cos(turn)
        local y = 2048 + ((at - 1) // 8 - 1.5) * 120 + 30 * math.sin(turn)
        set(lamp, "Transform", "x", x)
        set(lamp, "Transform", "y", y)
    end
end
