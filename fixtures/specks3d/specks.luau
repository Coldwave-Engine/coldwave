-- The fire lets 4 sparks go every 2 steps, the smoke and the chimney 3 every 3, and the
-- tree a leaf every 10.
function step(dt)
    local n = (state.n or 0) + 1
    state.n = n
    if n % 2 == 1 then emit(find("sparks"), 4) end
    if n % 3 == 1 then
        emit(find("smoke"), 3)
        emit(find("chimney"), 3)
    end
    if n % 10 == 1 then emit(find("leaves"), 1) end
end
