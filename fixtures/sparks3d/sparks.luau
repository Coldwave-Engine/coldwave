-- The fountain lets 6 go every 4 steps and the ring 80 at once every 50. What each let
-- go is its Emitter's `fired`.
function step(dt)
    local n = (state.n or 0) + 1
    state.n = n
    if n % 4 == 1 then emit(find("fountain"), 6) end
    if n % 50 == 10 then emit(find("ring"), 80) end
end
