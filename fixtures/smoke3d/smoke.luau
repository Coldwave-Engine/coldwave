-- The sparks let 4 go every 2 steps and the smoke 3 every 3.
function step(dt)
    local n = (state.n or 0) + 1
    state.n = n
    if n % 2 == 1 then emit(find("sparks"), 4) end
    if n % 3 == 1 then emit(find("smoke"), 3) end
end
