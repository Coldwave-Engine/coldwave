-- Each step the dark rows move down one, and they darken to 0.6 by step 40: the effect
-- is moved by the numbers a script writes, as an effect has no clock.
function step(dt)
    state.n = (state.n or 0) + 1
    local crt = find("crt")
    set(crt, "Pass", "threshold", state.n)
    set(crt, "Pass", "strength", math.min(state.n / 40, 1) * 0.6)
end
