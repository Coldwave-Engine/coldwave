-- The ring opens from half a unit to three across in 40 steps and fades as it does, then
-- starts again: a telegraph. The chevrons move by the decal's own `scroll`.
function step(dt)
    local n = (state.n or 0) + 1
    state.n = n
    local open = ((n - 1) % 60) / 40
    local ring = find("ring")
    local size = 0.5 + 2.5 * math.min(open, 1)
    set(ring, "Decal", "w", size)
    set(ring, "Decal", "h", size)
    set(ring, "Decal", "alpha", math.clamp(2.5 - 2 * open, 0, 1))
end
