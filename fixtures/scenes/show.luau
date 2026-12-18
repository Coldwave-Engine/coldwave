-- Starts the second scene at step 30, then changes what shows there.
state.n = state.n or 0

function step(dt)
    state.n += 1
    if state.n == 30 then
        scene.load("two.toml")
        return
    end
    local veil = find("veil")
    if not veil then
        return -- still in the first scene
    end
    if not find("dots") then
        -- A row of eight squares under the bars, made here and found again by name.
        state.dots = {}
        for at = 1, 8 do
            state.dots[at] = spawn("Opacity", { Transform = { x = 48 + (at - 1) * 32, y = 16 }, Rect = { w = 16, h = 16 } })
        end
        spawn({ name = "dots" })
    end
    -- The veil is a quarter, a half, three quarters or all there, a third of a second each.
    set(veil, "Opacity", "alpha", (state.n // 20 % 4 + 1) / 4)
    -- Every other square is hidden, and which ones swaps each half second.
    for at, dot in state.dots do
        set(dot, "Opacity", "alpha", if (at + state.n // 30) % 2 == 0 then 1 else 0)
    end
end

-- The numbers of things this script keeps in `state`: a test of a change (a landing)
-- holds them to the same things when a thing added to a scene moves them to other numbers.
keeps_things({ "dots.*" })
