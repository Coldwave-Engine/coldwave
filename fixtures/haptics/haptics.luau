-- Asks for each kind in its turn and at a touch of its button, and has the switch a
-- settings screen has.

local kinds = { "light", "medium", "heavy", "success", "warning", "error" }

local function buzz(kind)
    haptic.play(kind)
    set(find("said"), "Text", "text", string.upper(kind))
end

local function switch(on)
    haptic.on(on)
    set(find("switch"), "Toggle", "on", on)
    set(find("switch"), "Text", "text", if haptic.on() then "HAPTICS ON" else "HAPTICS OFF")
end

-- What the player chose the last time they played.
function on_scene()
    state.t = 0
    local kept = save.get("settings")
    if kept then switch(kept.haptics) end
end

function step(dt)
    state.t += 1
    local turn = kinds[state.t / 60]
    if turn then buzz(turn) end
    for _, kind in kinds do
        for _ in events(kind) do buzz(kind) end
    end
    for _, event in events("switch") do
        switch(event.value)
        save.set("settings", { haptics = event.value })
    end
end
