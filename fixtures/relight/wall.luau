-- The lamp goes to and fro along its half of the room, once in eight seconds.
function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    set(find("lamp"), "Transform", "z", 2.5 * math.sin(steps * math.pi / 240))
end
