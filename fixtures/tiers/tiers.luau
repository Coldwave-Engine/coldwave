-- Asks for a tier by name and keeps what the game then asks of the display.
function step(dt)
    state.n = (state.n or 0) + 1
    if state.n == 20 then frame.tier("low") end
    if state.n == 40 then frame.tier("high") end
    state.tier = frame.tier() or "none"
    state.fps, state.scale = frame.fps(), frame.scale()
end
