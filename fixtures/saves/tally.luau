-- Tally keeps two slots. "profile" holds how often the game was launched and the best
-- count; "settings" holds what the player chose. A slot is one table: save.get gives a
-- copy of it or nil, save.set keeps a table in place of what was there.

local function show()
    local board = find("board")
    set(board, "Board", "launches", state.profile.launches)
    set(board, "Board", "best", state.profile.best)
    set(board, "Board", "score", state.score)
    set(board, "Board", "loud", state.settings.loud)
    -- A bar grows to the right from x = 20: a rectangle is placed by its middle.
    for name, count in { best = state.profile.best, score = state.score } do
        set(find(name), "Rect", "w", count * 4)
        set(find(name), "Transform", "x", 20 + count * 2)
    end
    set(find("loud"), "Rect", "color", if state.settings.loud then 0x6fcf73 else 0x3a3f4a)
end

-- Called once when the game starts: this is a launch. A script's top level would also
-- run again on every reload, and count those.
function on_scene()
    state.profile = save.get("profile") or { launches = 0, best = 0 }
    state.settings = save.get("settings") or { loud = true, keys = { "Space", "M" } }
    state.score = 0
    state.profile.launches += 1
    save.set("profile", state.profile)
    for at = 1, math.min(state.profile.launches, 20) do
        spawn("Transform", "Rect", { Transform = { x = 6 + at * 14, y = 140 }, Rect = { w = 10, h = 10, color = 0x5aa9e6 } })
    end
    show()
end

function step(dt)
    if input.held("count") then
        state.score += 1
    end
    -- Saved in the step it happens: a game that closes a moment later has lost nothing.
    -- However often a step calls save.set, the slot is written once after the step.
    if state.score > state.profile.best then
        state.profile.best = state.score
        save.set("profile", state.profile)
    end
    local mute = input.held("mute")
    if mute and not state.muting then
        state.settings.loud = not state.settings.loud
        save.set("settings", state.settings)
    end
    state.muting = mute
    show()
end
