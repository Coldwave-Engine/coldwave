state.steps = state.steps or 0

function step(dt)
    state.steps += 1
    if input.get(0, "go") > 0 then
        state.went = true -- line 6: the breakpoint
    end
end
