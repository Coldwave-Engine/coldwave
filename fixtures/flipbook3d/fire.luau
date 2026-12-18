-- The fire lets 2 fireballs go every 8 steps.
function step(dt)
    local n = (state.n or 0) + 1
    state.n = n
    if n % 8 == 1 then emit(find("fire"), 2) end
end
