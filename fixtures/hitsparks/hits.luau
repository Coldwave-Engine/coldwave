-- A hit every 40 steps, from step 5: sparks, streaks and a puff let go at once.
function step(dt)
    local n = (state.n or 0) + 1
    state.n = n
    if n % 40 == 5 then
        emit(find("sparks"), 24)
        emit(find("streaks"), 16)
        emit(find("puff"), 6)
    end
end
