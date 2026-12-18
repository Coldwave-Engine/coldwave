-- The fountain lets 6 go every 4 steps, the ring 60 at once every 50, and the puff 2
-- every 10. What each let go is its Emitter's `fired`.
function step(dt)
    local n = (state.n or 0) + 1
    state.n = n
    if n % 4 == 1 then emit(find("fountain"), 6) end
    if n % 50 == 10 then emit(find("ring"), 60) end
    if n % 10 == 3 then emit(find("puff"), 2) end
end
