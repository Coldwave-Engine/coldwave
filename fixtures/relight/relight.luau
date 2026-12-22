-- The lamp circles the room once in eight seconds; the door stays shut for a second, then
-- swings open over a second and a half.
function step(dt)
    local steps = (state.steps or 0) + 1
    state.steps = steps
    local lamp = find("lamp")
    local turn = steps * math.pi / 240
    set(lamp, "Transform", "x", 2.0 * math.cos(turn))
    set(lamp, "Transform", "z", 2.0 * math.sin(turn))
    local open = math.clamp((steps - 60) / 90, 0, 1)
    local half = math.rad(-100 * open * open * (3 - 2 * open)) / 2
    local door = find("door")
    set(door, "Transform", "qy", math.sin(half))
    set(door, "Transform", "qw", math.cos(half))
end
