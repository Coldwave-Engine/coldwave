-- A line each time `pause` goes down (`back N paused` or `back N playing`): what the
-- phone tests read back after they press Android's Back. The square stands while paused.
state.presses = state.presses or 0
state.paused = state.paused or false
state.held = state.held or false

function step(dt)
    local held = input.get("pause") > 0.5
    if held and not state.held then
        state.presses += 1
        state.paused = not state.paused
        print(string.format("back %d %s", state.presses, state.paused and "paused" or "playing"))
    end
    state.held = held
    if not state.paused then
        local square = find("square")
        local x = get(square, "Transform", "x") + 1
        set(square, "Transform", "x", if x > 300 then 20 else x)
    end
end
