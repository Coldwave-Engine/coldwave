-- Prints are inspected outside the world; none of the checksum reads enter state.
function on_scene(name)
    print(world.checksum())
end

function step(dt)
    print(world.checksum())
    local probe = find("probe")
    set(probe, "Probe", "n", get(probe, "Probe", "n") + 1)
    state.ticks = (state.ticks or 0) + 1
    if state.ticks == 1 then tween(probe, "Transform", "x", 12, 0.1) end
    print(world.checksum())
end
